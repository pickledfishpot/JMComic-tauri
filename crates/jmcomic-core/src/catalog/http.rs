use std::time::Duration;

use reqwest::{Client, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::CoreError;

use super::{CatalogDetail, CatalogPage, CatalogTransport};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

fn request_error(error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport("目录请求超时".into())
    } else {
        CoreError::Transport(format!("目录请求失败: {error}"))
    }
}

fn endpoint_url(base_url: &Url, endpoint: &str) -> Result<Url, CoreError> {
    let mut url = base_url.clone();
    url.path_segments_mut()
        .map_err(|_| CoreError::InvalidInput("目录服务地址不能作为基础地址".into()))?
        .pop_if_empty()
        .push(endpoint);
    Ok(url)
}

async fn decode_response<T: DeserializeOwned>(response: Response) -> Result<T, CoreError> {
    let status = response.status();
    if status != StatusCode::OK {
        return Err(CoreError::Transport(format!(
            "目录服务返回 HTTP {}",
            status.as_u16()
        )));
    }

    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(CoreError::InvalidData("目录响应超过 1 MiB 大小限制".into()));
        }
        body.extend_from_slice(&chunk);
    }

    serde_json::from_slice(&body)
        .map_err(|error| CoreError::InvalidData(format!("目录响应格式无效: {error}")))
}

pub struct HttpCatalogTransport {
    client: Client,
    search_url: Url,
    detail_url: Url,
}

impl HttpCatalogTransport {
    pub fn new(base_url: &str, timeout: Duration) -> Result<Self, CoreError> {
        let base_url = Url::parse(base_url)
            .map_err(|error| CoreError::InvalidInput(format!("目录服务地址无效: {error}")))?;
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            return Err(CoreError::InvalidInput(
                "目录服务地址必须是有效的 HTTP(S) 基础地址".into(),
            ));
        }

        let search_url = endpoint_url(&base_url, "search")?;
        let detail_url = endpoint_url(&base_url, "detail")?;
        let client = Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化目录 HTTP 客户端: {error}"))
            })?;

        Ok(Self {
            client,
            search_url,
            detail_url,
        })
    }

    async fn get(&self, url: Url, query: &[(&str, &str)]) -> Result<Response, CoreError> {
        self.client
            .get(url)
            .query(query)
            .send()
            .await
            .map_err(request_error)
    }
}

impl CatalogTransport for HttpCatalogTransport {
    async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        let response = self
            .get(self.search_url.clone(), &[("query", query)])
            .await?;
        decode_response(response).await
    }

    async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        let response = self.get(self.detail_url.clone(), &[("id", id)]).await?;
        decode_response(response).await
    }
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

    struct TestServer {
        base_url: String,
        request: Arc<Mutex<String>>,
        worker: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn respond(status: &str, body: String, delay: Duration) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let request = Arc::new(Mutex::new(String::new()));
            let request_for_worker = Arc::clone(&request);
            let status = status.to_owned();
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
                while !received.windows(4).any(|window| window == b"\r\n\r\n") {
                    let count = stream.read(&mut buffer).unwrap();
                    if count == 0 {
                        break;
                    }
                    received.extend_from_slice(&buffer[..count]);
                }
                *request_for_worker.lock().unwrap() =
                    String::from_utf8(received).expect("request headers must be UTF-8");

                thread::sleep(delay);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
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

        fn request_line(&self) -> String {
            self.request
                .lock()
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_owned()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            if let Some(worker) = self.worker.take() {
                worker.join().unwrap();
            }
        }
    }

    fn transport(server: &TestServer) -> HttpCatalogTransport {
        HttpCatalogTransport::new(&server.base_url, Duration::from_secs(1)).unwrap()
    }

    #[tokio::test]
    async fn search_sends_encoded_query_and_deserializes_string_ids() {
        let server = TestServer::respond(
            "200 OK",
            r#"{"items":[{"id":"100002","title":"Tauri Field Guide","author":"WebView Team","coverId":"mock-cover","tags":["tauri"]}],"total":1,"query":"Rust & core"}"#.into(),
            Duration::ZERO,
        );

        let page = transport(&server).search("Rust & core").await.unwrap();

        assert_eq!(page.items[0].id, "100002");
        assert_eq!(page.total, 1);
        assert_eq!(
            server.request_line(),
            "GET /api/search?query=Rust+%26+core HTTP/1.1"
        );
    }

    #[tokio::test]
    async fn detail_sends_id_and_deserializes_chapters() {
        let server = TestServer::respond(
            "200 OK",
            r#"{"id":"100002","title":"Tauri Field Guide","author":"WebView Team","coverId":"mock-cover","tags":["tauri"],"description":"Mock detail","chapters":[{"id":"100002-chapter-001","title":"Typed commands"}]}"#.into(),
            Duration::ZERO,
        );

        let detail = transport(&server).detail("100002").await.unwrap();

        assert_eq!(detail.chapters[0].id, "100002-chapter-001");
        assert_eq!(server.request_line(), "GET /api/detail?id=100002 HTTP/1.1");
    }

    #[tokio::test]
    async fn detail_rejects_numeric_chapter_ids() {
        let server = TestServer::respond(
            "200 OK",
            r#"{"id":"100002","title":"Tauri Field Guide","author":"WebView Team","coverId":"mock-cover","tags":[],"description":"Mock detail","chapters":[{"id":1,"title":"Typed commands"}]}"#.into(),
            Duration::ZERO,
        );

        let error = transport(&server).detail("100002").await.unwrap_err();

        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn non_success_status_is_a_transport_error() {
        let server = TestServer::respond("503 Service Unavailable", "{}".into(), Duration::ZERO);

        let error = transport(&server).search("tauri").await.unwrap_err();

        assert!(matches!(error, CoreError::Transport(message) if message.contains("503")));
    }

    #[tokio::test]
    async fn malformed_json_is_invalid_data() {
        let server = TestServer::respond("200 OK", "not-json".into(), Duration::ZERO);

        let error = transport(&server).search("tauri").await.unwrap_err();

        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn numeric_upstream_ids_are_rejected() {
        let server = TestServer::respond(
            "200 OK",
            r#"{"items":[{"id":100002,"title":"Tauri Field Guide","author":"WebView Team","coverId":"mock-cover","tags":[]}],"total":1,"query":"tauri"}"#.into(),
            Duration::ZERO,
        );

        let error = transport(&server).search("tauri").await.unwrap_err();

        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn responses_over_one_mib_are_rejected() {
        let server =
            TestServer::respond("200 OK", "x".repeat(MAX_RESPONSE_BYTES + 1), Duration::ZERO);

        let error = transport(&server).search("tauri").await.unwrap_err();

        assert!(matches!(error, CoreError::InvalidData(message) if message.contains("1 MiB")));
    }

    #[tokio::test]
    async fn slow_responses_time_out() {
        let server = TestServer::respond("200 OK", "{}".into(), Duration::from_millis(250));
        let transport =
            HttpCatalogTransport::new(&server.base_url, Duration::from_millis(30)).unwrap();

        let error = transport.search("tauri").await.unwrap_err();

        assert!(matches!(error, CoreError::Transport(message) if message.contains("超时")));
    }

    #[test]
    fn invalid_base_urls_are_rejected() {
        for url in [
            "not-a-url",
            "ftp://127.0.0.1/mock",
            "http://127.0.0.1/mock?x=1",
        ] {
            let result = HttpCatalogTransport::new(url, Duration::from_secs(1));
            assert!(matches!(result, Err(CoreError::InvalidInput(_))));
        }
    }
}
