# 登录与会话协议

## 1. 范围

本文是当前真实 JM 登录 Transport 的权威契约。实现位于 `crates/jmcomic-core/src/upstream.rs` 和 `crates/jmcomic-core/src/session/http.rs`，Tauri 只负责选择 Transport、调用 core 和提供系统安全存储。

当前真实 JM 已接入登录、版本化会话保存、本地恢复、退出、目录搜索和漫画详情；真实目录 Transport 以只读方式共享会话 Cookie。在线阅读、章节下载和离线阅读已接入真实章节与图片，真实封面尚未接入；多域轮换、业务请求 401 全局失效处理和远程配置属于后续工作。真实 JM 登录及 macOS 会话、真实目录搜索人工验收已通过，漫画详情、真实下载与图片人眼验收尚未执行；自动化契约测试仍使用 loopback fixture，不依赖真实账号。

## 2. 登录请求

默认 API 基础地址为 `https://www.cdnhjk.net`。单次登录请求为：

```text
POST <API 基础地址>/login
Content-Type: application/x-www-form-urlencoded
user-agent: Android WebView 兼容 UA
tokenparam: <秒级时间戳>,2.1.2
token: <签名>

username=<表单编码用户名>&password=<表单编码密码>
```

协议常量：

```text
APP_SECRET = 185Hcomic3PAPP7R
APP_VERSION = 2.1.2
timestamp = 本次请求发出时的 Unix 秒级时间戳
tokenparam = timestamp + "," + APP_VERSION
token = lowercase_hex(md5(utf8(timestamp + APP_SECRET)))
```

时间戳只生成一次，请求签名和响应解密必须使用同一个值。客户端禁止自动跟随重定向，避免凭据或 Cookie 被转发到未授权地址。请求超时为 10 秒，响应体上限为 1 MiB。

## 3. 响应解密

HTTP 200 的外层 JSON 包含整数 `code` 和 Base64 字符串 `data`：

```json
{
  "code": 200,
  "data": "<Base64 AES 密文>"
}
```

解密流程：

```text
key_hex = lowercase_hex(md5(utf8(timestamp + APP_SECRET)))
aes_key = utf8(key_hex)
plaintext = AES-256-ECB-PKCS7-decrypt(base64_decode(data), aes_key)
user = json_parse(plaintext)
```

`aes_key` 是 32 个十六进制字符的 UTF-8 字节，不是 MD5 的原始 16 字节摘要。解密后的 `uid` 在信任边界统一转换成字符串，`username` 必须为非空字符串。

`fixtures/session/login-response.json` 是合成用户 `12345 / fixture-user` 的固定密文，对应请求时间戳 `1700566805`，不包含真实账号、Cookie 或上游内容。`upstream.rs` 另有独立 AES 黄金向量，防止加解密实现相互自证。

## 4. Cookie 与安全存储

登录响应必须包含 `AVS` `Set-Cookie`。客户端提取每个 Cookie 的首个键值对，丢弃 `Path`、`HttpOnly` 等属性，再按响应顺序组成 Cookie header；至少缺少 `AVS`、Cookie 格式非法或用户数据不完整都视为无效响应，不能写入会话。

安全存储中的字符串是版本化 JSON，结构为：

```json
{
  "version": 1,
  "domain": "https://www.cdnhjk.net",
  "cookie": "AVS=<会话秘密>; route=<可选路由 Cookie>",
  "user": {
    "id": "12345",
    "username": "fixture-user"
  }
}
```

实际秘密只进入平台 `SecureStore`：macOS 使用 Keychain，Windows 的安全存储仍需真实平台验收，移动端适配尚未完成。秘密不写 SQLite、不返回 React、不进入日志；`AuthenticatedSession` 的 Debug 输出必须脱敏。密码从不持久化。

恢复会话只解析并校验本地载荷的版本、绑定域名、Cookie 和用户字段，不向上游额外发送请求。损坏、版本不支持或跨域载荷按失效会话清理；安全存储自身错误和网络错误不能被当作匿名状态。退出登录只删除本地秘密，不调用上游登出接口。

## 5. 错误语义

- HTTP 401、业务码 400/401：`InvalidCredentials`，UI 显示用户名或密码错误。
- 其他 HTTP 非 200 或业务码：`Transport`，不覆盖已有会话。
- 超时、DNS、连接和 TLS 错误：`Transport`。
- 外层 JSON、Base64、AES padding、解密后 JSON 或用户字段无效：`InvalidData`。
- 本地恢复遇到损坏、版本不支持或绑定域名不匹配：`Unauthorized`，删除该秘密。
- 登录只有完整成功后才调用 `SecureStore.save`；失败响应不能覆盖已有有效会话。

## 6. 装配与离线测试

应用默认使用真实 JM HTTP Transport。显式启用内存 mock：

```bash
JMCOMIC_SESSION_MODE=mock pnpm tauri dev
```

mock 账号为 `demo / correct-password`。注入本地 HTTP fixture 地址：

```bash
JMCOMIC_SESSION_BASE_URL=http://127.0.0.1:18080/api pnpm tauri dev
```

也可显式设置 `JMCOMIC_SESSION_MODE=http`。`mock` 模式不能同时配置 `JMCOMIC_SESSION_BASE_URL`。应用本身不会启动 fixture server；Rust 测试在测试进程内使用一次性 `127.0.0.1` loopback server，覆盖签名、表单编码、解密、字符串 ID、Cookie、恢复隔离、错误、超时和响应上限，默认不访问真实 JM。
