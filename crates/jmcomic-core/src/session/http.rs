use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::{
    Client, StatusCode, Url,
    header::{HeaderMap, SET_COOKIE, USER_AGENT},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};

use crate::{
    CoreError,
    upstream::{self, USER_AGENT as JM_USER_AGENT},
};

use super::{AuthenticatedSession, LoginInput, SessionTransport, UserProfile};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const STORED_SESSION_VERSION: u32 = 1;

#[derive(Deserialize)]
struct ApiEnvelope {
    code: i64,
    data: Option<String>,
}

#[derive(Deserialize)]
struct LoginData {
    uid: JsonId,
    username: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum JsonId {
    String(String),
    Number(serde_json::Number),
}

impl JsonId {
    fn into_string(self) -> String {
        match self {
            Self::String(value) => value,
            Self::Number(value) => value.to_string(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSession {
    version: u32,
    domain: String,
    cookie: String,
    user: UserProfile,
}

pub struct HttpSessionTransport {
    client: Client,
    base_url: Url,
    login_url: Url,
}

impl HttpSessionTransport {
    pub fn new(base_url: &str, timeout: Duration) -> Result<Self, CoreError> {
        let base_url = Url::parse(base_url)
            .map_err(|error| CoreError::InvalidInput(format!("JM 服务地址无效: {error}")))?;
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            return Err(CoreError::InvalidInput(
                "JM 服务地址必须是有效的 HTTP(S) 基础地址".into(),
            ));
        }

        let mut login_url = base_url.clone();
        login_url
            .path_segments_mut()
            .map_err(|_| CoreError::InvalidInput("JM 服务地址不能作为基础地址".into()))?
            .pop_if_empty()
            .push("login");
        let client = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|error| CoreError::Transport(format!("无法初始化 JM HTTP 客户端: {error}")))?;

        Ok(Self {
            client,
            base_url,
            login_url,
        })
    }

    pub fn production(timeout: Duration) -> Result<Self, CoreError> {
        Self::new(upstream::DEFAULT_API_BASE_URL, timeout)
    }

    fn domain(&self) -> &str {
        self.base_url.as_str().trim_end_matches('/')
    }

    async fn login_at(
        &self,
        input: &LoginInput,
        timestamp: &str,
    ) -> Result<AuthenticatedSession, CoreError> {
        let auth = upstream::request_auth(timestamp);
        let response = self
            .client
            .post(self.login_url.clone())
            .header("token", auth.token)
            .header("tokenparam", auth.tokenparam)
            .header(USER_AGENT, JM_USER_AGENT)
            .form(&[
                ("username", input.username.as_str()),
                ("password", input.password.as_str()),
            ])
            .send()
            .await
            .map_err(request_error)?;

        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(CoreError::InvalidCredentials);
        }
        if response.status() != StatusCode::OK {
            return Err(CoreError::Transport(format!(
                "JM 登录服务返回 HTTP {}",
                response.status().as_u16()
            )));
        }

        let headers = response.headers().clone();
        let body = response_body(response).await?;
        let envelope: ApiEnvelope = serde_json::from_slice(&body)
            .map_err(|_| CoreError::InvalidData("JM 登录响应格式无效".into()))?;
        match envelope.code {
            200 => {}
            400 | 401 => return Err(CoreError::InvalidCredentials),
            code => {
                return Err(CoreError::Transport(format!(
                    "JM 登录服务返回业务码 {code}"
                )));
            }
        }

        let encoded = envelope
            .data
            .filter(|data| !data.is_empty())
            .ok_or_else(|| CoreError::InvalidData("JM 登录响应缺少加密数据".into()))?;
        let plaintext = upstream::decode_response_data(&encoded, timestamp)?;
        let data: LoginData = serde_json::from_slice(&plaintext)
            .map_err(|_| CoreError::InvalidData("JM 登录用户数据格式无效".into()))?;
        let user = UserProfile {
            id: data.uid.into_string(),
            username: data.username,
        };
        if user.id.is_empty() || user.username.is_empty() {
            return Err(CoreError::InvalidData("JM 登录用户数据不完整".into()));
        }

        let cookie = cookie_header(&headers)?;
        let stored = StoredSession {
            version: STORED_SESSION_VERSION,
            domain: self.domain().to_owned(),
            cookie,
            user: user.clone(),
        };
        let secret = serde_json::to_string(&stored)?;
        Ok(AuthenticatedSession { secret, user })
    }
}

impl SessionTransport for HttpSessionTransport {
    async fn login(&self, input: &LoginInput) -> Result<AuthenticatedSession, CoreError> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| CoreError::Transport("系统时间无效，无法生成 JM 请求签名".into()))?
            .as_secs()
            .to_string();
        self.login_at(input, &timestamp).await
    }

    async fn restore_session(&self, secret: &str) -> Result<UserProfile, CoreError> {
        let stored: StoredSession =
            serde_json::from_str(secret).map_err(|_| CoreError::Unauthorized)?;
        if stored.version != STORED_SESSION_VERSION
            || stored.domain != self.domain()
            || stored.cookie.is_empty()
            || stored.user.id.is_empty()
            || stored.user.username.is_empty()
        {
            return Err(CoreError::Unauthorized);
        }
        Ok(stored.user)
    }
}

fn request_error(error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport("JM 登录请求超时".into())
    } else {
        CoreError::Transport(format!("JM 登录请求失败: {error}"))
    }
}

async fn response_body(mut response: reqwest::Response) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(CoreError::InvalidData(
                "JM 登录响应超过 1 MiB 大小限制".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn cookie_header(headers: &HeaderMap) -> Result<String, CoreError> {
    let mut cookies = Vec::new();
    for value in headers.get_all(SET_COOKIE) {
        let value = value
            .to_str()
            .map_err(|_| CoreError::InvalidData("JM 会话 Cookie 编码无效".into()))?;
        let pair = value.split(';').next().unwrap_or_default();
        let (name, value) = pair
            .split_once('=')
            .ok_or_else(|| CoreError::InvalidData("JM 会话 Cookie 格式无效".into()))?;
        if name.is_empty()
            || name.chars().any(char::is_control)
            || value
                .chars()
                .any(|character| character.is_control() || matches!(character, ';' | '\r' | '\n'))
        {
            return Err(CoreError::InvalidData("JM 会话 Cookie 格式无效".into()));
        }
        cookies.push(format!("{name}={value}"));
    }

    if !cookies.iter().any(|cookie| cookie.starts_with("AVS=")) {
        return Err(CoreError::InvalidData(
            "JM 登录响应缺少 AVS 会话 Cookie".into(),
        ));
    }
    Ok(cookies.join("; "))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
        thread::{self, JoinHandle},
    };

    use super::*;

    const TIMESTAMP: &str = "1700566805";
    const LOGIN_RESPONSE: &str = include_str!("../../../../fixtures/session/login-response.json");

    struct TestServer {
        base_url: String,
        request: Arc<Mutex<Vec<u8>>>,
        worker: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn respond(status: &str, body: String, headers: &str, delay: Duration) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let request = Arc::new(Mutex::new(Vec::new()));
            let request_for_worker = Arc::clone(&request);
            let status = status.to_owned();
            let headers = headers.to_owned();
            let worker = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(1)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(1)))
                    .unwrap();
                let mut received = Vec::new();
                let mut buffer = [0_u8; 1024];
                let mut expected_bytes = None;
                while expected_bytes.is_none_or(|expected| received.len() < expected) {
                    let Ok(count) = stream.read(&mut buffer) else {
                        break;
                    };
                    if count == 0 {
                        break;
                    }
                    received.extend_from_slice(&buffer[..count]);
                    if expected_bytes.is_none()
                        && let Some(header_end) =
                            received.windows(4).position(|window| window == b"\r\n\r\n")
                    {
                        let header_text = String::from_utf8_lossy(&received[..header_end]);
                        let content_length = header_text
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        expected_bytes = Some(header_end + 4 + content_length);
                    }
                }
                *request_for_worker.lock().unwrap() = received;

                thread::sleep(delay);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            });

            Self {
                base_url: format!("http://{address}/api"),
                request,
                worker: Some(worker),
            }
        }

        fn success(body: String) -> Self {
            Self::respond(
                "200 OK",
                body,
                "Set-Cookie: AVS=fixture-session; Path=/; HttpOnly\r\nSet-Cookie: route=mock-node; Path=/\r\n",
                Duration::ZERO,
            )
        }

        fn request(&self) -> String {
            String::from_utf8(self.request.lock().unwrap().clone()).unwrap()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            if let Some(worker) = self.worker.take() {
                worker.join().unwrap();
            }
        }
    }

    fn transport(server: &TestServer) -> HttpSessionTransport {
        HttpSessionTransport::new(&server.base_url, Duration::from_secs(1)).unwrap()
    }

    fn input() -> LoginInput {
        LoginInput {
            username: "demo user".into(),
            password: "p@ss/word".into(),
        }
    }

    #[tokio::test]
    async fn login_signs_form_and_restores_versioned_session_locally() {
        let server = TestServer::success(LOGIN_RESPONSE.into());
        let transport = transport(&server);

        let session = transport.login_at(&input(), TIMESTAMP).await.unwrap();
        assert_eq!(session.user.id, "12345");
        assert_eq!(session.user.username, "fixture-user");
        assert!(
            session
                .secret
                .contains("AVS=fixture-session; route=mock-node")
        );
        assert!(
            session
                .secret
                .contains(&format!("\"domain\":\"{}\"", server.base_url))
        );
        assert!(!session.secret.contains("p@ss/word"));
        assert!(!format!("{session:?}").contains("AVS=fixture-session"));

        let restored = transport.restore_session(&session.secret).await.unwrap();
        assert_eq!(restored, session.user);

        let request = server.request();
        assert!(request.starts_with("POST /api/login HTTP/1.1\r\n"));
        assert!(
            request
                .to_lowercase()
                .contains("token: cce2cb071cd0cf371a2e34fd5ad66fd6\r\n")
        );
        assert!(
            request
                .to_lowercase()
                .contains("tokenparam: 1700566805,2.1.2\r\n")
        );
        assert!(
            request
                .to_lowercase()
                .contains("content-type: application/x-www-form-urlencoded\r\n")
        );
        assert!(request.ends_with("username=demo+user&password=p%40ss%2Fword"));
    }

    #[tokio::test]
    async fn business_and_http_401_are_invalid_credentials() {
        let business_error = TestServer::respond(
            "200 OK",
            r#"{"code":401,"data":null}"#.into(),
            "",
            Duration::ZERO,
        );
        let error = transport(&business_error)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidCredentials));

        let http_error = TestServer::respond("401 Unauthorized", "{}".into(), "", Duration::ZERO);
        let error = transport(&http_error)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidCredentials));
    }

    #[tokio::test]
    async fn non_success_status_is_a_transport_error() {
        let server =
            TestServer::respond("503 Service Unavailable", "{}".into(), "", Duration::ZERO);
        let error = transport(&server)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("503")));
    }

    #[tokio::test]
    async fn malformed_or_unencrypted_responses_are_invalid_data() {
        let malformed = TestServer::success("not-json".into());
        let error = transport(&malformed)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));

        let unencrypted = TestServer::success(r#"{"code":200,"data":"not base64!"}"#.into());
        let error = transport(&unencrypted)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn missing_avs_cookie_is_invalid_data() {
        let server = TestServer::respond(
            "200 OK",
            LOGIN_RESPONSE.into(),
            "Set-Cookie: route=mock-node; Path=/\r\n",
            Duration::ZERO,
        );
        let error = transport(&server)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(message) if message.contains("AVS")));
    }

    #[tokio::test]
    async fn corrupt_or_cross_domain_secrets_are_unauthorized() {
        let server = TestServer::success(LOGIN_RESPONSE.into());
        let transport = transport(&server);
        assert!(matches!(
            transport.restore_session("not-json").await,
            Err(CoreError::Unauthorized)
        ));

        let session = transport.login_at(&input(), TIMESTAMP).await.unwrap();
        let mut stored: serde_json::Value = serde_json::from_str(&session.secret).unwrap();
        stored["domain"] = serde_json::Value::String("https://example.invalid".into());
        assert!(matches!(
            transport.restore_session(&stored.to_string()).await,
            Err(CoreError::Unauthorized)
        ));
    }

    #[tokio::test]
    async fn timeout_is_a_transport_error() {
        let server = TestServer::respond("200 OK", "{}".into(), "", Duration::from_millis(100));
        let transport =
            HttpSessionTransport::new(&server.base_url, Duration::from_millis(20)).unwrap();
        let error = transport.login_at(&input(), TIMESTAMP).await.unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("超时")));
    }

    #[tokio::test]
    async fn oversized_response_is_rejected() {
        let server = TestServer::success(format!("\"{}\"", "x".repeat(MAX_RESPONSE_BYTES)));
        let error = transport(&server)
            .login_at(&input(), TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(message) if message.contains("1 MiB")));
    }

    #[test]
    fn invalid_base_urls_are_rejected() {
        for url in [
            "file:///tmp/jmcomic",
            "https://example.invalid/api?token=secret",
            "https://example.invalid/api#fragment",
            "not a url",
        ] {
            assert!(HttpSessionTransport::new(url, Duration::from_secs(1)).is_err());
        }
    }
}
