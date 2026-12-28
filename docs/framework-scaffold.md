# 框架初始化记录

## 1. 范围与结论

2026-12-28 使用 Tauri 官方 `create-tauri-app` 模板建立 React + TypeScript + Vite + Rust 工程。本轮只验证框架，不包含 JM 协议、页面、存储、下载或其他业务实现；现有 `greet` 仅为官方模板示例。

当前结论：

- 官方模板和依赖锁文件已建立，原有规划文档已保留。
- macOS 主机上的桌面前端、Rust 编译、链接和官方示例进程启动冒烟通过，未生成安装包。
- iOS Rust 目标检查和无签名调试 IPA 构建通过；模拟器受 CoreSimulator 版本不匹配阻断，真机签名和启动尚未验证。
- Android SDK/NDK 尚不可用，未生成 Android 工程。
- macOS 仅完成官方示例进程启动冒烟；Windows 尚未验证，Android 等待 SDK/NDK，iOS 尚未在模拟器或真机启动，四端阶段 0 尚未完成。

## 2. 初始化方式

模板在独立空目录生成，再合并到项目根目录；合并时排除 `.git` 和 `docs`，没有覆盖既有规划文档。

```bash
pnpm dlx create-tauri-app@latest jmcomic-tauri \
  --manager pnpm \
  --template react-ts \
  --identifier com.fish.jmcomic.tauri \
  --tauri-version 2 \
  --yes
```

主要生成内容：

- `src/`、`index.html`、`vite.config.ts`：React 官方示例前端。
- `src-tauri/src/`、`Cargo.toml`、`Cargo.lock`：Tauri Rust 入口和锁文件。
- `src-tauri/tauri.conf.json`：应用与构建配置。
- `src-tauri/capabilities/default.json`：默认能力配置。
- `src-tauri/gen/apple/`：后续由 `tauri ios init` 生成的 iOS 工程。

`com.fish.jmcomic.tauri` 只是模板 identifier，不代表已决定与旧 Android/iOS App 同身份升级。模板 `csp: null` 也不是生产安全基线，后续必须单独审查。

## 3. 实际版本

以下版本来自锁文件和 2026-12-28 的 `pnpm tauri info`，不是最低兼容版本声明：

| 组件 | 实际版本 |
| --- | --- |
| Node.js | 24.24.0 |
| pnpm（项目目录内） | 12.6.0 |
| rustup | 1.29.4 |
| rustup stable Rust/Cargo | 1.101.0 |
| Tauri CLI / Rust `tauri` | 2.13.1 |
| `tauri-build` | 2.8.1 |
| `@tauri-apps/api` | 2.13.0 |
| `tauri-plugin-opener` | 2.7.3 |
| React / React DOM | 19.3.1 |
| TypeScript | 6.0.3 |
| Vite | 8.4.6 |

当前只通过锁文件固定实际解析结果，尚未建立 Node、pnpm、Rust 的版本管理文件和 CI 版本门禁。Rustup 更新通过 rsproxy 直连完成，镜像环境仅用于该次命令，未写入持久配置。

## 4. 已执行验证

### 桌面前端与 Rust

```bash
pnpm install
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri build --debug --no-bundle
PATH="$HOME/.cargo/bin:$PATH" cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
```

结果：

- TypeScript 检查和 Vite 生产构建通过，Vite 输出 `✓ built`。
- Rust `dev` profile 编译和链接通过。
- 生成可执行文件 `src-tauri/target/debug/jmcomic-tauri`。
- Rust 模板格式检查通过。
- 使用 `--no-bundle` 是因为本轮只验证框架编译，不验证分发、签名或安装。
- 已启动 `src-tauri/target/debug/jmcomic-tauri`，确认官方示例进程保持运行后主动关闭；未做 GUI 自动化断言，本结果也不能替代 Windows 上的运行验收。

### iOS

```bash
pnpm tauri ios init
```

命令成功，生成 `src-tauri/gen/apple/jmcomic-tauri.xcodeproj`、`Podfile`、`project.yml` 和相关资源。初始化时确认 CocoaPods 1.17.0、XcodeGen 和 libimobiledevice 可用，以下 Rust targets 已安装：

- `aarch64-apple-ios`
- `aarch64-apple-ios-sim`
- `x86_64-apple-ios`

早期环境曾同时存在 Homebrew Rust 与 rustup 管理的 Rust，直接执行 Cargo 检查时出现 `error[E0463]: can't find crate for 'std'`。后续已卸载 Homebrew Rust，统一使用 rustup stable 1.101.0，并确认原 iOS targets 完整保留。最小程序当时已可使用 `aarch64-apple-ios` 标准库编译，但完整项目检查最初被尚未安装的 iOS SDK 阻断：

```bash
PATH="$HOME/.cargo/bin:$PATH" cargo check \
  --manifest-path src-tauri/Cargo.toml \
  --target aarch64-apple-ios
```

关键原始错误：

```text
error: failed to run custom build command for `objc2-exception-helper v0.1.1`
xcrun: error: SDK "iphoneos" cannot be located
```

`xcodebuild -version` 当时确认只有 Command Line Tools：

```text
xcode-select: error: tool 'xcodebuild' requires Xcode, but active developer directory '/Library/Developer/CommandLineTools' is a command line tools instance
```

Xcode 27.3 和 iPhoneOS 27.3 SDK 安装完成后，以下 Rust 全量检查通过：

```bash
PATH="$HOME/.cargo/bin:$PATH" cargo check \
  --manifest-path src-tauri/Cargo.toml \
  --target aarch64-apple-ios
```

直接执行 `pnpm tauri ios build --debug` 时，Xcode 报告未配置 Development Team：

```text
Signing for "jmcomic-tauri_iOS" requires a development team.
```

随后使用不签名模式验证框架构建：

```bash
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri ios build --debug --no-sign
```

构建成功，产物为 `src-tauri/gen/apple/build/arm64/jmcomic-tauri.ipa`。该产物只用于编译验证，未签名，不能作为真机发布包。

Xcode 同时报告本机 CoreSimulator `1215.2.0` 低于所需 `1215.3.0`，模拟器设备支持被禁用。因此目前尚未完成模拟器启动、签名真机构建或真机启动。

### Android

已尝试：

```bash
pnpm tauri android init
```

初始化在 SDK 检查阶段失败：

```text
Android SDK not found at /Users/fish/Library/Android/sdk
```

复查时 `~/Library/Android/sdk` 目录虽存在但为空，`ANDROID_HOME`、`ANDROID_NDK_HOME` 均未设置，也没有可用 NDK。`src-tauri/gen/android` 未生成，未进行 Gradle、模拟器或真机验证。

## 5. 后续前置条件

- Xcode 27.3 和 iPhoneOS 27.3 SDK 已可用，无签名调试构建已通过；后续需处理 CoreSimulator 版本不匹配以验证模拟器，并配置 Development Team 后验证签名和真机。
- 安装 Android SDK、cmdline-tools、平台、build-tools 和 Tauri 所需 NDK，配置 `ANDROID_HOME`/`ANDROID_NDK_HOME` 后重新执行 `pnpm tauri android init`。
- Rust 已统一由 rustup 管理，Homebrew Rust 已卸载；`~/.zshrc` 已将 `$HOME/.cargo/bin` 加入 `PATH`。rustup 1.29.4、stable Rust/Cargo 1.101.0、rustfmt、Clippy 和原有 iOS targets 均已验证。
- 在 Windows 环境单独验证桌面调试启动，不能用 macOS 主机编译结果代替。
- 后续再建立 lint、测试、CI、安全 CSP 和版本管理基线；这些不属于本次已完成的验证。

## 6. Android 环境准备

macOS 上优先安装 Android Studio，并通过 SDK Manager 安装最新稳定版 Android SDK Platform、Platform-Tools、Build-Tools、Command-line Tools 和 NDK (Side by side)。Java 优先使用 Android Studio 自带 JBR，不要求沿用系统当前的 Homebrew Java。

Shell 环境可按实际安装版本配置：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export ANDROID_HOME="$HOME/Library/Android/sdk"
export NDK_HOME="$ANDROID_HOME/ndk/<已安装版本>"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
```

Tauri 官方使用 `NDK_HOME` 指向带版本号的 NDK 目录。准备 Android Rust targets 后再初始化：

```bash
rustup target add \
  aarch64-linux-android \
  armv7-linux-androideabi \
  i686-linux-android \
  x86_64-linux-android

pnpm tauri android init
```

模拟器可在 Android Studio Device Manager 中创建；真机验证还需要启用开发者选项和 USB 调试。
