# 真实 JM 阅读与图片协议

## 1. 范围

本文是真实 JM 在线章节、图片和反分割的权威契约。实现位于 `crates/jmcomic-core/src/reader/jm.rs` 与 `crates/jmcomic-core/src/reader/deslice.rs`，签名和 AES 解密复用[登录与会话协议](auth-protocol.md)中的 `upstream` 模块，目录元数据复用[目录搜索与详情协议](catalog-protocol.md)。

默认 `JmReaderTransport` 已接入真实章节、图片 CDN、反分割、缓存、在线阅读和正式章节下载；真实下载与图片人眼 review 尚未执行。真实封面已接入并复用阅读缓存。下载清单与离线格式见[真实下载与离线阅读](download-offline.md)。

## 2. 漫画上下文与章节元数据

多章节作品的章节 ID 不能唯一推导漫画 ID。进入阅读器时，详情、历史和前后章导航必须同时传递独立的字符串参数：

```text
/reader/<章节 ID>?catalogId=<漫画 ID>
```

`catalogId` 不拼入上游章节 ID。React 查询键、Tauri command 和预取计划都携带这一上下文；mock 与自定义 HTTP fixture 可省略。真实 Transport 缺少 `catalogId` 时返回明确输入错误，不猜测或伪造元数据。

阅读章节先请求：

```text
GET <API 基础地址>/album/?comicName=&id=<漫画 ID>
```

从返回的 `CatalogDetail` 取得漫画标题、作者、源顺序章节和前后章。目标章节不在详情中时返回 `UnknownResource`。

## 3. 章节页与 scramble_id

章节页请求：

```text
GET <API 基础地址>/chapter/?comicName=&skip=&id=<字符串章节 ID>
```

解密后读取 `images` 文件名数组。文件名只能是安全的单段名称，不得包含斜杠、反斜杠、控制字符或 `.`/`..`。按文件名中首个连续数字段转成页码并稳定排序，没有数字的文件名不进入页列表，空页列表属于合法状态。

反分割参数请求：

```text
GET <API 基础地址>/chapter_view_template/?id=<章节 ID>&mode=vertical&page=0&app_img_shunt=NaN
```

该响应是 HTML 文本，不是加密 JSON。从 `var scramble_id = <数字>` 提取参数，缺失或无效时按协议使用 `220980` 兜底。API 超时为 10 秒，章节和模板响应上限均为 1 MiB。

内部图片 ID 使用：

```text
jm-<章节 ID>-<scramble_id>-<真实文件名>
```

这是应用内部字符串 ID，不是上游伪 ID。它同时作为缓存键，保证不同章节、分割参数和页文件不会混用缓存。

## 4. 图片 CDN 与内容校验

默认图片基础地址为 `https://cdn-msp.jmapiproxy1.cc`，请求路径为：

```text
GET <图片基础地址>/media/photos/<章节 ID>/<真实文件名>
```

图片请求使用 Android WebView UA 和受限 `Accept`，不自动跟随重定向，超时为 30 秒，网络响应上限为 20 MiB。API 请求按会话域只读注入 Cookie；图片 CDN 不转发会话 Cookie。

仅接受 JPEG、PNG、WebP、GIF，响应 Content-Type 必须与检测到的实际格式匹配。HTTP 404 映射为资源不存在，其他非 200、超时和连接错误映射为 Transport 错误。无效图片 ID 在发起请求前拒绝。

解码限制：

- 最大宽度 12,000 像素、最大高度 50,000 像素。
- 解码器最大分配 256 MiB。
- 反分割在 `spawn_blocking` 中运行，不阻塞异步 IPC/runtime。
- 静态反分割结果统一编码为 PNG；超限、解码或边界错误返回 `InvalidData`。

## 5. 反分割算法

`picture_name` 是不含扩展名的真实页文件名，MD5 输入为 `utf8(chapter_id + picture_name)`。切片数为：

| 条件 | 切片数 |
| --- | --- |
| `chapter_id < scramble_id` | 0，原图返回 |
| `scramble_id ≤ chapter_id < 268850` | 10 |
| `268850 ≤ chapter_id ≤ 421926` | `(md5 末位字符码 % 10) * 2 + 2` |
| `chapter_id > 421926` | `(md5 末位字符码 % 8) * 2 + 2` |

源图按高度等分为 `num` 条，余数归最后一条，再按源块逆序粘贴。实现使用独立 MD5 黄金向量和逐行像素样本验证 `% 10` / `% 8` 区间及余数边界，不能用简单往返测试替代参考输出。

GIF、APNG 和动画 WebP 原样返回，不经过静态反分割或重编码，以保留动画、调色板和原始字节。普通未分割图片同样保持原始格式和字节。

## 6. 缓存与图片协议

真实 `jm-*` 图片经 `ReaderManager` 的“内存 → 磁盘 → Transport”链路读取，绝不进入旧 PoC mock 图片分支。可见图片首次协议未命中后调用 `load_reader_image`，成功再以本地 `retry` URL 重读缓存；预取仍最多两个 Transport 请求。

共享 SQLite schema v9 的 `reader_image_cache` 持久化真实 `content_type`（该字段自 v8 引入）。旧记录默认 `image/svg+xml`，真实图片重启后恢复实际 MIME。旧 SVG 缓存文件保持 `.svg` 后缀，新格式使用受控 `.img` 文件；大小、校验值、canonicalize、符号链接防护、唯一 `.part` 和原子替换规则不变。

清理阅读缓存仍只清理内存、缓存索引和专用目录，不影响下载、收藏和阅读进度。

## 7. 装配与脱敏测试

应用默认使用真实 JM 阅读。完整离线 mock 需要同时设置：

```bash
JMCOMIC_SESSION_MODE=mock JMCOMIC_CATALOG_MODE=mock JMCOMIC_READER_MODE=mock pnpm tauri dev
```

原有自定义 HTTP fixture 保持不变：

```bash
JMCOMIC_READER_BASE_URL=http://127.0.0.1:18080/api pnpm tauri dev
```

也可显式设置 `JMCOMIC_READER_MODE=http`，此时必须配置该地址。`mock` 和 `jm` 模式不能与 fixture 地址组合。应用不会启动 fixture server。

`fixtures/reader/jm-chapter-response.json` 和目录 fixture 均为合成数据及固定时间戳生成的 AES 密文。Rust loopback 测试覆盖真实章节元数据、Cookie、签名、页排序、scramble_id、CDN 路径、静态反分割、GIF 原样返回、非法 ID、Content-Type、超时和基础地址校验，默认不访问真实 JM。真实图片人眼 review 留待后续执行。
