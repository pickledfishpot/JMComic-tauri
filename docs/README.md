# JMComic-tauri 文档

JMComic-tauri 是独立的 Windows、macOS、Android、iOS 漫画阅读客户端。本文档目录记录产品边界、目标架构、行为基线和四端交付计划。

当前状态：**桌面应用装配、mock 登录会话与纯 mock PoC，尚无真实 JM 上游业务。** React Router、TanStack Query、Zustand、独立 Rust core、ts-rs 类型绑定、SQLite、测试图片协议和下载事件已建立；macOS 会话秘密存入 Keychain，登录、重启恢复、退出及 PoC 五项人工 UI 验收均通过。Windows 和移动端环境验证暂缓。详见[框架初始化记录](framework-scaffold.md)。

## 核心决策

- 使用 Tauri v2，首批发布目标为 Windows、macOS、Android、iOS。
- 使用 React + TypeScript + Vite 构建 WebView 前端，不使用 React Native。
- JM 协议、下载、缓存、图片反分割、持久化等业务最终收敛到共享 Rust 核心。
- Rust core 共享协议、状态机和决策；网络传输、后台下载、安全存储、文件和生命周期通过平台端口注入。
- `src-tauri` 只承担平台集成、权限和 IPC 适配，不承载核心业务规则。
- 应用运行时由 WebView、Rust 和必要的平台适配组成，不依赖独立后端服务。
- 四端共享领域逻辑和基础组件，但允许桌面与移动端采用不同导航、布局和交互。
- 数据格式、应用身份和签名从首个发布版本起保持稳定；应用内数据升级必须可验证、可恢复。

## 文档索引

- [目标架构](architecture.md)：技术边界、模块划分、IPC、平台端口、存储、安全和平台约束。
- [产品与平台行为基线](behavior-baseline.md)：功能范围、共同行为、平台差异和验收要求。
- [四端交付计划](delivery-plan.md)：实施顺序、测试策略、发布门槛和风险。
- [框架初始化记录](framework-scaffold.md)：模板、实际版本、初始化命令、验证结果和移动端环境阻断。

## 文档维护约定

- 项目文档必须自包含，不引用其他仓库路径，也不把外部源码或文档作为理解本项目的必要前提。
- 协议、算法、行为和测试契约需要长期保留时，应在当前仓库内形成权威说明。
- 架构决策变化时，先更新 `architecture.md`，再调整实施计划。
- 阶段状态、验收结果和新增平台限制同步更新到 `delivery-plan.md` 和 `framework-scaffold.md`。
- 已验证事实与待 PoC 假设必须分开描述，不把规划写成已验证能力。
- 上游协议细节只保留一份权威说明，避免在多篇文档中复制后漂移。
- 功能实现与对应文档更新属于同一个功能单元。
