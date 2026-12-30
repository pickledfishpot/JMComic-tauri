use std::{sync::Arc, time::Duration};

use reqwest::{
    Client, Response, StatusCode, Url,
    header::{ACCEPT, COOKIE, USER_AGENT},
    redirect::Policy,
};
use serde::{Deserialize, de::DeserializeOwned};

use crate::{
    CoreError, ImagePayload,
    catalog::{CatalogDetail, JmCatalogTransport},
    session::{SecureStore, session_cookie},
    upstream::{self, USER_AGENT as JM_USER_AGENT},
};

use super::{
    ReaderChapter, ReaderPage, ReaderTransport,
    deslice::{deslice_image, parse_scramble_id},
};

const MAX_API_BYTES: usize = 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const IMAGE_ACCEPT: &str = "image/jpeg,image/png,image/webp,image/gif";

#[derive(Deserialize)]
struct ChapterData {
    images: Option<Vec<String>>,
}

#[derive(Debug)]
struct ImageReference {
    chapter_id: String,
    scramble_id: u32,
    filename: String,
    picture_name: String,
}

impl ImageReference {
    fn parse(id: &str) -> Result<Self, CoreError> {
        let mut parts = id
            .strip_prefix("jm-")
            .ok_or_else(|| CoreError::InvalidId("JM 图片 ID 不合法".into()))?
            .splitn(3, '-');
        let chapter_id = parts.next().unwrap_or_default();
        let scramble_id = parts.next().unwrap_or_default();
        let filename = parts.next().unwrap_or_default();
        chapter_id
            .parse::<u32>()
            .map_err(|_| CoreError::InvalidId("JM 章节 ID 必须是数字字符串".into()))?;
        let scramble_id = scramble_id
            .parse::<u32>()
            .map_err(|_| CoreError::InvalidId("JM scramble_id 不合法".into()))?;
        validate_filename(filename)?;
        let picture_name = filename
            .rsplit_once('.')
            .map(|(name, _)| name)
            .unwrap_or(filename)
            .to_owned();
        Ok(Self {
            chapter_id: chapter_id.to_owned(),
            scramble_id,
            filename: filename.to_owned(),
            picture_name,
        })
    }

    fn image_id(chapter_id: &str, scramble_id: u32, filename: &str) -> String {
        format!("jm-{chapter_id}-{scramble_id}-{filename}")
    }
}

pub struct JmReaderTransport {
    catalog: JmCatalogTransport,
    api_client: Client,
    image_client: Client,
    base_url: Url,
    image_base_url: Url,
    chapter_url: Url,
    scramble_url: Url,
    session_store: Arc<dyn SecureStore>,
}

impl JmReaderTransport {
    pub fn new(
        api_base_url: &str,
        image_base_url: &str,
        api_timeout: Duration,
        image_timeout: Duration,
        session_store: Arc<dyn SecureStore>,
    ) -> Result<Self, CoreError> {
        let base_url = parse_base_url(api_base_url)?;
        let image_base_url = parse_base_url(image_base_url)?;
        let chapter_url = endpoint_url(&base_url, "chapter")?;
        let scramble_url = endpoint_url(&base_url, "chapter_view_template")?;
        let api_client = Client::builder()
            .timeout(api_timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化 JM 阅读 HTTP 客户端: {error}"))
            })?;
        let image_client = Client::builder()
            .timeout(image_timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化 JM 图片 HTTP 客户端: {error}"))
            })?;
        let catalog = JmCatalogTransport::with_session_store(
            api_base_url,
            api_timeout,
            Arc::clone(&session_store),
        )?;
        Ok(Self {
            catalog,
            api_client,
            image_client,
            base_url,
            image_base_url,
            chapter_url,
            scramble_url,
            session_store,
        })
    }

    pub fn production(session_store: Arc<dyn SecureStore>) -> Result<Self, CoreError> {
        Self::new(
            upstream::DEFAULT_API_BASE_URL,
            upstream::DEFAULT_IMAGE_BASE_URL,
            Duration::from_secs(10),
            Duration::from_secs(30),
            session_store,
        )
    }

    fn domain(&self) -> &str {
        self.base_url.as_str().trim_end_matches('/')
    }

    fn cookie_header(&self) -> Result<Option<String>, CoreError> {
        self.session_store
            .load()?
            .map(|secret| session_cookie(&secret, self.domain()))
            .transpose()
    }

    async fn api_get(
        &self,
        url: Url,
        query: &[(&str, &str)],
        timestamp: &str,
    ) -> Result<Response, CoreError> {
        let auth = upstream::request_auth(timestamp);
        let mut request = self
            .api_client
            .get(url)
            .query(query)
            .header("token", auth.token)
            .header("tokenparam", auth.tokenparam)
            .header(USER_AGENT, JM_USER_AGENT);
        if let Some(cookie) = self.cookie_header()? {
            request = request.header(COOKIE, cookie);
        }
        let response = request.send().await.map_err(api_request_error)?;
        ensure_api_success(&response)?;
        Ok(response)
    }

    async fn decoded<T: DeserializeOwned>(
        &self,
        url: Url,
        query: &[(&str, &str)],
        timestamp: &str,
    ) -> Result<T, CoreError> {
        let response = self.api_get(url, query, timestamp).await?;
        let body = response_body(response, MAX_API_BYTES, "JM 阅读 API", api_request_error).await?;
        let envelope: upstream::ApiEnvelope = serde_json::from_slice(&body)
            .map_err(|_| CoreError::InvalidData("JM 阅读响应格式无效".into()))?;
        match envelope.code {
            200 => {}
            401 => return Err(CoreError::Unauthorized),
            code => {
                return Err(CoreError::Transport(format!(
                    "JM 阅读服务返回业务码 {code}"
                )));
            }
        }
        let encoded = envelope
            .data
            .filter(|data| !data.is_empty())
            .ok_or_else(|| CoreError::InvalidData("JM 阅读响应缺少加密数据".into()))?;
        let plaintext = upstream::decode_response_data(&encoded, timestamp)?;
        serde_json::from_slice(&plaintext)
            .map_err(|_| CoreError::InvalidData("JM 章节明文数据格式无效".into()))
    }

    async fn scramble_id(&self, id: &str, timestamp: &str) -> Result<u32, CoreError> {
        let response = self
            .api_get(
                self.scramble_url.clone(),
                &[
                    ("id", id),
                    ("mode", "vertical"),
                    ("page", "0"),
                    ("app_img_shunt", "NaN"),
                ],
                timestamp,
            )
            .await?;
        let body = response_body(response, MAX_API_BYTES, "JM 阅读 API", api_request_error).await?;
        let html = String::from_utf8(body)
            .map_err(|_| CoreError::InvalidData("JM 阅读模板不是 UTF-8 文本".into()))?;
        Ok(parse_scramble_id(&html))
    }

    async fn chapter_with_catalog_at(
        &self,
        id: &str,
        catalog_id: Option<&str>,
        timestamp: &str,
    ) -> Result<ReaderChapter, CoreError> {
        let catalog_id = catalog_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| CoreError::InvalidInput("真实 JM 阅读需要漫画 catalogId".into()))?;
        let detail = self.catalog.detail_at(catalog_id, timestamp).await?;
        let chapter_index = detail
            .chapters
            .iter()
            .position(|chapter| chapter.id == id)
            .ok_or_else(|| CoreError::UnknownResource(format!("reader chapter {id}")))?;
        let data: ChapterData = self
            .decoded(
                self.chapter_url.clone(),
                &[("comicName", ""), ("skip", ""), ("id", id)],
                timestamp,
            )
            .await?;
        let scramble_id = self.scramble_id(id, timestamp).await?;
        let pages = reader_pages(id, scramble_id, data.images.unwrap_or_default())?;
        Ok(reader_chapter(detail, chapter_index, pages))
    }
}

impl ReaderTransport for JmReaderTransport {
    async fn chapter(&self, _id: &str) -> Result<ReaderChapter, CoreError> {
        Err(CoreError::InvalidInput(
            "真实 JM 阅读需要漫画 catalogId".into(),
        ))
    }

    async fn chapter_with_catalog(
        &self,
        id: &str,
        catalog_id: Option<&str>,
    ) -> Result<ReaderChapter, CoreError> {
        let timestamp = upstream::current_timestamp()?;
        self.chapter_with_catalog_at(id, catalog_id, &timestamp)
            .await
    }

    async fn image(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let reference = ImageReference::parse(id)?;
        let mut url = self.image_base_url.clone();
        url.path_segments_mut()
            .map_err(|_| CoreError::InvalidInput("JM 图片地址不能作为基础地址".into()))?
            .pop_if_empty()
            .extend([
                "media",
                "photos",
                &reference.chapter_id,
                &reference.filename,
            ]);
        let response = self
            .image_client
            .get(url)
            .header(USER_AGENT, JM_USER_AGENT)
            .header(ACCEPT, IMAGE_ACCEPT)
            .send()
            .await
            .map_err(image_request_error)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(CoreError::UnknownResource(format!("reader image {id}")));
        }
        if response.status() != StatusCode::OK {
            return Err(CoreError::Transport(format!(
                "JM 图片服务返回 HTTP {}",
                response.status().as_u16()
            )));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .ok_or_else(|| CoreError::InvalidData("JM 图片缺少 Content-Type".into()))?
            .to_str()
            .map_err(|_| CoreError::InvalidData("JM 图片 Content-Type 编码无效".into()))?
            .to_owned();
        let bytes =
            response_body(response, MAX_IMAGE_BYTES, "JM 图片", image_request_error).await?;
        let payload = ImagePayload {
            bytes,
            content_type,
        };
        tokio::task::spawn_blocking(move || {
            deslice_image(
                payload,
                &reference.chapter_id,
                reference.scramble_id,
                &reference.picture_name,
            )
        })
        .await
        .map_err(|_| CoreError::Transport("JM 图片反分割任务已中断".into()))?
    }
}

fn reader_chapter(
    detail: CatalogDetail,
    chapter_index: usize,
    pages: Vec<ReaderPage>,
) -> ReaderChapter {
    let chapter = detail.chapters[chapter_index].clone();
    ReaderChapter {
        id: chapter.id,
        catalog_id: detail.id,
        catalog_title: detail.title,
        author: detail.author,
        title: chapter.title,
        pages,
        previous_chapter: chapter_index
            .checked_sub(1)
            .and_then(|index| detail.chapters.get(index).cloned()),
        next_chapter: detail.chapters.get(chapter_index + 1).cloned(),
    }
}

fn reader_pages(
    chapter_id: &str,
    scramble_id: u32,
    filenames: Vec<String>,
) -> Result<Vec<ReaderPage>, CoreError> {
    let mut pages = Vec::new();
    for filename in filenames {
        validate_filename(&filename)?;
        let Some(page_number) = filename
            .as_bytes()
            .windows(1)
            .position(|byte| byte[0].is_ascii_digit())
            .and_then(|start| {
                let digits = filename.as_bytes()[start..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_digit())
                    .count();
                filename[start..start + digits].parse::<u32>().ok()
            })
        else {
            continue;
        };
        pages.push((page_number, filename));
    }
    pages.sort_by_key(|(page_number, _)| *page_number);
    Ok(pages
        .into_iter()
        .map(|(page_number, filename)| ReaderPage {
            id: format!("{chapter_id}-page-{page_number:03}"),
            image_id: ImageReference::image_id(chapter_id, scramble_id, &filename),
        })
        .collect())
}

fn validate_filename(filename: &str) -> Result<(), CoreError> {
    if filename.is_empty()
        || filename == "."
        || filename == ".."
        || filename.contains('/')
        || filename.contains('\\')
        || filename.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidId("JM 图片文件名不合法".into()));
    }
    Ok(())
}

fn parse_base_url(value: &str) -> Result<Url, CoreError> {
    let url = Url::parse(value)
        .map_err(|error| CoreError::InvalidInput(format!("JM 服务地址无效: {error}")))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(CoreError::InvalidInput(
            "JM 服务地址必须是无凭据的 HTTP(S) 基础地址".into(),
        ));
    }
    Ok(url)
}

fn endpoint_url(base_url: &Url, endpoint: &str) -> Result<Url, CoreError> {
    let mut url = base_url.clone();
    url.path_segments_mut()
        .map_err(|_| CoreError::InvalidInput("JM 服务地址不能作为基础地址".into()))?
        .pop_if_empty()
        .push(endpoint)
        .push("");
    Ok(url)
}

fn ensure_api_success(response: &Response) -> Result<(), CoreError> {
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(CoreError::Unauthorized);
    }
    if response.status() != StatusCode::OK {
        return Err(CoreError::Transport(format!(
            "JM 阅读服务返回 HTTP {}",
            response.status().as_u16()
        )));
    }
    Ok(())
}

fn api_request_error(error: reqwest::Error) -> CoreError {
    request_error("JM 阅读 API", error)
}

fn image_request_error(error: reqwest::Error) -> CoreError {
    request_error("JM 图片", error)
}

fn request_error(kind: &str, error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport(format!("{kind}请求超时"))
    } else {
        CoreError::Transport(format!("{kind}请求失败: {error}"))
    }
}

async fn response_body(
    mut response: Response,
    max_bytes: usize,
    kind: &str,
    request_error: impl Fn(reqwest::Error) -> CoreError,
) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(&request_error)? {
        if body.len().saturating_add(chunk.len()) > max_bytes {
            return Err(CoreError::InvalidData(format!("{kind}响应超过大小限制")));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread::{self, JoinHandle},
    };

    use image::{DynamicImage, ImageBuffer, ImageFormat, ImageReader, Rgb};
    use std::io::Cursor;

    use crate::session::MemorySecureStore;

    use super::*;

    const TIMESTAMP: &str = "1700566805";
    const DETAIL_RESPONSE: &str =
        include_str!("../../../../fixtures/catalog/jm-detail-response.json");
    const CHAPTER_RESPONSE: &str =
        include_str!("../../../../fixtures/reader/jm-chapter-response.json");

    struct TestResponse {
        status: String,
        content_type: String,
        body: Vec<u8>,
        delay: Duration,
    }

    impl TestResponse {
        fn json(body: &str) -> Self {
            Self {
                status: "200 OK".into(),
                content_type: "application/json".into(),
                body: body.as_bytes().to_vec(),
                delay: Duration::ZERO,
            }
        }

        fn text(body: &str) -> Self {
            Self {
                status: "200 OK".into(),
                content_type: "text/html".into(),
                body: body.as_bytes().to_vec(),
                delay: Duration::ZERO,
            }
        }

        fn image(content_type: &str, body: Vec<u8>) -> Self {
            Self {
                status: "200 OK".into(),
                content_type: content_type.into(),
                body,
                delay: Duration::ZERO,
            }
        }
    }

    struct TestServer {
        base_url: String,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn new(responses: Vec<TestResponse>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let address = listener.local_addr().unwrap();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let requests_for_worker = Arc::clone(&requests);
            let stop = Arc::new(AtomicBool::new(false));
            let stop_for_worker = Arc::clone(&stop);
            let worker = thread::spawn(move || {
                for response in responses {
                    let (mut stream, _) = loop {
                        match listener.accept() {
                            Ok(connection) => break connection,
                            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                if stop_for_worker.load(Ordering::SeqCst) {
                                    return;
                                }
                                thread::sleep(Duration::from_millis(2));
                            }
                            Err(_) => return,
                        }
                    };
                    stream
                        .set_read_timeout(Some(Duration::from_secs(1)))
                        .unwrap();
                    let mut received = Vec::new();
                    let mut buffer = [0_u8; 2048];
                    while !received.windows(4).any(|window| window == b"\r\n\r\n") {
                        let count = stream.read(&mut buffer).unwrap();
                        if count == 0 {
                            break;
                        }
                        received.extend_from_slice(&buffer[..count]);
                    }
                    requests_for_worker
                        .lock()
                        .unwrap()
                        .push(String::from_utf8(received).unwrap());
                    thread::sleep(response.delay);
                    let headers = format!(
                        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        response.status,
                        response.content_type,
                        response.body.len()
                    );
                    let _ = stream.write_all(headers.as_bytes());
                    let _ = stream.write_all(&response.body);
                }
            });
            Self {
                base_url: format!("http://{address}/api"),
                requests,
                stop,
                worker: Some(worker),
            }
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(worker) = self.worker.take() {
                worker.join().unwrap();
            }
        }
    }

    fn secret(domain: &str) -> String {
        format!(
            r#"{{"version":1,"domain":"{domain}","cookie":"AVS=fixture-session","user":{{"id":"12345","username":"fixture-user"}}}}"#
        )
    }

    fn transport(server: &TestServer) -> JmReaderTransport {
        let store = Arc::new(MemorySecureStore::default());
        store.save(&secret(&server.base_url)).unwrap();
        JmReaderTransport::new(
            &server.base_url,
            &server.base_url,
            Duration::from_secs(1),
            Duration::from_secs(1),
            store,
        )
        .unwrap()
    }

    fn png_from_rows(rows: &[u8]) -> Vec<u8> {
        let mut image = ImageBuffer::new(1, u32::try_from(rows.len()).unwrap());
        for (y, value) in rows.iter().enumerate() {
            image.put_pixel(0, y as u32, Rgb([*value, 0, 0]));
        }
        let mut bytes = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[tokio::test]
    async fn chapter_loads_real_metadata_pages_navigation_and_cookie() {
        let server = TestServer::new(vec![
            TestResponse::json(DETAIL_RESPONSE),
            TestResponse::json(CHAPTER_RESPONSE),
            TestResponse::text("<script>var scramble_id = 220981;</script>"),
        ]);
        let chapter = transport(&server)
            .chapter_with_catalog_at("200002", Some("100002"), TIMESTAMP)
            .await
            .unwrap();

        assert_eq!(chapter.id, "200002");
        assert_eq!(chapter.catalog_id, "100002");
        assert_eq!(chapter.catalog_title, "Tauri Field Guide");
        assert_eq!(chapter.title, "Second chapter");
        assert_eq!(chapter.pages.len(), 2);
        assert_eq!(chapter.pages[0].id, "200002-page-001");
        assert_eq!(chapter.pages[0].image_id, "jm-200002-220981-00001.png");
        assert_eq!(chapter.pages[1].image_id, "jm-200002-220981-00002.png");
        assert!(chapter.previous_chapter.is_none());
        assert_eq!(chapter.next_chapter.unwrap().id, "200001");

        let requests = server.requests();
        assert!(requests[0].starts_with("GET /api/album/?comicName=&id=100002 HTTP/1.1"));
        assert!(requests[1].starts_with("GET /api/chapter/?comicName=&skip=&id=200002 HTTP/1.1"));
        assert!(requests[2].starts_with(
            "GET /api/chapter_view_template/?id=200002&mode=vertical&page=0&app_img_shunt=NaN HTTP/1.1"
        ));
        assert!(
            requests[1]
                .to_lowercase()
                .contains("cookie: avs=fixture-session")
        );
        assert!(
            requests[1]
                .to_lowercase()
                .contains("token: cce2cb071cd0cf371a2e34fd5ad66fd6")
        );
    }

    #[tokio::test]
    async fn chapter_requires_catalog_context() {
        let store = Arc::new(MemorySecureStore::default());
        let transport = JmReaderTransport::new(
            "http://127.0.0.1:1/api",
            "http://127.0.0.1:1",
            Duration::from_secs(1),
            Duration::from_secs(1),
            store,
        )
        .unwrap();
        let error = transport.chapter("200002").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn image_downloads_and_deslices_on_blocking_task() {
        let source = png_from_rows(&(0..13).map(|row| row as u8).collect::<Vec<_>>());
        assert_eq!(
            crate::reader::deslice::segmentation_num("220980", 220980, "00001").unwrap(),
            10
        );
        let server = TestServer::new(vec![TestResponse::image("image/png", source)]);
        let payload = transport(&server)
            .image("jm-220980-220980-00001.png")
            .await
            .unwrap();
        assert_eq!(payload.content_type, "image/png");

        let decoded = ImageReader::new(Cursor::new(payload.bytes))
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap()
            .to_rgb8();
        let expected = [9, 10, 11, 12, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        let actual = (0..13)
            .map(|y| decoded.get_pixel(0, y).0[0])
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        assert!(
            server.requests()[0].starts_with("GET /api/media/photos/220980/00001.png HTTP/1.1")
        );
    }

    #[tokio::test]
    async fn gif_is_returned_without_reencoding() {
        let bytes = b"GIF89a fixture".to_vec();
        let server = TestServer::new(vec![TestResponse::image("image/gif", bytes.clone())]);
        let payload = transport(&server)
            .image("jm-200002-220980-00001.gif")
            .await
            .unwrap();
        assert_eq!(payload.bytes, bytes);
        assert_eq!(payload.content_type, "image/gif");
    }

    #[tokio::test]
    async fn invalid_image_ids_do_not_start_requests() {
        let server = TestServer::new(Vec::new());
        for id in [
            "reader-200002-page-001",
            "jm-200002-220980-../secret",
            "jm-200002-220980-../secret.png",
            "jm-not-a-number-220980-00001.png",
        ] {
            assert!(transport(&server).image(id).await.is_err());
        }
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn invalid_content_type_and_timeout_are_errors() {
        let svg = TestServer::new(vec![TestResponse::image(
            "image/svg+xml",
            b"<svg/>".to_vec(),
        )]);
        let error = transport(&svg)
            .image("jm-200002-220980-00001.png")
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));

        let mut slow_response = TestResponse::image("image/png", png_from_rows(&[1]));
        slow_response.delay = Duration::from_millis(100);
        let slow = TestServer::new(vec![slow_response]);
        let store = Arc::new(MemorySecureStore::default());
        let transport = JmReaderTransport::new(
            &slow.base_url,
            &slow.base_url,
            Duration::from_secs(1),
            Duration::from_millis(20),
            store,
        )
        .unwrap();
        let error = transport
            .image("jm-200002-220980-00001.png")
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("超时")));
    }

    #[test]
    fn invalid_base_urls_are_rejected() {
        let store = Arc::new(MemorySecureStore::default());
        for url in [
            "file:///tmp/jmcomic",
            "https://user:password@example.invalid/api",
            "https://example.invalid/api?token=secret",
            "not a url",
        ] {
            assert!(
                JmReaderTransport::new(
                    url,
                    "https://example.invalid",
                    Duration::from_secs(1),
                    Duration::from_secs(1),
                    store.clone(),
                )
                .is_err()
            );
        }
    }
}
