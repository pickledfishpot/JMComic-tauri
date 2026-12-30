# 框架初始化记录

## 1. 范围与结论

使用 Tauri 官方 `create-tauri-app` 模板建立 React + TypeScript + Vite + Rust 工程。目前包含工程质量、桌面基础能力、真实 JM 登录、目录、在线阅读、章节下载与离线阅读协议，以及本地 HTTP fixture 契约。真实 JM 已覆盖登录、目录搜索、漫画详情、在线阅读、章节下载和离线阅读；真实封面已接入。真实 JM 登录及 macOS 会话、真实目录搜索人工验收已通过，漫画详情、真实下载与图片人眼验收尚未执行。

当前结论：

- 官方 `greet` 和 opener 示例已移除，React 通过类型化 adapter 调用 Rust `runtime_info` command。
- Node、pnpm、Rust 版本已在仓库固定，ESLint、Prettier、Vitest、Rust 测试和 Clippy 组成本地 `pnpm quality` 门禁。
- macOS 调试构建、`.app` 打包、单实例和窗口状态保存通过；生产/开发 CSP 已配置，opener 权限已移除。
- Windows 共用桌面代码已准备，但尚未在真实 Windows 环境编译或运行。
- iOS Rust 目标检查和无签名调试 IPA 构建通过；模拟器和真机启动尚未验证。
- Android SDK/NDK 暂不可用，未生成 Android 工程。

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

主要工程内容：

- `src/`、`index.html`、`vite.config.ts`：React 前端与本地组件测试。
- `src/platform/runtime.ts`：类型化 Tauri command adapter。
- `Cargo.toml`、`Cargo.lock`、`crates/jmcomic-core/`：Rust workspace、锁文件和独立核心 crate。
- `src-tauri/src/`：Tauri IPC、桌面插件、应用状态和平台适配。
- `src-tauri/tauri.conf.json`：应用、构建和生产/开发 CSP 配置。
- `src-tauri/capabilities/default.json`：仅保留 `core:default`。
- `src-tauri/gen/apple/`：Tauri 生成的 iOS 工程。

`com.fish.jmcomic.tauri` 是当前模板 identifier，首个公开版本前仍需单独确认。应用身份、签名和备份规则属于发布边界，不在框架阶段临时承诺。

## 3. 实际版本

以下版本来自当前锁文件和工具输出，不是最低兼容版本声明：

| 组件 | 实际版本 |
| --- | --- |
| Node.js | 24.24.0 |
| pnpm | 12.6.0 |
| rustup | 1.29.4 |
| Rust/Cargo | 1.101.0 |
| Tauri CLI / Rust `tauri` | 2.13.1 |
| `tauri-build` | 2.8.1 |
| `@tauri-apps/api` | 2.13.0 |
| `tauri-plugin-single-instance` | 2.5.5 |
| `tauri-plugin-window-state` | 2.5.1 |
| React / React DOM | 19.3.1 |
| TypeScript | 6.0.3 |
| Vite | 8.4.6 |
| React Router | 7.18.8 |
| TanStack Query | 5.108.11 |
| Zustand | 5.1.1 |
| `ts-rs` | 12.0.1 |
| `reqwest` | 0.13.5 |
| `aes` / `ecb` | 0.9.4 / 0.2.1 |
| `base64` / `md-5` | 0.23.1 / 0.11.0 |
| `image` | 0.25.10 |
| `rusqlite` | 0.44.0 |
| `keyring` | 4.2.0 |
| Vitest | 5.1.2 |
| ESLint | 10.17.0 |
| Prettier | 3.10.3 |

初始化优先采用当前最新稳定版。TypeScript `7.1.2` 虽已发布，但最新稳定 `typescript-eslint@8.77.0` 的 peer 范围为 `>=4.8.4 <6.1.0`，因此保留当前兼容的最新稳定 TypeScript `6.0.3`，没有忽略 peer 警告或使用 beta 依赖。

版本固定方式：

- `.nvmrc` 固定 Node.js，`packageManager` 固定 pnpm，`.npmrc` 启用 `engine-strict`。
- `rust-toolchain.toml` 固定 Rust `1.101.0`、rustfmt 和 Clippy。
- `pnpm-lock.yaml` 与 `Cargo.lock` 固定实际依赖解析结果。
- Rustup 更新通过 rsproxy 直连完成；镜像环境仅用于该次命令，未写入持久配置。

## 4. 本地质量门禁

```bash
pnpm quality
```

该命令依次执行：

1. Prettier 与 `cargo fmt --check`。
2. ESLint。
3. React 和 Vite/Vitest 配置的 TypeScript 检查。
4. Vitest + Testing Library 组件测试。
5. Rust 单元测试。
6. `cargo clippy -- -D warnings`。

当前结果：

- React：48 个测试通过，覆盖桌面侧边栏、移动底部导航与沉浸阅读、真实目录初始引导、分页与排序、真实封面异步加载与占位、详情收藏、多章节下载、阅读缩放、HTTP 图片异步重试、离线错误隔离、收藏、阅读预取、缓存清理、阅读进度和 PoC 交互。
- Rust workspace：171 个测试通过，其中 core 151 个、Tauri 20 个；包含 ts-rs 导出、真实登录签名与 AES 黄金向量、登录 Cookie 和版本化会话契约、真实目录/阅读签名与解密、分页与排序参数、真实封面 CDN 与 404 回退、真实图片 CDN 与反分割、GIF/APNG/动画 WebP 旁路、真实 MIME 缓存与下载、真实 PNG 下载到离线全链路、目录与阅读 HTTP fixture 契约、schema v9 升级、下载队列与暂停恢复、预取并发、HTTP 协议不回退 mock、路径安全、阅读进度和收藏。
- 格式、lint、类型检查和 Clippy 全部通过。
- 按当前要求不配置 GitHub CI，质量检查在本地运行。
- 测试不访问真实 JM 站点，不依赖账号、Cookie 或真实评论操作。

## 5. macOS/Windows 桌面框架

共同能力：

- `runtime_info` 使用 serde 返回 camelCase 结构，React 以 ts-rs 生成的 `RuntimeInfo` 类型调用。
- `crates/jmcomic-core` 不依赖 Tauri，提供 mock Transport、目录、SQLite、图片和下载状态机。
- `src/platform/generated/` 由 `cargo test --workspace` 自动生成，不手动编辑；`src/platform` 保留轻量 `invoke`/`listen` adapter。
- `jmimg://localhost/<image-id>` 不经过 JSON/base64；封面与在线 mock 阅读页由 core 生成，`offline-*` ID 经完整清单和 canonicalize 校验后读取下载目录。
- PoC 与正式章节下载分别管理；core 负责 `.part`、原子替换、取消、完整页恢复和持久化状态，事件类型由 ts-rs 生成。
- 桌面依赖仅添加到 macOS、Windows、Linux target cfg；移动端不会被迫链接桌面插件。
- single-instance 在其他插件之前注册，第二次启动时显示、取消最小化并聚焦已有 `main` 窗口。
- window-state 与 single-instance 一起在 Builder 阶段注册，确保捕获窗口 ready 事件。
- CSP 限制默认来源、IPC、图片、样式、字体、对象、base URI 和 frame ancestors；开发 CSP 单独允许 Vite HMR WebSocket。
- opener 插件及其 JS/Rust 依赖、capability 权限均已移除。

桌面应用装配：

- `AppLayout` 通过共享 runtime 查询的 `RuntimeInfo.desktop` 选择 `DesktopLayout` 或 `MobileLayout`，不使用 User-Agent；runtime 查询永不过期，布局与设置页共享缓存。
- `DesktopLayout` 保留侧边栏、折叠、退出和开发 PoC 入口；`AppOutlet` 与 `useLogout` 在两个平台布局间复用。
- HashRouter 默认进入 `/library`，并提供 `/library/:id`、`/reader/:chapterId`、`/offline`、`/offline/:chapterId`、`/downloads`、`/history`、`/favorites`、`/settings` 和 `/dev/poc`。
- `VITE_ENABLE_POC=false` 可关闭 PoC 导航入口和路由。
- TanStack Query 管理 command 查询、变更、缓存失效和错误状态。
- Zustand 仅保存侧栏折叠和阅读缩放偏好等少量 UI 状态，不保存下载等领域数据。
- `DownloadEventsProvider` 统一订阅下载事件并失效快照查询；路由级错误边界隔离页面渲染错误。
- 目录搜索页默认读取真实 JM 目录，可显式切换 mock；下载页读取正式章节持久化任务，设置页显示运行时信息和在线阅读缓存占用并支持清理；PoC 任务仅出现在开发页面。

移动布局骨架：

- `MobileLayout` 提供顶部栏和目录、图库、收藏、下载、最近、设置六项底部导航，导航配置与桌面共享，PoC 不进入移动导航。
- `/reader/:chapterId` 与 `/offline/:chapterId` 使用沉浸模式，隐藏顶部栏和底部导航，保留阅读器自己的返回操作。
- `index.html` 使用 `viewport-fit=cover`；顶部栏、底部导航和页面内容通过 `env(safe-area-inset-*)` 预留系统区域，触摸目标至少 44px。
- 组件测试覆盖 Android/iOS runtime 下的底部导航与沉浸路由；真实 Android/iOS safe area、键盘、返回键、旋转和 WebView 行为尚未验收。
- debug 构建可设置 `JMCOMIC_FORCE_MOBILE_LAYOUT=1` 在桌面系统预览移动布局，release 忽略该变量；预览不改变真实平台能力。

登录与会话：

- `SessionService` 在 core 中组合异步 `SessionTransport` 与 `SecureStore`，不依赖 Tauri 或 Keychain 类型。
- 默认 `HttpSessionTransport` 使用真实 JM 登录，集中实现请求签名、AES-256-ECB 解密、字符串用户 ID、AVS/Cookie 提取和禁止重定向；权威协议见 `docs/auth-protocol.md`。
- 只有登录完整成功才写入会话；密码错误和网络失败不写 Cookie，失败登录不覆盖已有有效会话。
- 安全存储保存带版本、绑定域名、Cookie 和用户信息的 JSON 载荷；恢复只读取本地载荷，损坏或跨域秘密按失效清理，密码不持久化。
- macOS 通过稳定版 `keyring` 使用 Keychain，service 为 `com.fish.jmcomic.tauri`，account 为 `jm-session`；Windows 和移动端安全存储验证暂缓。
- 前端只接收 `SessionView`，不读取 Cookie 或密码；`AuthGate` 保护现有应用路由。
- 设置 `JMCOMIC_SESSION_MODE=mock` 使用内存 mock，账号为 `demo` / `correct-password`；`JMCOMIC_SESSION_BASE_URL` 可注入本地 HTTP fixture，mock 模式与该地址互斥。
- 登录、退出、恢复隔离、签名、解密、Cookie、错误、超时和响应上限自动化测试已通过；真实 JM 登录及 macOS 会话人工验收已通过。Windows 和真实移动端认证与安全存储仍未验收。

目录与搜索：

- `CatalogService` 通过异步 `CatalogTransport` 查询，不依赖 Tauri 或 React；`catalog_search` 和 `catalog_detail` command 不执行阻塞网络 I/O。
- 默认 `JmCatalogTransport` 使用真实 `/search/` 与 `/album/` 协议，复用统一签名和 AES 解密；请求动态只读 `SecureStore`，仅向绑定域名注入 Cookie，匿名目录请求允许无 Cookie。
- 真实空白查询不访问上游；搜索兼容字符串/数字总数、作者单值/数组和数字/字符串 ID，详情保留源章节顺序，空 `series` 回退作品自身单章，缺失作品不生成伪 ID。
- `JMCOMIC_CATALOG_MODE=mock` 显式选择内存 fixture；`JMCOMIC_CATALOG_BASE_URL` 保留原有 `HttpCatalogTransport` 的 `<基础地址>/search` 与 `<基础地址>/detail` fixture 契约，完整离线开发需同时设置 `JMCOMIC_SESSION_MODE=mock`。
- 真实目录和 HTTP fixture 均使用一次性 loopback server 测试签名、参数编码、Cookie、字符串 ID、非 200、无效 JSON、响应上限和超时，不访问真实 JM。权威真实协议见 `docs/catalog-protocol.md`。
- 目录搜索页使用 TanStack Query 调用 `catalog_search`，以“关键词 + 页码 + 排序”隔离缓存，支持分页、四种排序和旧数据占位；真实空查询显示搜索引导。详情页调用 `catalog_detail`，真实封面使用 `jm-cover-<漫画 ID>` 和 `load_catalog_cover` 异步加载，失败显示占位与手动重试。真实目录搜索 macOS 人工验收已通过，漫画详情、真实封面、真实下载与图片人眼验收尚未执行。
- 本地 fixture server 只用于开发测试，应用不启动独立业务服务。

最小阅读器：

- `ReaderService` 通过独立 `ReaderTransport` 查询章节，`reader_chapter` 返回有序 `ReaderPage`、空图片状态和前后章摘要；真实模式通过独立 `catalogId` 还原漫画上下文，详情、历史和前后章导航均保留该参数。
- 默认 `JmReaderTransport` 接入真实 `/chapter/`、`chapter_view_template`、`/album/` 和图片 CDN；真实静态图片按协议反分割，GIF/APNG/动画 WebP 原样返回。API 最大 1 MiB、图片最大 20 MiB，API/图片超时分别为 10/30 秒，解码具有尺寸和内存上限，CPU 工作进入阻塞任务池。
- `JMCOMIC_READER_BASE_URL` 保留 `HttpReaderTransport` fixture，`JMCOMIC_READER_MODE=mock` 显式选择内存 mock。真实协议见 `docs/jm-reader-protocol.md`，本地 fixture 见 `docs/reader-protocol.md`；应用不启动独立后端，真实图片人眼 review 尚未执行。
- 详情章节进入 `/reader/:chapterId`，页面以竖向图片展示页码，支持空图片、错误重试、返回详情和前后章导航；图片保留稳定宽高，非首屏原生懒加载，恢复进度目标页临时提升为 eager。
- `reader_prefetch_plan` 按当前页、前向 8 页、后向 2 页生成计划，React 最多启动两个预取 worker 并以章节代次忽略旧计划；Tauri 对计划内图片在途去重，以全局两个许可限制实际 Transport 并发，预取失败不打断可见阅读。
- HTTP/JM 模式下 `jmimg` 未命中只返回错误，不回退 mock 或阻塞协议线程；`ReaderImage` 调用 `load_reader_image` 填充缓存后以本地 `retry` URL 重试，最终失败展示手动重试，离线图片不调用在线加载。
- `ReaderImageCache` 默认最多 32 张、总计 32 MiB，按 LRU 淘汰并拒绝单张超限图片；`ReaderDiskCache` 使用应用缓存目录的 `reader-images` 和 `reader_image_cache` 索引，默认上限 256 MiB，记录大小、校验值、访问顺序和真实 MIME，文件经唯一 `.part` 与原子重命名提交。
- 在线 `reader-*` 与真实 `jm-*` 按“内存 → 磁盘 → Transport”读取，异步预取的磁盘操作进入阻塞任务池；读取校验 canonicalize、大小和校验值，损坏、缺文件和路径逃逸会失效并回源，`offline-*` 仍只读受控下载文件。
- 设置页通过 `reader_cache_usage` 和 `clear_reader_cache` 展示与清理缓存；清理代次和磁盘操作锁阻止旧 Transport 写回，只删除在线阅读缓存，不影响下载、离线、收藏或阅读进度。
- 在线与离线阅读共用 Zustand persist 缩放偏好，支持适应宽度、基于 720px mock 页宽的 50%–200% 缩放、25% 步进、100% 重置、横向滚动和 `+`、`-`、`0` 快捷键；缩放不改变缓存键、下载文件或阅读页码。
- 不同 `reader-*` mock 图片 ID 由 `jmimg` 返回不同 SVG，真实 `jm-*` 返回 PNG、JPEG、WebP 或 GIF，验证多页图片不经过 JSON/base64；真实静态图片反分割与动画旁路已实现，双指手势、自动滚动和桌面四种阅读模式尚未实现。

正式多章节下载队列：

- 共享 `poc.sqlite` 使用 schema v9，包含 `chapter_download_task`、`chapter_download_page.content_type`、漫画标题/作者元数据、持久化 `queue_order` 和带真实 `content_type` 的 `reader_image_cache` 索引；v1/v2/v5/v6/v7/v8 可升级且保留既有数据，高版本 schema 拒绝启动，连接设置 5 秒 `busy_timeout`。
- `DownloadService` 以独立 `catalogId` 和章节 ID 创建任务，新任务、重试和暂停恢复进入队尾；Tauri 保持唯一调度 worker 和一个活动章节任务，页内串行下载，当前任务完成、暂停、取消或失败后自动推进队列，空章节不能创建任务；桌面 mock 每页延迟 1 秒，便于人工验收进度、暂停和取消。
- 页面完成文件位于应用数据目录的 `chapter-downloads/<catalog-id>/<chapter-id>/`，使用真实扩展名和对应 `.part` 临时文件与原子重命名，清单保存真实 MIME，不向 React 暴露本地路径。
- 支持 queued 直接暂停/取消、running 通过独立标记在页面操作边界暂停/取消，失败、取消或暂停后的显式恢复与重试、完整页断点、缺失文件重下，以及重命名后数据库未提交的对账；重启保留 queued 并恢复调度，paused 保持暂停，仅将 running 中断标记为 failed。页内并发尚未实现。
- `delete_chapter_download` 对 completed/failed/cancelled/paused 幂等删除，Tauri 与提交、重试和 worker 活动检查互斥；core 校验受控目录后删除章节文件、残留 `.part` 和任务记录，缺文件仍允许索引清理，queued/running 必须先取消。删除后收藏与进度保留，离线入口动态失效。
- 详情页下载按钮通过 `download_chapter` 携带 `catalogId` 连续提交任务，下载页通过 `chapter_downloads` 展示排队位次与进度，并以 `pause_chapter_download`、`resume_chapter_download`、`cancel_chapter_download`、`delete_chapter_download` 和 `chapter-download-progress` 支持暂停恢复、取消、二次确认删除与缓存失效；失败重试和暂停恢复同样保留漫画上下文。

本地图库与离线阅读：

- `OfflineService` 只依赖 SQLite 和应用下载目录，不接收 Transport；`/offline` 支持按漫画、作者和章节标题搜索已完成章节。
- 只有任务完成、全部页面记录完成、页序连续、清单格式受支持且对应扩展名文件仍位于下载根目录内的章节才会展示；缺页、缺失文件、未知 MIME 和路径逃逸均不可读。
- `/offline/:chapterId` 复用竖向阅读器，提供本地图片、页码、空/错误状态和已完成章节间的前后章导航，不调用在线 `reader_chapter`；真实 PNG 下载到离线全链路具有 core 自动化覆盖。
- `jmimg` 的 `offline-*` 分支按清单解析页码、真实 MIME 和扩展名，canonicalize 下载根目录与目标文件，不提供任意路径或任意文件夹扫描。
- v2 旧任务的空漫画元数据以漫画 ID 和未知作者回退；新建或再次提交下载会写入完整标题与作者。

阅读进度与最近阅读：

- `reading_progress` 按章节保存漫画元数据、页码、总页数和 Unix 毫秒时间戳；时间戳在 TypeScript 中显式导出为安全整数 `number`。
- `ReadingService` 校验页码和 ID，支持幂等更新、重启恢复及最多 20 条最近阅读，并通过当前本地文件完整性动态计算 `offlineAvailable`。
- `useReadingProgress` 使用 IntersectionObserver 选择最前可见页，250ms 防抖调用 `save_reading_progress`；恢复时仅定位一次并等待目标图片 load，定位前暂停覆盖旧进度，离开章节时补写，保存失败不打断阅读。
- `/history` 展示漫画、章节、作者和页码进度，按离线可用性选择 `/offline/:chapterId` 或 `/reader/:chapterId` 继续阅读。

本地收藏：

- schema v5 新增 `favorite_catalog`，以漫画 ID 幂等收藏，重复收藏更新标题、作者和封面但保留创建时间。
- 详情页通过 `favorite_get`、`favorite_add` 和 `favorite_remove` 切换状态，收藏变化统一失效收藏查询。
- `/favorites` 支持漫画标题/作者搜索、取消收藏和进入详情；`favorite_search` 动态计算 `offlineChapterId`，仅在文件完整时提供离线入口。
- 分组、云同步和真实 JM 收藏未接入。

macOS 已执行：

```bash
pnpm tauri build --debug --no-bundle
pnpm tauri build --debug --bundles app
```

验证结果：

- 桌面可执行文件和 `target/debug/bundle/macos/jmcomic-tauri.app` 构建成功。
- 第二次启动退出码为 `0`，运行中的实例数保持为 `1`。
- `.app` 可启动并通过 AppleScript 正常退出。
- `~/Library/Application Support/com.fish.jmcomic.tauri/.window-state.json` 已写入 `main` 窗口的宽度、高度、位置、可见和装饰状态。
- 最初在 `setup` 中注册 window-state 时只生成空 `{}`；改到 Builder 阶段后状态正常保存。当前以非空真实状态为准。
- 自动化迁移测试已创建并升级 `poc.sqlite`，当前目标 `PRAGMA user_version` 为 `9`，`chapter_download_task` 包含 `queue_order`，`chapter_download_page` 与 `reader_image_cache` 均包含真实 `content_type`；本轮未启动 `.app` 验证真实数据库升级。
- macOS 人工 UI 验收已通过：目录与协议图片、延迟下载与取消、正常完成、失败注入后重试、退出重开后的目录和任务恢复。
- 目录卡片进入详情、返回搜索、两组有序章节、空章节和窄窗口布局已通过 macOS 人工验收。
- 多页阅读图片、页码、前后章导航、返回详情、空图片和窄窗口阅读布局已通过 macOS 人工验收。
- 在线阅读快速滚动、前后章切换、非首页进度恢复，以及离线图片与导航回归已通过 macOS 人工验收；预取范围、双并发、代次隔离和 LRU 缓存具有 Rust 与 React 自动化覆盖。
- 阅读缩放按钮、适应宽度、100% 重置、快捷键、横向滚动、偏好保留和离线回归已通过 macOS 桌面人工验收；强制移动布局预览和后续缩放体验优化暂缓。
- 本地 HTTP 章节与 SVG 阅读、缓存未命中异步重试、正式章节下载和离线阅读已通过 macOS 人工验收。
- 阅读缓存重启复用、设置页占用展示、清理后归零、在线缓存重建，以及下载、收藏、最近阅读和离线数据隔离已通过 macOS 人工验收。
- 正式章节下载创建、进度展示、取消和断点重试已通过 macOS 人工验收；重启与文件对账具有 Rust 自动化覆盖。
- 多章节连续提交、持久化排队位次、排队取消后重试、运行取消和完成后自动接续已通过 macOS 人工验收。
- 下载删除确认与保留、终态文件清理、活动任务先取消、离线入口失效且收藏与进度保留，以及删除后重新下载已通过 macOS 人工验收。
- 排队暂停与恢复、运行暂停后的队列接续、完整页断点恢复、重启保持暂停和暂停任务删除已通过 macOS 人工验收。
- 本地图库搜索、离线多页图片、前后章导航、返回图库和元数据补齐已通过 macOS 人工验收。
- 阅读页码恢复、可见页保存、最近阅读更新和离线续读已通过 macOS 人工验收。
- 桌面侧边栏回归、强制移动布局的顶部栏、底部导航和阅读沉浸模式已通过 macOS 人工预览。
- 详情收藏切换、收藏搜索、取消收藏、离线入口和六项移动导航已通过 macOS 人工验收。
- 尚未做签名、公证或 DMG 安装验收。

Windows 当前限制：

- 单实例和窗口状态使用与 macOS 相同的桌面实现，但没有在 macOS 上交叉冒充 Windows 验证。
- Windows 编译、启动、第二实例聚焦、窗口状态恢复、WebView2、NSIS 和实际安装仍需在 Windows 环境完成。

## 6. iOS 初始化与验证

当前环境：

- Rust/Cargo 1.101.0，由 rustup 管理。
- Xcode 27.3、iPhoneOS 27.3 SDK。
- CocoaPods 1.17.0、XcodeGen、libimobiledevice。
- Rust targets：`aarch64-apple-ios`、`aarch64-apple-ios-sim`、`x86_64-apple-ios`。

初始化工程：

```bash
pnpm tauri ios init
```

工程位于 `src-tauri/gen/apple/`，包含 Xcode project、`Podfile`、`project.yml` 和应用资源。

检查 Rust iOS target：

```bash
PATH="$HOME/.cargo/bin:$PATH" cargo check \
  --manifest-path src-tauri/Cargo.toml \
  --target aarch64-apple-ios
```

仅验证无签名框架构建：

```bash
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri ios build --debug --no-sign
```

当前已生成 `src-tauri/gen/apple/build/arm64/jmcomic-tauri.ipa`，该产物只用于编译验证，不作为真机发布包。

正式调试或真机构建前，需要在 Xcode 的 Signing & Capabilities 中配置 Development Team，然后运行：

```bash
pnpm tauri ios build --debug
```

当前尚未完成模拟器和真机启动验证。本机 CoreSimulator `1215.2.0` 低于 Xcode 要求的 `1215.3.0`；可在环境完整的开发设备上继续验证。桌面框架和插件发生变更后，也应重新执行 Rust 检查与 iOS 构建。

## 7. Android 初始化状态

已尝试：

```bash
pnpm tauri android init
```

初始化在 SDK 检查阶段失败：

```text
Android SDK not found at /Users/fish/Library/Android/sdk
```

当前不急于在本机补齐 Android 环境，可移到已有完整工具链的开发设备。`src-tauri/gen/android` 尚未生成，未进行 Gradle、模拟器或真机验证。

需要在本机准备时，优先安装 Android Studio，并通过 SDK Manager 安装最新稳定版 Android SDK Platform、Platform-Tools、Build-Tools、Command-line Tools 和 NDK (Side by side)。Java 使用 Android Studio 自带 JBR。

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export ANDROID_HOME="$HOME/Library/Android/sdk"
export NDK_HOME="$ANDROID_HOME/ndk/<已安装版本>"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"

rustup target add \
  aarch64-linux-android \
  armv7-linux-androideabi \
  i686-linux-android \
  x86_64-linux-android

pnpm tauri android init
```

模拟器可在 Android Studio Device Manager 中创建；真机验证还需要开发者选项和 USB 调试。

## 8. 当前待办

- 在 Windows 环境验证桌面构建、单实例、窗口状态、WebView2 和安装链。
- 在工具链完整的设备上重新验证 Android/iOS 工程及启动。
- 处理 CoreSimulator 版本不匹配和 iOS Development Team。
- 在 Windows 完成 PoC 的真实 WebView UI 冒烟，检查目录、图片显示、下载进度、取消和重启恢复；macOS 五项人工 UI 验收已通过。
- 将当前桌面 mock PoC 扩展到 Android/iOS 后，再验收四端共同 PoC。
- 后续真实业务实现继续复用 core 与 Transport 边界，不把上游协议写入 React 或 Tauri command。
