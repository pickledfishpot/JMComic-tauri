# 目标架构

## 1. 背景与目标

JMComic-tauri 是独立的 Windows、macOS、Android、iOS 客户端，采用统一业务核心、分平台 UI 和必要的原生能力适配。产品与行为要求见[产品与平台行为基线](behavior-baseline.md)。

目标：

- 四端共享 JM 协议、下载、缓存、图片处理和数据模型。
- 主要运行时代码由 TypeScript 与 Rust 组成，少量 Kotlin/Swift 仅用于 Tauri 平台插件和系统能力适配。
- 不引入独立后端 sidecar，避免额外的进程监督、本地端口和移动端打包限制。
- 将上游协议与 UI、Tauri API、具体网络传输解耦，允许独立测试和复用。
- 数据格式、应用身份和签名从首个发布版本起可长期维护。

首版不包含：

- 云同步或跨设备同步。
- 自动更新；后续单独设计，不阻塞首版。
- 用一套响应式页面强行覆盖桌面和移动端全部交互。

## 2. 技术决策

### 2.1 Tauri v2

- 使用正式发布的 Tauri v2，并锁定 Rust crate、CLI、JS API 和插件版本。
- 不直接依赖 Tauri 开发分支或本地框架工作树。
- Rust 工具链不得低于所选 Tauri 版本的 MSRV；在仓库中显式记录并由本地质量门禁验证。
- 首期只支持 Windows、macOS、Android、iOS，插件引入前必须核对四端支持矩阵。

### 2.2 React + TypeScript

选择 React 的主要原因是长期生态、复杂交互组件、人员可得性和多端产品演进，不是 Tauri 集成或渲染性能差异。

默认技术组合：

- React + TypeScript + Vite。
- React Router：路由与导航。
- TanStack Query：Tauri command 的查询、缓存和请求状态。
- Zustand：少量全局 UI 与会话状态。
- TanStack Virtual：章节、漫画和下载列表虚拟化。
- 动画和手势库按阅读器需求引入，不预先堆叠依赖。

React 运行在 Tauri WebView 中，不是 React Native，不能直接使用 React Native 组件或原生模块。

### 2.3 Rust 模块化单体

- 业务核心首先是一个边界清晰的 Rust library，不依赖 Tauri 类型。
- `src-tauri` 是薄适配层，负责窗口、生命周期、权限、IPC 和平台插件。
- 核心业务不得散落在 `#[tauri::command]` 函数中。
- 异步任务使用 Rust async runtime；不得在 IPC 或 UI 回调线程执行阻塞 I/O 和 CPU 密集图片处理。
- 按模块划分职责，只有出现独立编译或复用需求时才拆成更多 crate。

### 2.4 共享决策与平台传输分离

Rust core 负责请求构造、签名、Cookie、路由、重试、下载状态机和恢复决策，但不强制所有字节传输都使用同一个 Rust HTTP crate。

平台端口至少包括：

- `Transport`：异步 HTTP 请求、响应头、Cookie 和代理能力。
- `BackgroundTransport`：iOS 后台 URLSession 等系统传输。
- `DownloadKeepAlive`：Android 前台服务、通知和超时处理。
- `SecureStore`：Windows DPAPI、macOS Keychain、Android Keystore、iOS Keychain。
- `FileStore`：应用目录、沙箱、原子替换、空间检查和授权访问。
- `ImageDecoder`：平台降采样/OOM 策略，或经 benchmark 验证后的 Rust 实现。

默认可以使用 Rust HTTP 实现 Windows、macOS 和移动端前台请求；Android Cronet 与 iOS 后台 URLSession 通过适配层接入。统一核心不能以丢失平台必要能力为代价。

当前目录模块以原生 async Future 定义 `CatalogTransport`，统一提供搜索与详情章节查询，Tauri command 直接等待异步请求，不阻塞 IPC 线程。默认 `JmCatalogTransport` 使用真实 JM `/search/` 与 `/album/` 协议，复用 `upstream` 签名和解密，动态只读 `SecureStore` 并仅向绑定域名注入 Cookie；`JMCOMIC_CATALOG_BASE_URL` 保留原有 `HttpCatalogTransport` fixture，`JMCOMIC_CATALOG_MODE=mock` 显式选择内存 mock。真实空白查询不访问上游，分页使用 `page` 和 `CatalogSort`，第一页省略 `page`，React 以“关键词 + 页码 + 排序”隔离查询缓存；真实章节保留源顺序并支持单话回退，真实封面使用 `jm-cover-<漫画 ID>`、404 回退和 `load_catalog_cover` 异步缓存加载。权威契约见[目录搜索与详情协议](catalog-protocol.md)。应用不会启动或依赖独立 loopback 业务服务。

当前会话模块以原生 async Future 定义 `SessionTransport`，`HttpSessionTransport` 实现真实 JM 登录、token/tokenparam 签名和 AES-256-ECB 响应解密。成功登录把版本化 Cookie、用户信息和绑定域名载荷写入 `SecureStore`，密码和秘密不返回 React；恢复只读取本地载荷，不额外访问上游，退出只删除本地秘密。应用默认使用真实 HTTP，`JMCOMIC_SESSION_MODE=mock` 显式选择内存 mock，`JMCOMIC_SESSION_BASE_URL` 可注入本地 HTTP fixture。真实目录以只读方式共享会话 Cookie，阅读和下载尚未共享；多域轮换、业务 401 全局失效处理和远程配置仍待实现。权威契约见[登录与会话协议](auth-protocol.md)。

### 2.5 无独立后端服务

应用不启动独立业务服务，不分配本地业务端口，不依赖 CORS/WebSocket，也不需要后端 watchdog 和进程树清理。React 与 Rust 之间只通过类型化 Tauri command/event 和受控资源协议通信。

## 3. 分层结构

```text
React + TypeScript
├── app / routes
├── features：登录、搜索、详情、阅读器、下载、历史、收藏、设置
├── platform：唯一 Tauri API 入口
└── shared：类型、UI 基础组件、工具
          │ typed commands / typed events
          ▼
src-tauri
├── command / event 适配
├── 窗口、托盘、导航与生命周期
├── capabilities / permissions / CSP
├── Windows / macOS / Android / iOS 平台适配
└── Transport / BackgroundTransport / SecureStore / FileStore 端口实现
          │ Rust 函数调用与平台 port 注入
          ▼
crates/jmcomic-core（Rust library）
├── upstream：JM 协议、登录、cookie、重试、上游路由
├── catalog：搜索、详情、章节
├── reader：阅读数据、跨章衔接、预取策略
├── download：队列、并发、取消、恢复、状态机
├── image：缓存、解码协作、反分割、完整性校验
├── storage：SQLite、配置、历史、收藏、schema 升级
└── events：类型化领域事件与进度
```

依赖方向必须单向：

```text
React → src-tauri → jmcomic-core
                      ↓
              抽象 platform ports
                      ↓
       Windows / macOS / Android / iOS 平台实现
```

`jmcomic-core` 不得反向依赖 React 或具体 Tauri API。平台特殊能力通过 trait/port 注入，避免在业务模块散布条件编译。核心可以定义 port 并由 `src-tauri` 组装实现，但不得依赖 Android/iOS 具体类型。

## 4. 前端边界

建议源码职责：

- `src/app/`：应用装配、Provider、错误边界和全局生命周期。
- `src/routes/`：桌面与移动端路由及布局。
- `src/features/`：按业务功能组织页面、组件和 hooks。
- `src/platform/`：commands、events、平台能力和类型化绑定。
- `src/shared/`：无业务归属的通用组件和工具。

约束：

- React 组件不得直接散落调用 `invoke()`、`listen()`。
- 所有 IPC 输入输出使用生成或共享的 TypeScript 类型。
- TanStack Query 管理可缓存的领域数据；Zustand 不复制核心数据缓存。
- 阅读器、下载等高吞吐状态使用细粒度订阅，避免整棵应用树随进度事件重渲染。
- 桌面和移动端共享领域 hooks 与基础组件，不强行共享所有页面。

当前 `AppLayout` 根据 Rust `RuntimeInfo.desktop` 选择平台布局，不读取 User-Agent。`DesktopLayout` 提供侧边栏，`MobileLayout` 提供顶部栏与六项底部导航；共享导航配置、`AppOutlet` 和退出逻辑。移动在线/离线阅读路由隐藏导航并启用沉浸布局，`viewport-fit=cover` 与 `env(safe-area-inset-*)` 处理系统区域。组件测试不等同于真实 Android/iOS 验收。

## 5. IPC 与错误契约

- Rust serde 类型是 IPC 契约的单一事实源，构建期生成或校验 TypeScript 绑定。
- 上游漫画、章节、图片等 ID 一律使用字符串，禁止在前后端边界转换为整数。
- command 用于请求/响应和显式操作；event 用于下载进度、状态变化和生命周期通知。
- 事件必须带类型、实体 ID、序号或时间戳，允许前端识别乱序和过期事件。
- 错误使用稳定的结构化代码，区分未登录、参数错误、上游故障、限流、网络、存储、取消和内部错误。
- 不向 React 暴露 Rust panic、内部路径、cookie 或敏感响应体。
- 下载取消、暂停等操作以下载任务 ID 为句柄，不依赖页面局部状态。
- 大图片和文件内容不得通过 JSON IPC 整体传输。

当前使用稳定版 ts-rs 在 `cargo test --workspace` 时生成 TypeScript 类型到 `src/platform/generated/`，生成文件不手动编辑。commands/events 的 `invoke`/`listen` 封装仍由 `src/platform` 维护，不引入 RC 版契约框架；本地质量门禁必须验证 Rust 类型导出和前端类型检查。

## 6. 图片与阅读器

- React 不直接访问 JM 站点；上游请求由 Rust 核心统一构造和决策，经 `Transport` 执行。
- 图片首选应用自定义协议流式返回，例如 `jmimg` scheme；协议实现可调用 Rust core 和平台 Transport。
- 自定义协议适配负责请求头、反分割、缓存和错误响应。
- 不在 IPC 中对完整图片做 base64 编码。
- 预取和缓存必须有容量上限、并发上限和取消机制。
- 移动阅读器以前向 8 页、后向 2 页、最多 2 个预取请求作为初始参数，最终由测试校准。
- 阅读器性能依赖虚拟化、预取、避免重复解码和布局稳定，不依赖前端框架差异。
- 反分割使用当前仓库维护的黄金样本、随机属性测试和真实图片方向回归。
- 分割公式、条带布局、动图检测和缓存键进入 Rust core；位图降采样/OOM 策略通过 `ImageDecoder` 或经过验证的 Rust 实现提供。
- 缓存键必须包含 scramble ID 和解码宽度档位；缓存可重建，不能与下载正式产物混用。

当前 `ReaderService` 通过独立 `ReaderTransport` 返回有序 `ReaderPage` 和前后章摘要，默认 `JmReaderTransport` 接入真实 `/album/`、`/chapter/` 和 `chapter_view_template`，详情、历史与前后章使用独立 `catalogId` 查询参数传递漫画上下文。真实图片 ID 包含章节、scramble_id 和页文件名，经 CDN 读取后在 Rust core 反分割；`JMCOMIC_READER_BASE_URL` 保留 `HttpReaderTransport` fixture，`JMCOMIC_READER_MODE=mock` 显式选择内存 mock。权威真实契约见[真实 JM 阅读与图片协议](jm-reader-protocol.md)，本地 fixture 见[阅读 HTTP 契约](reader-protocol.md)。`reader_prefetch_plan` 按当前页、前向 8 页、后向 2 页生成有序计划；React 使用章节代次忽略过期计划，Tauri 校验计划内图片、对同一图片在途去重，并以全局两个许可限制实际 Transport 并发，跨代次也不会突破上限。

当前 `ReaderImageCache` 默认最多保存 32 张且总字节不超过 32 MiB，按 LRU 淘汰，单张超限不缓存。`ReaderDiskCache` 使用应用缓存目录中的独立 `reader-images` 和 schema v9 的 `reader_image_cache` 索引，默认上限 256 MiB，记录字节数、校验值、访问顺序和真实 `content_type`；旧 SVG 默认 MIME 不变，真实格式使用受控 `.img` 文件。文件经唯一 `.part` 写入和原子重命名提交，重启后按 LRU 复用。读取校验 canonicalize 根目录、文件大小和校验值，损坏、缺文件或路径逃逸会使对应缓存失效并回源。磁盘格式接受非空 mock SVG、JPEG、PNG、WebP 和 GIF。

在线 `reader-*` 与真实 `jm-*` 按“内存 → 磁盘 → Transport”读取，预取的磁盘操作进入阻塞任务池，直接 `jmimg` 读取与预取共享缓存；`offline-*` 仍只读取受控下载文件。设置页通过 `reader_cache_usage` 和 `clear_reader_cache` 展示并清理缓存。清理使用缓存代次和磁盘操作锁，旧 Transport 结束后不能重新写入；只删除阅读缓存，不影响下载、离线、收藏或进度。页面保留原生懒加载和稳定宽高，恢复进度目标页临时提升为 eager。在线与离线阅读共用 Zustand persist 保存的缩放偏好：适应宽度或基于当前 720px mock 页宽的 50%–200% 页面宽度，支持 25% 步进、100% 重置、横向滚动及 `+`、`-`、`0` 快捷键；缩放不改变 Rust 缓存键、下载文件或页码进度。双指手势、自动滚动和桌面四种阅读模式尚未接入。HTTP/JM 模式下 `jmimg` 缓存未命中不会回退 mock 或阻塞协议线程，`ReaderImage` 调用 `load_reader_image` 填充缓存后以本地 `retry` URL 重试，离线图片不调用在线加载。真实封面已接入并复用阅读缓存。

当前 `ReadingService` 按章节幂等保存页码、漫画元数据和 Unix 毫秒时间戳，在线与离线共用进度。React 使用 IntersectionObserver 选择最前可见页，250ms 防抖写入，恢复时只定位一次并等待目标图片 load，定位前暂停覆盖旧进度，离开章节时补写；保存失败不打断阅读。最近阅读最多返回 20 条，并重新校验离线文件完整性决定续读路由。

当前 `FavoriteService` 以漫画 ID 幂等收藏，重复收藏只更新元数据并保留创建时间。收藏搜索与取消只操作本地表，读取时通过 `OfflineService` 查找第一个完整下载章节，文件失效则不提供离线入口。分组、云同步和真实 JM 收藏不属于当前实现。

Android/iOS 的自定义协议、缓存和流式响应能力必须先做真实 WebView PoC；若某平台存在限制，应在图像传输适配层解决，不能放开为 React 直连上游。

## 7. 下载与任务生命周期

下载任务使用持久化状态机：

```text
queued → running → completed
   │        ├→ paused
   │        ├→ failed → queued（显式重试）
   │        └→ cancelled
   └────────→ cancelled
```

要求：

- 队列、章节和单页进度可持久化，应用重启后能对账和恢复。
- 临时文件与完成文件分离，完成后原子重命名。
- 页面退出不能隐式取消下载；任务归属 Rust 核心。
- 暂停、取消、重试和删除必须幂等。
- 网络错误、上游错误和用户取消不得混为同一状态。
- 进度事件只负责通知，持久化状态才是恢复依据。

当前正式下载以独立 `catalogId` 和章节 ID 创建任务，schema v9 持久化队列顺序、章节、页面状态与真实 `content_type`。多个章节按 `queue_order` 排队，新任务、显式重试和暂停恢复进入队尾；Tauri 保持唯一调度 worker 和一个活动章节任务，页内串行，当前任务完成、暂停、取消或失败后自动取下一个 queued 任务，格式确定的完整页为断点单位。真实 `.<扩展名>.part` 在暂停或取消时保留，最终文件通过原子重命名提交并记录 MIME。排队任务可直接暂停或取消，运行任务通过独立暂停/取消标记在页面操作边界停止，paused 不会被 worker 选取。启动时保留 queued 并自动恢复调度，paused 保持暂停，仅将中断的 running 记录标记为 failed 以便显式重试；恢复与重试会对账完成文件、缺失文件和重命名后未提交数据库的页面。真实 PNG、JPEG、WebP、GIF 和离线 MIME 已接入，页内并发和多域重试尚未接入，PoC 下载继续独立保留。

非活动任务（completed/failed/cancelled/paused）可通过 `delete_chapter_download` 幂等删除；重复删除不报错，queued/running 必须先取消。Tauri 将删除与提交、重试及 worker 活动任务检查互斥，core 校验漫画、章节 ID 和 canonicalize 下载根目录后删除章节目录、残留 `.part` 和数据库记录，缺文件不阻止索引清理。删除不修改收藏或阅读进度，本地图库、收藏离线入口和最近阅读离线可用性随任务与文件消失而动态失效。

当前 `OfflineService` 不接收 Transport，离线能力只读取 SQLite 与应用下载目录。只有任务、全部页面记录和文件均完整的章节才进入本地图库；图片协议以 `offline-*` ID 查询清单并 canonicalize 根目录与文件，拒绝路径逃逸和目录外链接。旧任务缺少漫画元数据时使用漫画 ID 和未知作者回退，新建或再次提交下载时写入完整元数据。

下载队列、清单、恢复和取消决策归属 Rust core；具体网络传输和后台保活通过平台端口完成：

- 默认断点单位是完整页，不承诺 HTTP Range 字节续传。
- 章任务串行、章内最多 4 页并发，参数由核心状态机决定。
- Android 通过 `DownloadKeepAlive` 接入 `dataSync` 前台服务、通知和 Android 15+ 超时处理。
- iOS 通过 `BackgroundTransport` 接入后台 URLSession；后台系统任务以单页传输为边界，章节调度和文件提交不能假设始终存活。
- iOS 不承诺进程被杀后的无限后台运行，系统唤醒后必须重新与持久化队列对账。

移动端首版以前台任务为可靠基线，同时保留 Android 前台服务和 iOS 后台单页传输能力。后台限制必须明确提示用户。

## 8. 数据与安全存储

- SQLite schema 使用显式版本和向前迁移，迁移过程可回滚或有备份；连接设置 5 秒 `busy_timeout`，协调预取、下载和用户数据写入。
- 数据库写入和下载对账使用事务，避免文件与数据库状态不一致。
- 配置、数据库、图片缓存和下载文件分目录管理。
- 缓存可安全清理；下载和用户数据不能因缓存清理被删除。
- cookie/session 等秘密使用 Windows DPAPI、macOS Keychain、Android Keystore、iOS Keychain 或等价安全存储。
- 日志默认不记录 cookie、完整登录响应和敏感 URL 参数。

应用内数据升级要求：

1. 升级前校验 schema 版本、可用空间和数据完整性。
2. 使用事务、备份和升级标记，重复执行不会产生重复数据。
3. 下载文件复用前验证清单、页序和完整性；缓存允许重建，用户数据不得丢失。
4. 数据库损坏、空间不足、权限不足和中途中断必须有恢复路径。
5. 应用身份、签名和系统备份规则属于数据安全边界，首个公开版本前必须确定。

## 9. 安全基线

- 默认最小 capabilities/permissions，按窗口、平台和功能授权。
- 不向 React 暴露任意 shell 执行、任意文件读写或通用进程 spawn。
- 所有 command 在 Rust 边界校验参数、枚举、长度和路径 scope。
- 生产 CSP 明确限制 script、connect、img、style 和 IPC 来源。
- 外部导航默认拒绝，外部链接仅允许明确的 `https`/`http` 白名单策略。
- 打开本地路径前做 canonicalize 和目录归属校验，防止符号链接逃逸。
- 上游输入、下载文件名和归档路径均视为不可信数据。
- 不使用通配 CORS 或开放 loopback 控制接口来替代权限设计。
- 发布构建关闭不需要的调试能力，秘密不得进入仓库或构建日志。
- Android 显式配置 backup/data extraction 规则；macOS/iOS 会话秘密进入 Keychain，不使用明文 UserDefaults。
- 注册、登录和 Web 内容必须遵循统一代理与网络安全策略，不能存在未接线的旁路。

## 10. 平台约束

### Windows

- 渲染运行时为 WebView2，安装器默认选择 NSIS，并明确 WebView2 安装策略。
- 提供单实例、托盘、关闭行为、窗口状态和自定义标题栏等桌面能力。
- 阅读器、下载和数据升级是首个完整垂直切片。
- 安装包必须实际安装后测试，不能只检查构建目录。

### macOS

- 渲染运行时为 WKWebView，验证自定义协议、图片缓存、IPC 和 WebView 行为。
- 处理单实例、托盘、窗口状态、自定义标题栏，以及关闭窗口与退出应用的 macOS 生命周期差异。
- 秘密存入 Keychain，文件访问遵循应用目录、用户授权和分发沙箱策略。
- 发布 `.app` 和 `.dmg`，明确 Apple Silicon/Intel 支持范围，并完成 Developer ID 签名与公证。
- 实际安装签名、公证后的产物并完成核心冒烟，不能只验证开发目录中的可执行文件。

### Android

- 使用 Android System WebView，验证不同系统版本的兼容性。
- 处理 safe area、返回键、键盘、触摸、手势和应用切换生命周期。
- 文件访问遵循应用沙箱、共享存储和用户授权约束。
- 通过 `DownloadKeepAlive` 提供前台服务和下载通知，处理 Android 15+ `dataSync` 超时及后台启动限制。
- DoH、SOCKS5、CDN 优选和 Cronet 是平台增强能力；保留或降级必须显式记录。
- Rust 核心不得假设桌面路径、进程模型或无限后台运行。

### iOS

- 使用 WKWebView，验证自定义协议、图片缓存和 IPC 行为。
- 处理 safe area、键盘、触摸、手势和 scene 生命周期。
- 秘密存入 Keychain，文件遵循应用沙箱和 Files 集成规则。
- 通过 `BackgroundTransport` 提供后台 URLSession 单页传输；章节调度和提交不得假设系统始终保活。
- 真机签名、TestFlight 和设备行为是发布验收的一部分。

## 11. 性能与可观测性

- 记录启动耗时、核心初始化耗时、首图耗时、下载吞吐、内存和缓存命中率。
- Rust 使用结构化日志，React 仅记录可操作的错误上下文。
- 下载和图片请求必须有超时、重试上限和取消传播。
- 大列表必须虚拟化，图片预取必须可限制。
- 性能优化以测量为依据，不预设 Rust 或 React 会自动解决网络和布局瓶颈。

## 12. 待 PoC 验证

以下均为规划假设，完成验证前不得写成已支持能力：

- 默认 Rust `Transport` 对 JM 上游的兼容性，以及 Android Cronet/DoH 等增强能力的接入方式。
- 四端自定义图片协议和流式缓存。
- Rust 图片实现与 Android BitmapFactory、iOS ImageIO/CoreGraphics 在大图、动图、降采样和 OOM 下的行为差异。
- Android/iOS 生命周期下任务取消、恢复和事件重连。
- Android 前台服务与 iOS 后台 URLSession 通过平台端口接入后的真实行为。
- 四端 SQLite、安全存储和文件权限适配。
- 所需 Tauri 插件的 Windows/macOS/Android/iOS 支持矩阵。
- iOS 真机签名、TestFlight 与平台原生测试链。
