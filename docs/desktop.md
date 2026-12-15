# CirroPort 桌面端开发指南

桌面端是独立的 Rust 可执行程序。当前开发窗口只显示项目名称、连接状态和 Slint 归属信息。登录、文件列表页面、传输界面和窗口材质等待设计稿。打开开发窗口不会导入用户会话、启动 Web 服务、发起网盘请求或写入现有下载记录。

## 本地构建

使用稳定版 Rust 和目标平台的原生编译工具。桌面端与 Web 后端的最低工具链要求不同，Slint 1.19.1 要求 Rust 1.95 或以上，推荐使用最新稳定版。

- Windows 推荐 Rust MSVC 工具链和 Visual Studio C++ 生成工具。使用 MinGW 时，若链接器无法处理中文目录，可在当前 PowerShell 会话设置 `$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'CirroPort-build'`。
- macOS 需要 Xcode Command Line Tools。
- Linux 需要 C/C++ 编译工具、pkg-config、字体与窗口系统依赖。Ubuntu 的依赖列表见 [desktop.yml](../.github/workflows/desktop.yml)。运行窗口还需要图形桌面。

从仓库根目录运行以下命令。

```sh
cargo test --workspace --locked
cargo run --locked -p cirroport
cargo build --release --locked -p cirroport
```

默认产物为 `target/release/cirroport`，Windows 文件名为 `cirroport.exe`。设置了 `CARGO_TARGET_DIR` 时使用该目录下的 `release`。构建原生窗口不需要 Node.js、Vue、WebView 或单独启动后端。首次编译需要下载依赖。

## 代码边界

| 模块 | 职责 |
| --- | --- |
| [desktop/ui/shell.slint](../desktop/ui/shell.slint) | 界面组件和绑定声明。设计稿落地时替换临时布局 |
| [desktop/src/lib.rs](../desktop/src/lib.rs) | 主线程运行 Slint，单个 Tokio 工作线程执行网盘请求。将目录条目增量写入列表模型 |
| [crates/core](../crates/core/src/lib.rs) | `Drive`、目录位置、条目、翻页及过期响应处理。运行时只依赖 Rust 标准库 |
| [crates/baidu](../crates/baidu/src/lib.rs) | 把路径和页码映射为通用目录接口，复用现有的 `NetdiskClient::get_file_list` |
| [backend](../backend) | 保留 Rust 客户端、传输引擎和 Web 服务。桌面端只调用库接口，当前编译依赖仍包含服务端模块 |
| [frontend](../frontend) | 保留 Vue Web 版，支持现有浏览器和 NAS 部署 |

根目录工作区使用独立的 `Cargo.lock`。Web 服务和解密工具仍在各自目录独立构建，分别使用自己的锁文件。修改后端依赖时，同时检查桌面工作区和后端的锁文件。Web 服务可执行文件改为 `cirroport-server`，Web 前端包名为 `cirroport-web`。现有数据库路径、账号文件、日志前缀、环境变量和外部事件字段保持兼容。

## 连接账号和新网盘

每个已登录账号对应一个独立的 `Arc<dyn Drive>`。完成登录后，用该账号绑定的 `Arc<NetdiskClient>` 构造 `BaiduDrive::new(client)`，再交给 `Controller::select`。当前可通过 `cirroport::run(Some(drive))` 注入已有实例。默认入口传入 `None`。禁止将凭证、带签名的链接或原始网络异常放入界面模型。

切换账号或目录时，会取消上一请求、清空可见行并撤销旧请求的有效性。即使旧任务已经完成、响应仍在界面线程排队，过期结果也不会生效。翻页失败后保留已有行和游标，重试继续读取同一页。

新增网盘时，单独实现 `Drive` 并在账号连接处注入。目录标识和翻页游标由适配器解释，界面无需了解百度的页码、文件路径或登录结构。多账号传输仍须遵守 [LICENSE](../LICENSE) 里的任务隔离要求。

## 设计稿接入

| Slint 接口 | 用途 |
| --- | --- |
| `provider-name`、`connected` | 当前服务和连接状态 |
| `busy`、`error-message`、`can-load-more` | 读取进度、可展示的错误和翻页状态 |
| `files` | 行数据包含 `id`、`name`、`is-folder`、`locator` 和 `bytes`，大整数以字符串传递 |
| `open-root()`、`open-folder(locator)`、`load-more()` | 目录导航与翻页 |

Windows 窗口材质、macOS Liquid Glass 和 Linux 的回退效果均未实现。后续平台相关代码放在 `desktop` 内，网盘适配器不依赖窗口系统。设计稿接入时保留 [Slint 所需归属说明](https://www.slint.dev/legal/royalty-free/)，例如把现有 `AboutSlint` 放进可访问的关于对话框。

当前离线测试使用模拟网盘和 Slint 测试后端，不依赖真实账号。跨平台工作流负责构建和测试，不发布二进制文件。实际登录、传输和各系统的窗口观感需在后续接入后分别验证。
