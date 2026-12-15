//! Native entry point. Slint owns the main thread; network tasks run on Tokio.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use cirroport_core::{Browser, Drive, Entry, ItemKind, ListError, Request};
use slint::{ComponentHandle, Model, VecModel};
use tokio::runtime::{Builder, Handle};
use tokio::task::AbortHandle;

slint::include_modules!();

pub fn run(drive: Option<Arc<dyn Drive>>) -> Result<(), Box<dyn std::error::Error>> {
    let window = Shell::new()?;
    let runtime = Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("cirroport-io")
        .enable_all()
        .build()?;
    let controller = Controller::bind(&window, runtime.handle().clone());
    controller.select(drive);
    let result = window.run();
    controller.cancel();
    runtime.shutdown_background();
    Ok(result?)
}

struct Controller {
    window: slint::Weak<Shell>,
    browser: RefCell<Browser>,
    rows: Rc<VecModel<FileRow>>,
    io: Handle,
    running: RefCell<Option<AbortHandle>>,
}

impl Controller {
    fn bind(window: &Shell, io: Handle) -> Rc<Self> {
        let controller = Rc::new(Self {
            window: window.as_weak(),
            browser: RefCell::new(Browser::default()),
            rows: Rc::new(VecModel::default()),
            io,
            running: RefCell::default(),
        });
        window.set_files(controller.rows.clone().into());

        let root = controller.clone();
        window.on_open_root(move || root.open(None));
        let child = controller.clone();
        window.on_open_folder(move |locator| child.open(Some(locator.to_string())));
        let next = controller.clone();
        window.on_load_more(move || {
            let request = next.browser.borrow_mut().more();
            if let Some(request) = request {
                next.start(request);
            }
        });
        controller
    }

    fn select(self: &Rc<Self>, drive: Option<Arc<dyn Drive>>) {
        let request = self.browser.borrow_mut().select(drive);
        self.replace(request);
    }

    fn open(self: &Rc<Self>, folder: Option<String>) {
        let request = self.browser.borrow_mut().open(folder);
        self.replace(request);
    }

    fn replace(self: &Rc<Self>, request: Option<Request>) {
        self.cancel();
        self.rows.set_vec(Vec::new());
        match request {
            Some(request) => self.start(request),
            None => self.refresh(),
        }
    }

    fn cancel(&self) {
        if let Some(job) = self.running.take() {
            job.abort();
        }
    }

    fn start(self: &Rc<Self>, request: Request) {
        self.refresh();
        let fallback = request.unavailable();
        let task = self.io.spawn(request.execute());
        self.running.replace(Some(task.abort_handle()));
        let weak = Rc::downgrade(self);
        // Await the worker without blocking Slint or sending UI objects across threads.
        slint::spawn_local(async move {
            let response = task.await.unwrap_or(fallback);
            if let Some(controller) = weak.upgrade() {
                let accepted = controller.browser.borrow_mut().finish(response);
                if accepted {
                    controller.running.take();
                    controller.refresh();
                }
            }
        })
        .expect("Slint event loop must be initialized on the main thread");
    }

    fn refresh(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let browser = self.browser.borrow();
        window.set_connected(browser.provider_name().is_some());
        window.set_provider_name(
            browser
                .provider_name()
                .unwrap_or(cirroport_baidu::PROVIDER_NAME)
                .into(),
        );
        window.set_can_load_more(browser.has_more());
        window.set_error_message(
            match browser.error() {
                None => "",
                Some(ListError::InvalidLocation) => "无效的目录或分页位置",
                Some(ListError::Unavailable) => "读取目录失败，请重试",
            }
            .into(),
        );
        for entry in &browser.entries()[self.rows.row_count()..] {
            self.rows.push(FileRow::from(entry));
        }
        window.set_busy(browser.loading());
    }
}

impl From<&Entry> for FileRow {
    fn from(entry: &Entry) -> Self {
        let mut row = Self {
            id: entry.id.as_str().into(),
            name: entry.name.as_str().into(),
            ..Default::default()
        };
        match &entry.kind {
            ItemKind::Folder { locator } => {
                row.is_folder = true;
                row.locator = locator.as_str().into();
            }
            ItemKind::File { bytes } => row.bytes = bytes.to_string().into(),
        }
        row
    }
}

#[cfg(test)]
mod tests;
