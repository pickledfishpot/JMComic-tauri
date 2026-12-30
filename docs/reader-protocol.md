# 阅读 HTTP 契约

## 1. 范围

本文档是当前本地 HTTP 阅读 mock 的权威契约，不是真实 JM 上游协议说明。实现包括 `HttpReaderTransport`、阅读器、图片缓存和 mock 章节下载；真实在线章节、图片和反分割另见[真实 JM 阅读与图片协议](jm-reader-protocol.md)，真实下载与离线格式见[真实下载与离线阅读](download-offline.md)。

所有漫画、章节、页面和图片 ID 都是字符串。应用默认使用内存 `MockReaderTransport`，设置 `JMCOMIC_READER_BASE_URL` 后，阅读与下载统一切换为 `HttpReaderTransport`。应用不会启动独立业务服务，开发 mock server 仅用于人工验收。

## 2. 请求

基础地址必须是有效的 HTTP(S) 地址，不得包含 query 或 fragment。请求超时为 10 秒。

| 操作 | 请求 | 成功响应 |
| --- | --- | --- |
| 章节 | `GET <基础地址>/chapter?id=<字符串章节 ID>` | `ReaderChapter` JSON |
| 图片 | `GET <基础地址>/image?id=<字符串图片 ID>` | 原始 SVG 字节 |

查询参数使用标准 URL 编码。只接受 HTTP 200；其他状态码按上游传输错误处理。

## 3. 章节 JSON

字段使用 camelCase，与 Rust `ReaderChapter` 的 serde/ts-rs 契约一致：

- `id`、`catalogId`、`catalogTitle`、`author`、`title`：字符串。
- `pages`：有序 `ReaderPage` 数组，每项包含字符串 `id` 和 `imageId`。
- `previousChapter`、`nextChapter`：`null` 或包含字符串 `id`、`title` 的章节摘要。
- 页面顺序以数组为准，不使用数字 ID 推断顺序。
- JSON 最大 1 MiB，无效 JSON 和数字 ID 均拒绝。

脱敏示例见 `fixtures/reader/chapter.json`。该文件完全由合成数据组成，不包含真实上游内容、账号、Cookie 或秘密。

## 4. 图片响应

- 当前仅接受 `image/svg+xml`，允许附带 `charset` 等参数。
- 响应体必须为非空原始 SVG 字节，最大 4 MiB。
- 不使用 JSON/base64 包装图片。
- 非图片 Content-Type、空响应、超限和读取错误均拒绝。
- 当前下载器和磁盘缓存也仅接受 mock SVG；JPEG、PNG、WebP、动图和反分割不属于当前契约。

示例文件为 `fixtures/reader/page-001.svg`，开发 server 可将其复用于不同 mock 图片 ID。

## 5. 缓存与可见加载

`reader_prefetch_plan` 和 `prefetch_reader_image` 使用同一 Transport 预取。`jmimg` 协议处理是同步的，HTTP 读取是异步的，因此：

1. `jmimg` 只读取内存或磁盘缓存，不阻塞等待 HTTP。
2. HTTP 未命中时，前端 `ReaderImage` 调用 `load_reader_image` 异步填充缓存。
3. 成功后使用追加 `?retry=<次数>` 的新图片 URL 重试协议。
4. `retry` 只用于 WebView 本地缓存重试，不转发给 HTTP 上游。
5. 最终失败展示页内错误和手动重试；离线 `offline-*` 图片不调用在线加载。

阅读器、预取和正式下载共享 `JMCOMIC_READER_BASE_URL` 选择结果，但各自创建 Transport 实例，不共享可变请求状态。

## 6. 本地验收

启动开发 fixture server：

```bash
node scripts/mock-reader-server.mjs
```

默认地址为 `http://127.0.0.1:18080/api`，可用 `PORT` 修改端口。它只监听 loopback，支持本文档的 chapter 和三个图片 ID。

启动应用：

```bash
JMCOMIC_READER_BASE_URL=http://127.0.0.1:18080/api pnpm tauri dev
```

也可直接打开 `#/reader/100002-chapter-001` 验证阅读。目录仍使用独立目录 fixture；从漫画详情创建该章节下载时，下载服务同样读取此 HTTP mock。

自动化测试不依赖此长期运行的 server，而是在测试进程中启动一次性 loopback server。任何默认质量检查都不得访问真实 JM。
