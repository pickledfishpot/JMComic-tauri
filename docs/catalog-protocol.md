# 目录搜索与详情协议

## 1. 范围

本文是真实 JM 目录搜索与漫画详情的权威契约。实现位于 `crates/jmcomic-core/src/catalog/jm.rs`，请求签名、时间戳和 AES 解密规则统一复用[登录与会话协议](auth-protocol.md)中的 `upstream` 模块。

当前默认使用真实 `JmCatalogTransport`，支持关键词搜索、分页、排序、漫画详情、真实章节 ID、真实封面和单话回退。真实目录搜索的 macOS 人工验收已通过，漫画详情与真实封面人眼验收尚未执行。多域轮换和业务 401 全局失效处理仍属于后续工作；在线阅读与正式下载已通过独立 `catalogId` 上下文接入。

## 2. 搜索

请求：

```text
GET <API 基础地址>/search/?search_query=<URL 编码关键词>&o=mr
```

第一页省略 `page`，第二页起传递十进制页码，例如：

```text
GET <API 基础地址>/search/?search_query=<关键词>&page=2&o=mv
```

排序参数 `o` 支持 `mr`（最新）、`mv`（最多观看）、`mp`（最多图片）、`tf`（最多爱心），Rust 使用共享 `CatalogSort` 类型并通过 ts-rs 导出给 React。`page=0` 在 core 直接拒绝，关键词或排序变化时 React 回到第一页，每个“关键词 + 页码 + 排序”使用独立 TanStack Query 缓存键，翻页期间禁用控件并保留上一页内容。

`total` 是符合查询条件的总结果数，React 使用第一页实际条数估算总页数；首页为空时不显示分页，后续页为空时禁止继续下一页。空白关键词不访问上游，也不读取安全存储，直接返回：

```json
{
  "items": [],
  "total": 0,
  "query": ""
}
```

React 据此展示“输入关键词开始搜索”，而不是误报“没有匹配结果”。非空关键词的正常空结果仍显示搜索空态。

解密后的上游结构为：

```json
{
  "total": 1,
  "content": [
    {
      "id": 100002,
      "name": "Tauri Field Guide",
      "author": ["WebView Team", "Rust Team"],
      "tags": ["tauri", "desktop"]
    }
  ]
}
```

`total` 兼容非负整数和十进制字符串；`content` 缺省或为 `null` 时按空列表处理。`id` 数字或字符串统一转为非空字符串，`name` 映射为 `title`，作者兼容单字符串或字符串数组并使用 `", "` 连接。缺少条目 ID 或标题会使响应失败，不生成 `"None"` 等伪 ID。

## 3. 漫画详情与章节

请求：

```text
GET <API 基础地址>/album/?comicName=&id=<字符串作品 ID>
```

解密后主要字段为 `id`、`name`、`description`、`author`、`tags` 和 `series`。`series` 保留上游数组顺序，不按照 `sort` 字段重新排序；每项 `id` 统一转为字符串，空章节名按源顺序生成“章节 N”。

`series` 为空、缺省或为 `null` 时，按 JM 单话作品规则回退为一个章节：章节 ID 使用作品自身 ID，章节标题使用作品标题。解密后为空对象或缺少作品 ID 时返回 `UnknownResource`，不伪造有效详情。作品标题缺失、章节 ID 为空或其他必要字段不符合契约时返回 `InvalidData`。

本地收藏继续使用独立的 `FavoriteService`，不把上游 `is_favorite` 混入本地收藏状态。

## 4. 会话与安全

每次真实目录请求都动态读取 `SecureStore`，不在 Transport 构造时缓存 Cookie。安全存储中存在会话时，必须重新验证版本、绑定域名、Cookie 和用户字段，只有域名完全匹配才添加：

```text
Cookie: AVS=<会话秘密>; ...
```

匿名搜索和详情请求允许没有 Cookie。损坏或跨域秘密返回 `Unauthorized`，且不发送网络请求；目录 Transport 只读秘密，不调用 `save` 或 `delete`。HTTP/业务 401 映射为 `Unauthorized`，但不能仅凭目录请求擅自删除安全存储。其他非 200、业务错误、超时、解密失败、无效 JSON、超过 1 MiB 的响应分别映射为 `Transport` 或 `InvalidData`。

请求使用独立 reqwest client，禁止自动重定向，URL 不得内嵌用户名或密码。Cookie、完整响应和请求签名不得写入日志或返回 React。

## 5. 封面协议与缓存

真实目录把 `coverId` 映射为 `jm-cover-<漫画 ID>`，搜索、详情和本地收藏共用该字符串。`CatalogTransport::cover` 按顺序请求：

```text
GET <图片基础地址>/media/albums/<漫画 ID>_3x4.jpg
GET <图片基础地址>/media/albums/<漫画 ID>.jpg  # 仅首个请求 404 时回退
```

只有 404 触发第二候选地址，其他非 200 直接返回错误；两个候选均不存在返回 `UnknownResource`。封面 CDN 使用独立 client，不转发会话 Cookie，响应上限为 10 MiB，只接受 JPEG、PNG、WebP、GIF 且 Content-Type 必须与实际格式匹配。

`load_catalog_cover` 通过 `ReaderManager` 复用“内存 → 磁盘 → Transport”缓存和最多两个并发许可，真实 MIME 写入 `reader_image_cache`。React 的 `CatalogCover` 首次 `jmimg` 未命中后调用该 command，成功以本地 `retry` URL 重读缓存，失败显示文字占位和手动重试。内存 mock 仍使用 `jmimg://localhost/mock-cover`；mock/fixture 不支持真实封面时不会回退到真实 CDN。真实封面人眼 review 尚未执行。

## 6. 装配与脱敏 fixture

应用默认使用真实 JM 目录。完整离线 mock 需要同时设置：

```bash
JMCOMIC_SESSION_MODE=mock JMCOMIC_CATALOG_MODE=mock pnpm tauri dev
```

原有自定义 HTTP fixture 契约保持不变：

```bash
JMCOMIC_CATALOG_BASE_URL=http://127.0.0.1:8000/api pnpm tauri dev
```

也可显式设置 `JMCOMIC_CATALOG_MODE=http`，此时必须配置该地址。`mock` 和 `jm` 模式不能与 fixture 地址组合。应用不会启动 fixture server。

`fixtures/catalog/jm-search-response.json`、`jm-detail-response.json` 和 `jm-single-detail-response.json` 均为合成数据及固定时间戳生成的 AES 密文，不包含真实账号、Cookie 或上游内容。Rust loopback 测试覆盖签名、Cookie、URL 编码、字段映射、单话回退、缺失作品、空白查询、域隔离、401、坏密文、超时和响应上限，默认不访问真实 JM。
