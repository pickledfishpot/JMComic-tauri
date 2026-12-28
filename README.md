# JMComic-tauri

独立的 Windows、macOS、Android、iOS 漫画阅读客户端，使用 Tauri v2、React、TypeScript、Vite 和 Rust。

当前只有官方框架示例，尚无 JM 业务实现。macOS 主机上的桌面调试构建和进程启动冒烟已通过；iOS Rust 检查与无签名调试构建已通过，Android 等待 SDK/NDK。目标架构、产品边界和实际验证状态见 [docs/README.md](docs/README.md)。

## 常用命令

```bash
pnpm install
pnpm dev                          # 仅启动 Vite 前端
pnpm tauri dev                    # 启动 Tauri 桌面开发模式
pnpm tauri build --debug --no-bundle
```

## 文档

- [文档索引与核心决策](docs/README.md)
- [目标架构](docs/architecture.md)
- [产品与平台行为基线](docs/behavior-baseline.md)
- [四端交付计划](docs/delivery-plan.md)
- [框架初始化记录](docs/framework-scaffold.md)
