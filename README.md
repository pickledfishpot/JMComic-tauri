# JMComic-tauri

独立的 Windows、macOS、Android、iOS 漫画阅读客户端，使用 Tauri v2、React、TypeScript、Vite 和 Rust。

当前包含四端框架、桌面应用装配、mock 登录会话和纯 mock 桌面 PoC，尚无真实 JM 上游业务。React Router、TanStack Query、Zustand、独立 Rust core、ts-rs 类型绑定、SQLite、测试图片协议和下载事件已建立；登录/恢复/退出使用 mock Transport，macOS 会话秘密存入 Keychain。PoC 五项人工 UI 和登录会话人工验收均已通过；iOS/Android/Windows 环境验证暂缓。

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

## 文档

- [文档索引与核心决策](docs/README.md)
- [目标架构](docs/architecture.md)
- [产品与平台行为基线](docs/behavior-baseline.md)
- [四端交付计划](docs/delivery-plan.md)
- [框架初始化记录](docs/framework-scaffold.md)
