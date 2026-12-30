# 真实下载与离线阅读

## 1. 范围

本文是真实章节下载、下载清单和离线图片读取的权威契约。章节与图片网络协议见[真实 JM 阅读与图片协议](jm-reader-protocol.md)，本文只描述下载上下文、文件格式、持久化和离线边界。

默认真实 `JmReaderTransport` 已贯穿详情、在线阅读、章节下载和离线阅读；真实封面尚未接入，真实下载与图片人眼验收尚未执行。内存 mock 与自定义 HTTP fixture 继续用于离线开发和自动化测试。

## 2. 下载上下文

真实多章节作品不能只凭章节 ID 还原漫画元数据。详情提交、失败重试和暂停恢复必须同时传递独立字符串参数：

```text
download_chapter { chapterId, catalogId }
resume_chapter_download { chapterId, catalogId }
```

`DownloadService::create_or_retry_with_catalog` 调用 `ReaderTransport::chapter_with_catalog`，使用与在线阅读相同的 `/album/`、`/chapter/` 和 `chapter_view_template` 数据。原有 `create_or_retry` 保留给 mock 和 fixture，真实模式缺少 `catalogId` 时返回明确输入错误。

下载任务、页面和阅读进度继续使用字符串 ID，漫画 ID 不拼入上游章节 ID。清单中的图片 ID 保留章节、scramble_id 和真实页文件名，源数据变化时必须通过既有清单一致性校验。

## 3. 真实文件与 schema v9

共享 SQLite schema v9 为 `chapter_download_page` 增加 `content_type`。旧下载页默认 `image/svg+xml`，既有 mock 文件和离线记录保持兼容；新页面在下载前尚未确定格式，图片成功返回后写入规范化 MIME 和真实扩展名：

| Content-Type | 文件后缀 |
| --- | --- |
| `image/svg+xml` | `.svg` |
| `image/png` | `.png` |
| `image/jpeg` / `image/jpg` | `.jpg` |
| `image/webp` | `.webp` |
| `image/gif` | `.gif` |

静态反分割结果通常为 PNG，GIF/APNG/动画 WebP 保持原始格式。`image/jpg` 统一归一为 `image/jpeg`，Content-Type 参数不得进入清单或文件名。

每页先写 `.<扩展名>.part`，暂停或取消时保留，完成后原子重命名为正式文件。只有格式已确定且对应文件存在的页面才能作为完整页断点复用；格式缺失或文件不匹配时重新下载。页面完成后同时保存真实 MIME 和完成状态，数据库提交失败不能伪装成可离线阅读的章节。

下载仍保持持久化 FIFO、单活动章节、页内串行、暂停恢复、取消、失败重试、删除和文件/数据库对账。页内并发和多域重试尚未接入。

## 4. 离线读取

`OfflineService` 只读取应用管理的下载目录和 schema v9 清单。每页必须同时满足：

- 任务状态为 completed，页状态为 completed。
- 页序连续且与任务总页数一致。
- 清单具有受支持的 `content_type`。
- 对应扩展名文件存在，canonicalize 后仍位于应用下载根目录。
- 路径不是逃逸文件或符号链接。

满足条件时，`offline-*` 图片返回文件原始字节和清单中的真实 MIME；不再固定返回 `image/svg+xml`。缺文件、格式不支持、路径逃逸或任务不再完整都会使对应离线入口动态失效，收藏和阅读进度本身保留。

离线阅读不调用在线 Transport，不读取在线阅读缓存目录。清理在线缓存不会删除正式下载、清单、收藏或进度；删除下载任务和文件则同步使离线入口失效。

## 5. 自动化验收

core 全链路测试使用真实形式的章节、图片 ID 和合成 PNG 载荷，覆盖：

```text
catalogId + chapterId
→ 创建真实下载任务
→ 图片 MIME 写入 schema v9
→ .png.part 原子提交
→ 离线完整性校验
→ 离线图片字节与 image/png 返回
```

既有 mock 测试继续覆盖队列、暂停恢复、取消、重试、删除、旧 `.svg.part`、schema v1/v2/v5/v6/v7/v8 升级和路径安全。真实图片、真实下载和离线图片人眼验收留待后续执行，自动化测试不访问真实 JM。
