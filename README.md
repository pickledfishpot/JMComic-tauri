# JMComic-tauri

独立的 Windows、macOS、Android、iOS 漫画阅读客户端，使用 Tauri v2、React、TypeScript、Vite 和 Rust。

当前包含四端框架、桌面应用装配、mock 登录会话、目录搜索、漫画详情、最小阅读器和纯 mock 桌面 PoC，尚无真实 JM 上游业务。React Router、TanStack Query、Zustand、独立 Rust core、ts-rs 类型绑定、SQLite、测试图片协议和下载事件已建立；`/library/:id` 展示详情与章节，`/reader/:chapterId` 提供竖向多页图片、空/错误状态和前后章导航。目录 Transport 可使用内存 fixture 或本地 HTTP mock，macOS 会话秘密存入 Keychain。PoC 五项人工 UI 和登录会话人工验收均已通过；iOS/Android/Windows 环境验证暂缓。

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

## 可选本地 HTTP 目录 mock

默认使用内存目录 fixture。开发时可通过环境变量切换到本地 HTTP mock：

```bash
JMCOMIC_CATALOG_BASE_URL=http://127.0.0.1:8000/api pnpm tauri dev
```

Transport 提供两个 mock endpoint：`GET <基础地址>/search?query=<关键词>` 返回 `CatalogPage`，`GET <基础地址>/detail?id=<字符串 ID>` 返回 `CatalogDetail`，类型均由 Rust 生成。该服务由开发测试自行提供，应用不会启动独立后端；Rust 契约测试会自动启动一次性 loopback server。

## 文档

- [文档索引与核心决策](docs/README.md)
- [目标架构](docs/architecture.md)
- [产品与平台行为基线](docs/behavior-baseline.md)
- [四端交付计划](docs/delivery-plan.md)
- [框架初始化记录](docs/framework-scaffold.md)
