use super::*;
use cirroport_core::{Directory, Listing, Page};

struct ExampleDrive;

impl Drive for ExampleDrive {
    fn provider_name(&self) -> &'static str {
        "Test drive"
    }

    fn list(&self, dir: Directory) -> Listing<'_> {
        Box::pin(async move {
            let kind = match dir.folder.as_deref() {
                None => ItemKind::Folder {
                    locator: "opaque-id".into(),
                },
                Some("opaque-id") => ItemKind::File { bytes: 1_u64 << 40 },
                _ => return Err(ListError::InvalidLocation),
            };
            Ok(Page {
                entries: vec![Entry {
                    id: u64::MAX.to_string(),
                    name: "文件".into(),
                    kind,
                }],
                next: None,
            })
        })
    }
}

#[test]
fn headless_window_routes_navigation_and_clears_the_list_on_sign_out() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    let window = Shell::new().unwrap();
    let runtime = Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let controller = Controller::bind(&window, runtime.handle().clone());
    controller.select(None);
    assert!(!window.get_connected());
    assert!(!window.get_busy());
    assert_eq!(window.get_files().row_count(), 0);

    controller.select(Some(Arc::new(ExampleDrive)));
    assert!(window.get_connected());
    assert!(window.get_busy());
    assert_eq!(window.get_provider_name(), "Test drive");

    let tick = slint::Timer::default();
    let shell = window.as_weak();
    tick.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(5),
        move || {
            if !shell.unwrap().get_busy() {
                slint::quit_event_loop().unwrap();
            }
        },
    );
    // Fail a broken event-loop bridge instead of hanging the test runner.
    let timeout = slint::Timer::default();
    timeout.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_secs(5),
        || {
            slint::quit_event_loop().unwrap();
        },
    );
    slint::run_event_loop_until_quit().unwrap();
    assert!(!window.get_busy());
    let folder = window.get_files().row_data(0).unwrap();
    assert!(folder.is_folder);
    window.invoke_open_folder(folder.locator);
    assert_eq!(window.get_files().row_count(), 0);
    slint::run_event_loop_until_quit().unwrap();
    let file = window.get_files().row_data(0).unwrap();
    assert!(!file.is_folder);
    assert_eq!(file.id, u64::MAX.to_string());
    assert_eq!(file.bytes, (1_u64 << 40).to_string());
    controller.select(None);
    assert!(!window.get_connected());
    assert_eq!(window.get_files().row_count(), 0);
}
