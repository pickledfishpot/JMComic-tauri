use std::time::Duration;

use reqwest::{Client, Response, StatusCode, Url, header::CONTENT_TYPE};

use crate::{CoreError, ImagePayload};

use super::{ReaderChapter, ReaderTransport};

const MAX_CHAPTER_BYTES: usize = 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;

fn request_error(error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport("阅读请求超时".into())
    } else {
        CoreError::Transport(format!("阅读请求失败: {error}"))
    }
}

fn endpoint_url(base_url: &Url, endpoint: &str) -> Result<Url, CoreError> {
    let mut url = base_url.clone();
    url.path_segments_mut()
        .map_err(|_| CoreError::InvalidInput("阅读服务地址不能作为基础地址".into()))?
        .pop_if_empty()
        .push(endpoint);
    Ok(url)
}

async fn body_bytes(response: Response, max_bytes: usize) -> Result<Vec<u8>, CoreError> {
    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if body.len().saturating_add(chunk.len()) > max_bytes {
            return Err(CoreError::InvalidData("阅读响应超过大小限制".into()));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn ensure_success(response: &Response) -> Result<(), CoreError> {
    if response.status() != StatusCode::OK {
        return Err(CoreError::Transport(format!(
            "阅读服务返回 HTTP {}",
            response.status().as_u16()
        )));
    }
    Ok(())
}

pub struct HttpReaderTransport {
    client: Client,
    chapter_url: Url,
    image_url: Url,
}

impl HttpReaderTransport {
    pub fn new(base_url: &str, timeout: Duration) -> Result<Self, CoreError> {
        let base_url = Url::parse(base_url)
            .map_err(|error| CoreError::InvalidInput(format!("阅读服务地址无效: {error}")))?;
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            return Err(CoreError::InvalidInput(
                "阅读服务地址必须是有效的 HTTP(S) 基础地址".into(),
            ));
        }
        let chapter_url = endpoint_url(&base_url, "chapter")?;
        let image_url = endpoint_url(&base_url, "image")?;
        let client = Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化阅读 HTTP 客户端: {error}"))
            })?;
        Ok(Self {
            client,
            chapter_url,
            image_url,
        })
    }

    async fn get(&self, url: Url, id: &str) -> Result<Response, CoreError> {
        let response = self
            .client
            .get(url)
            .query(&[("id", id)])
            .send()
            .await
            .map_err(request_error)?;
        ensure_success(&response)?;
        Ok(response)
    }
}

impl ReaderTransport for HttpReaderTransport {
    async fn chapter(&self, id: &str) -> Result<ReaderChapter, CoreError> {
        let response = self.get(self.chapter_url.clone(), id).await?;
        let body = body_bytes(response, MAX_CHAPTER_BYTES).await?;
        serde_json::from_slice(&body)
            .map_err(|error| CoreError::InvalidData(format!("阅读章节格式无效: {error}")))
    }

    async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let response = self.get(self.image_url.clone(), id).await?;
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if !content_type.starts_with("image/svg+xml") {
            return Err(CoreError::InvalidData(
                "阅读图片必须是 image/svg+xml".into(),
            ));
        }
        let bytes = body_bytes(response, MAX_IMAGE_BYTES).await?;
        if bytes.is_empty() {
            return Err(CoreError::InvalidData("阅读图片不能为空".into()));
        }
        Ok(ImagePayload {
            bytes,
            content_type: "image/svg+xml".into(),
        })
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
        fn respond(status: &str, content_type: &str, body: Vec<u8>, delay: Duration) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let request = Arc::new(Mutex::new(String::new()));
            let request_for_worker = Arc::clone(&request);
            let status = status.to_owned();
            let content_type = content_type.to_owned();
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
                let headers = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(headers.as_bytes());
                let _ = stream.write_all(&body);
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

    fn transport(server: &TestServer) -> HttpReaderTransport {
        HttpReaderTransport::new(&server.base_url, Duration::from_secs(1)).unwrap()
    }

    fn chapter_json(id: &str) -> String {
        format!(
            r#"{{"id":"{id}","catalogId":"100002","catalogTitle":"Tauri Field Guide","author":"WebView Team","title":"Typed commands","pages":[{{"id":"page-001","imageId":"reader-page-001"}}],"previousChapter":null,"nextChapter":null}}"#
        )
    }

    #[tokio::test]
    async fn chapter_sends_encoded_id_and_preserves_string_ids() {
        let server = TestServer::respond(
            "200 OK",
            "application/json",
            chapter_json("chapter & 1").into_bytes(),
            Duration::ZERO,
        );

        let chapter = transport(&server).chapter("chapter & 1").await.unwrap();

        assert_eq!(chapter.id, "chapter & 1");
        assert_eq!(chapter.pages[0].image_id, "reader-page-001");
        assert_eq!(
            server.request_line(),
            "GET /api/chapter?id=chapter+%26+1 HTTP/1.1"
        );
    }

    #[tokio::test]
    async fn image_returns_binary_svg_without_json_encoding() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><text>Page</text></svg>".to_vec();
        let server = TestServer::respond(
            "200 OK",
            "image/svg+xml; charset=utf-8",
            svg.clone(),
            Duration::ZERO,
        );

        let image = transport(&server).image("reader-page-001").await.unwrap();

        assert_eq!(image.bytes, svg);
        assert_eq!(image.content_type, "image/svg+xml");
        assert_eq!(
            server.request_line(),
            "GET /api/image?id=reader-page-001 HTTP/1.1"
        );
    }

    #[tokio::test]
    async fn numeric_chapter_ids_and_malformed_json_are_rejected() {
        let numeric = TestServer::respond(
            "200 OK",
            "application/json",
            br#"{"id":100002}"#.to_vec(),
            Duration::ZERO,
        );
        let error = transport(&numeric).chapter("100002").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));

        let malformed = TestServer::respond(
            "200 OK",
            "application/json",
            b"not-json".to_vec(),
            Duration::ZERO,
        );
        let error = transport(&malformed).chapter("100002").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn non_success_status_is_a_transport_error() {
        let server = TestServer::respond(
            "503 Service Unavailable",
            "application/json",
            b"{}".to_vec(),
            Duration::ZERO,
        );

        let error = transport(&server).chapter("100002").await.unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("503")));
    }

    #[tokio::test]
    async fn invalid_image_type_and_oversized_image_are_rejected() {
        let wrong_type = TestServer::respond(
            "200 OK",
            "text/plain",
            b"not-an-image".to_vec(),
            Duration::ZERO,
        );
        let error = transport(&wrong_type).image("reader-a").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));

        let oversized = TestServer::respond(
            "200 OK",
            "image/svg+xml",
            vec![1; MAX_IMAGE_BYTES + 1],
            Duration::ZERO,
        );
        let error = transport(&oversized).image("reader-a").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    #[tokio::test]
    async fn slow_responses_time_out() {
        let server = TestServer::respond(
            "200 OK",
            "application/json",
            b"{}".to_vec(),
            Duration::from_millis(250),
        );
        let transport =
            HttpReaderTransport::new(&server.base_url, Duration::from_millis(30)).unwrap();

        let error = transport.chapter("100002").await.unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("超时")));
    }

    #[test]
    fn invalid_base_urls_are_rejected() {
        for url in [
            "not-a-url",
            "ftp://127.0.0.1/mock",
            "http://127.0.0.1/mock?x=1",
        ] {
            let result = HttpReaderTransport::new(url, Duration::from_secs(1));
            assert!(matches!(result, Err(CoreError::InvalidInput(_))));
        }
    }
}
