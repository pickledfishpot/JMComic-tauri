# AGENTS.md

JMComic-tauri：独立的 Windows、macOS、Android、iOS 客户端，使用 Tauri v2、React、TypeScript、Vite 和 Rust。当前包含框架、工程质量、桌面基础能力、真实 JM 登录、目录、在线阅读、章节下载和离线阅读；真实封面已接入。文档索引见 `docs/README.md`。

## 常用命令

```bash
pnpm install
pnpm dev                             # 仅启动 Vite 前端
pnpm tauri dev                       # Tauri 桌面开发模式
pnpm quality                         # 本地完整质量门禁
pnpm tauri build --debug --no-bundle
pnpm tauri build --debug --bundles app  # macOS .app
```

单项检查：

```bash
pnpm lint
pnpm typecheck
pnpm test:frontend
pnpm test:rust
pnpm clippy
pnpm format:check
```

- 当前不配置 GitHub CI，质量检查在本地执行。
- 任务完成必须通过相关测试或构建验证，不能只报告文件已修改。
- 失败命令如实保留关键原始错误；跳过和未验证的平台必须显式说明。

## 工具链与依赖

- Node 使用 `.nvmrc`，pnpm 使用 `packageManager`，Rust 使用 `rust-toolchain.toml`。
- Rust 统一由 rustup 管理，确保 `~/.cargo/bin` 位于 `PATH` 中，不引入 Homebrew Rust。
- 新依赖优先使用当前稳定版，不使用 beta/next 充数；若最新稳定版存在 peer 或兼容冲突，选择最高兼容稳定版并记录原因，不忽略警告。
- `pnpm-lock.yaml`、`Cargo.lock` 必须随依赖变更同步更新。
- 不访问真实 JM 站点作为默认测试前提，不依赖真实账号、Cookie 或真实评论操作。

## 架构边界

```text
React → src/platform 类型化 adapter → src-tauri → Rust core → platform ports
```

- `src/app/`：Providers、HashRouter、桌面/移动平台布局、路由和错误边界。
- `src/features/`：按认证、图库、下载、设置和开发 PoC 拆分页面、组件和 hooks。
- `src/platform/`：唯一 Tauri API 入口，组件不得散落调用 `invoke()`、`listen()`。
- `src/platform/generated/`：由 ts-rs 在 Rust 测试时生成，不手动编辑。
- `src/shared/`：无业务归属的通用组件、类型和工具。
- `AppLayout` 只根据 Rust `RuntimeInfo.desktop` 选择 `DesktopLayout` 或 `MobileLayout`，不使用 User-Agent 猜平台；导航配置与退出逻辑共享，移动阅读页隐藏导航并使用 safe area。
- `src-tauri`：窗口、生命周期、权限、IPC 和平台适配，不承载核心业务规则。
- `crates/jmcomic-core/`：独立 Rust core，必须能脱离 Tauri/WebView 测试，不反向依赖 React 或 Tauri 类型。
- 网络传输、后台下载、安全存储、文件和生命周期通过平台端口注入，不要求所有平台共用同一个 HTTP 栈。
- 上游漫画、章节、图片等 ID 一律使用字符串。
- 大图片和文件不得通过 JSON IPC 整体 base64 传输，优先使用受控自定义协议流式返回。

## 桌面框架约束

- single-instance 必须在其他插件之前注册；第二实例负责显示、取消最小化并聚焦 `main` 窗口。
- window-state 必须在 Builder 阶段与其他桌面插件一起注册，不能延后到错过窗口 ready 钩子的时机。
- 桌面专用依赖只加入桌面 target cfg，不让移动端被迫链接桌面插件。
- macOS 与 Windows 共用桌面实现，但分别验收；macOS 构建成功不代表 Windows 已验证。
- macOS 还需单独验证 WKWebView、Keychain、窗口关闭/退出生命周期、签名、公证和实际安装。
- Windows 还需验证 WebView2、真实启动、第二实例、窗口状态、NSIS 和实际安装。

## 安全约束

- `tauri.conf.json` 的生产 CSP 不得改回 `null`；开发 CSP 与生产 CSP 分开维护。
- capabilities/permissions 默认最小授权，不为方便添加通用 shell、任意文件或任意 URL 打开能力。
- 新增插件前核对四端支持范围和实际权限，不按插件名称推断行为。
- Cookie/session 等秘密进入平台安全存储，不写日志，不明文放入 UserDefaults/DataStore。
- 上游输入、下载文件名、归档路径和本地路径均按不可信数据校验。
- 不用开放 loopback 服务或通配 CORS 替代 Tauri 权限设计。

## 测试与格式化

- React 使用 Vitest + Testing Library，Tauri adapter 使用类型化 mock。
- Rust 纯函数和状态机使用单元测试；平台端口使用 fake 验证取消、乱序和恢复。
- 反分割、协议和下载算法使用当前仓库维护的黄金样本、fixture 与故障注入。
- 修改代码后自动运行 formatter，但只格式化本次改动文件。
- 前端使用 Prettier，Rust 使用 `cargo fmt`；Markdown 不自动运行 Prettier。
- 提交前至少运行 `pnpm quality`，桌面改动还需运行相关 Tauri 构建和可行的实际冒烟。

## 文档规范

- 项目文档自包含，不引用其他仓库路径，不把外部源码作为理解本项目的必要前提。
- 初始化与验证章节只保留最新状态、正确命令和剩余待验项，不保留历史故障与排障过程。
- 文档不记录日期，时间由 Git 提交历史表达。
- 功能或架构行为变化时同步更新 `docs/`；阶段状态更新 `docs/delivery-plan.md`，框架验证更新 `docs/framework-scaffold.md`。
- 已验证事实、规划假设和平台待验项必须分开描述。
