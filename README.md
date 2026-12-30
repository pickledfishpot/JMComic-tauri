# JMComic-tauri

独立的 Windows、macOS、Android、iOS 漫画阅读客户端，使用 Tauri v2、React、TypeScript、Vite 和 Rust。

当前包含四端框架、桌面/移动平台布局、真实 JM 登录与会话安全存储、目录搜索、漫画详情、阅读器、正式多章节下载队列、本地图库、最近阅读、本地收藏和独立 PoC。真实 JM 当前仅覆盖登录，目录、阅读和下载仍使用 mock；真实 JM 登录及 macOS 会话人工验收已通过。在线与离线阅读共用 50%–200% 缩放、适应宽度、快捷键和本地偏好。在线阅读支持懒加载、当前页驱动的前向 8 页/后向 2 页预取、最多 2 个在途请求，以及有界内存和 256 MiB 磁盘缓存；设置页可查看并清理阅读缓存，不影响下载和离线数据。下载任务按提交顺序持久化排队，单活动章节自动推进队列，支持暂停恢复、排队/运行取消、失败重试、重启恢复和非活动任务及文件删除。`/favorites` 支持收藏搜索、取消、详情和离线入口；`/history` 提供最近阅读与在线/离线续读。`AppLayout` 根据 Rust runtime 选择桌面侧边栏或移动底部导航，阅读页支持沉浸模式与 safe area；共享 SQLite schema v7 支持下载、阅读进度、收藏和缓存索引持久化。真实 Android/iOS 环境验证暂缓。

## 环境版本

- Node.js `24.24.0`（`.nvmrc`）
- pnpm `12.6.0`（`packageManager`）
- Rust `1.101.0`（`rust-toolchain.toml`，含 rustfmt、Clippy）

Rust 统一由 rustup 管理，确保 `~/.cargo/bin` 位于 `PATH` 中。

## 常用命令

```bash
pnpm install
pnpm dev                          # 仅启动 Vite 前端
pnpm tauri dev                    # 启动 Tauri 桌面开发模式
pnpm quality                      # 本地格式、lint、类型、测试和 Clippy 门禁
pnpm tauri build --debug --no-bundle
pnpm tauri build --debug --bundles app  # macOS .app
```

在桌面系统预览移动布局（仅 debug 构建生效）：

```bash
JMCOMIC_FORCE_MOBILE_LAYOUT=1 pnpm tauri dev
# 或直接启动已构建的 debug .app 二进制
JMCOMIC_FORCE_MOBILE_LAYOUT=1 target/debug/bundle/macos/jmcomic-tauri.app/Contents/MacOS/jmcomic-tauri
```

启动前需退出已有实例。该变量只用于布局预览，不改变真实平台能力，release 构建会忽略。

单项检查：

```bash
pnpm lint
pnpm typecheck
pnpm test:frontend
pnpm test:rust
pnpm clippy
pnpm format:check
```

当前不配置 GitHub CI，质量检查在本地执行。所有测试默认不访问真实上游。

## 登录与会话 Transport

默认使用真实 JM HTTP 登录，会话秘密进入系统安全存储，不保存密码。显式使用内存 mock 进行离线开发：

```bash
JMCOMIC_SESSION_MODE=mock pnpm tauri dev
```

mock 账号为 `demo / correct-password`。可通过 `JMCOMIC_SESSION_BASE_URL` 注入本地 HTTP fixture；`mock` 模式不能同时配置该地址。协议、安全存储和错误语义见[登录与会话协议](docs/auth-protocol.md)。真实 JM 登录及 macOS 会话人工验收已通过。

## 可选本地 HTTP 目录 mock

默认使用内存目录 fixture。开发时可通过环境变量切换到本地 HTTP mock：

```bash
JMCOMIC_CATALOG_BASE_URL=http://127.0.0.1:8000/api pnpm tauri dev
```

Transport 提供两个 mock endpoint：`GET <基础地址>/search?query=<关键词>` 返回 `CatalogPage`，`GET <基础地址>/detail?id=<字符串 ID>` 返回 `CatalogDetail`，类型均由 Rust 生成。该服务由开发测试自行提供，应用不会启动独立后端；Rust 契约测试会自动启动一次性 loopback server。

## 可选本地 HTTP 阅读 mock

默认使用内存阅读 fixture。启动开发专用阅读 server：

```bash
node scripts/mock-reader-server.mjs
```

再设置环境变量启动应用，阅读器、预取与正式下载会统一使用 HTTP Transport：

```bash
JMCOMIC_READER_BASE_URL=http://127.0.0.1:18080/api pnpm tauri dev
```

请求契约为 `GET <基础地址>/chapter?id=<字符串章节 ID>` 和 `GET <基础地址>/image?id=<字符串图片 ID>`。当前图片仅接受非空 mock SVG，经原始字节返回，不使用 JSON/base64。详见[阅读 HTTP 契约](docs/reader-protocol.md)和 `fixtures/reader/` 脱敏数据。

## 文档

- [文档索引与核心决策](docs/README.md)
- [目标架构](docs/architecture.md)
- [产品与平台行为基线](docs/behavior-baseline.md)
- [四端交付计划](docs/delivery-plan.md)
- [登录与会话协议](docs/auth-protocol.md)
- [阅读 HTTP 契约](docs/reader-protocol.md)
- [框架初始化记录](docs/framework-scaffold.md)
