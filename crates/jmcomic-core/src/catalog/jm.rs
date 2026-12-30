use std::{sync::Arc, time::Duration};

use reqwest::{
    Client, StatusCode, Url,
    header::{ACCEPT, COOKIE, USER_AGENT},
    redirect::Policy,
};
use serde::{Deserialize, de::DeserializeOwned};

use crate::{
    CoreError, ImagePayload,
    reader::normalize_image_payload,
    session::{SecureStore, session_cookie},
    upstream::{self, USER_AGENT as JM_USER_AGENT},
};

use super::{
    CatalogDetail, CatalogPage, CatalogSort, CatalogSummary, CatalogTransport, ChapterSummary,
};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const COVER_ACCEPT: &str = "image/jpeg,image/png,image/webp,image/gif";

#[derive(Deserialize)]
struct SearchData {
    total: Option<JsonCount>,
    content: Option<Vec<SummaryData>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum JsonCount {
    String(String),
    Number(serde_json::Number),
}

impl JsonCount {
    fn into_u32(self) -> Result<u32, CoreError> {
        match self {
            Self::String(value) => value
                .parse()
                .map_err(|_| CoreError::InvalidData("JM 目录总数格式无效".into())),
            Self::Number(value) => value
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| CoreError::InvalidData("JM 目录总数超出范围".into())),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AuthorData {
    One(String),
    Many(Vec<String>),
}

impl AuthorData {
    fn into_text(self) -> String {
        match self {
            Self::One(author) => author,
            Self::Many(authors) => authors.join(", "),
        }
    }
}

#[derive(Deserialize)]
struct SummaryData {
    id: upstream::JsonId,
    name: String,
    author: Option<AuthorData>,
    tags: Option<Vec<String>>,
}

impl SummaryData {
    fn into_summary(self) -> Result<CatalogSummary, CoreError> {
        let id = self.id.into_string();
        if id.is_empty() || self.name.is_empty() {
            return Err(CoreError::InvalidData("JM 目录条目缺少必要字段".into()));
        }
        Ok(CatalogSummary {
            id: id.clone(),
            title: self.name,
            author: self.author.map(AuthorData::into_text).unwrap_or_default(),
            cover_id: format!("jm-cover-{id}"),
            tags: self.tags.unwrap_or_default(),
        })
    }
}

#[derive(Deserialize)]
struct DetailData {
    id: Option<upstream::JsonId>,
    name: Option<String>,
    description: Option<String>,
    author: Option<AuthorData>,
    tags: Option<Vec<String>>,
    series: Option<Vec<SeriesData>>,
}

#[derive(Deserialize)]
struct SeriesData {
    id: upstream::JsonId,
    name: Option<String>,
}

pub struct JmCatalogTransport {
    client: Client,
    image_client: Client,
    base_url: Url,
    image_base_url: Url,
    search_url: Url,
    detail_url: Url,
    session_store: Option<Arc<dyn SecureStore>>,
}

impl JmCatalogTransport {
    pub fn new(base_url: &str, timeout: Duration) -> Result<Self, CoreError> {
        Self::build(base_url, upstream::DEFAULT_IMAGE_BASE_URL, timeout, None)
    }

    pub fn with_session_store(
        base_url: &str,
        timeout: Duration,
        session_store: Arc<dyn SecureStore>,
    ) -> Result<Self, CoreError> {
        Self::build(
            base_url,
            upstream::DEFAULT_IMAGE_BASE_URL,
            timeout,
            Some(session_store),
        )
    }

    pub fn with_image_base_url(
        base_url: &str,
        image_base_url: &str,
        timeout: Duration,
    ) -> Result<Self, CoreError> {
        Self::build(base_url, image_base_url, timeout, None)
    }

    pub fn production(
        timeout: Duration,
        session_store: Arc<dyn SecureStore>,
    ) -> Result<Self, CoreError> {
        Self::with_session_store(upstream::DEFAULT_API_BASE_URL, timeout, session_store)
    }

    fn build(
        base_url: &str,
        image_base_url: &str,
        timeout: Duration,
        session_store: Option<Arc<dyn SecureStore>>,
    ) -> Result<Self, CoreError> {
        let base_url = parse_base_url(base_url)?;
        let image_base_url = parse_base_url(image_base_url)?;

        let search_url = endpoint_url(&base_url, "search")?;
        let detail_url = endpoint_url(&base_url, "album")?;
        let client = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化 JM 目录 HTTP 客户端: {error}"))
            })?;
        let image_client = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|error| {
                CoreError::Transport(format!("无法初始化 JM 封面 HTTP 客户端: {error}"))
            })?;
        Ok(Self {
            client,
            image_client,
            base_url,
            image_base_url,
            search_url,
            detail_url,
            session_store,
        })
    }

    fn domain(&self) -> &str {
        self.base_url.as_str().trim_end_matches('/')
    }

    fn cookie_header(&self) -> Result<Option<String>, CoreError> {
        let Some(store) = &self.session_store else {
            return Ok(None);
        };
        store
            .load()?
            .map(|secret| session_cookie(&secret, self.domain()))
            .transpose()
    }

    async fn get_decoded<T: DeserializeOwned>(
        &self,
        url: Url,
        query: &[(&str, &str)],
        timestamp: &str,
    ) -> Result<T, CoreError> {
        let auth = upstream::request_auth(timestamp);
        let mut request = self
            .client
            .get(url)
            .query(query)
            .header("token", auth.token)
            .header("tokenparam", auth.tokenparam)
            .header(USER_AGENT, JM_USER_AGENT);
        if let Some(cookie) = self.cookie_header()? {
            request = request.header(COOKIE, cookie);
        }

        let response = request.send().await.map_err(request_error)?;
        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(CoreError::Unauthorized);
        }
        if response.status() != StatusCode::OK {
            return Err(CoreError::Transport(format!(
                "JM 目录服务返回 HTTP {}",
                response.status().as_u16()
            )));
        }

        let body = response_body(response).await?;
        let envelope: upstream::ApiEnvelope = serde_json::from_slice(&body)
            .map_err(|_| CoreError::InvalidData("JM 目录响应格式无效".into()))?;
        match envelope.code {
            200 => {}
            401 => return Err(CoreError::Unauthorized),
            code => {
                return Err(CoreError::Transport(format!(
                    "JM 目录服务返回业务码 {code}"
                )));
            }
        }
        let encoded = envelope
            .data
            .filter(|data| !data.is_empty())
            .ok_or_else(|| CoreError::InvalidData("JM 目录响应缺少加密数据".into()))?;
        let plaintext = upstream::decode_response_data(&encoded, timestamp)?;
        serde_json::from_slice(&plaintext)
            .map_err(|_| CoreError::InvalidData("JM 目录明文数据格式无效".into()))
    }

    async fn search_at(&self, query: &str, timestamp: &str) -> Result<CatalogPage, CoreError> {
        self.search_page_at(query, 1, CatalogSort::Latest, timestamp)
            .await
    }

    async fn search_page_at(
        &self,
        query: &str,
        page: u32,
        sort: CatalogSort,
        timestamp: &str,
    ) -> Result<CatalogPage, CoreError> {
        if query.is_empty() {
            return Ok(CatalogPage {
                items: Vec::new(),
                total: 0,
                query: String::new(),
            });
        }
        let page_parameter = page.to_string();
        let mut parameters = vec![("search_query", query)];
        if page > 1 {
            parameters.push(("page", page_parameter.as_str()));
        }
        parameters.push(("o", sort.as_str()));
        let data: SearchData = self
            .get_decoded(self.search_url.clone(), &parameters, timestamp)
            .await?;
        let items = data
            .content
            .unwrap_or_default()
            .into_iter()
            .map(SummaryData::into_summary)
            .collect::<Result<Vec<_>, _>>()?;
        let total = data
            .total
            .map(JsonCount::into_u32)
            .transpose()?
            .unwrap_or(0);
        Ok(CatalogPage {
            items,
            total,
            query: query.to_owned(),
        })
    }

    pub(crate) async fn detail_at(
        &self,
        id: &str,
        timestamp: &str,
    ) -> Result<CatalogDetail, CoreError> {
        let data: DetailData = self
            .get_decoded(
                self.detail_url.clone(),
                &[("comicName", ""), ("id", id)],
                timestamp,
            )
            .await?;
        let detail_id = data
            .id
            .map(upstream::JsonId::into_string)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| CoreError::UnknownResource(format!("catalog item {id}")))?;
        let title = data
            .name
            .filter(|name| !name.is_empty())
            .ok_or_else(|| CoreError::InvalidData("JM 漫画详情缺少标题".into()))?;
        let chapters = match data.series.unwrap_or_default() {
            series if series.is_empty() => vec![ChapterSummary {
                id: detail_id.clone(),
                title: title.clone(),
            }],
            series => series
                .into_iter()
                .enumerate()
                .map(|(index, chapter)| {
                    let id = chapter.id.into_string();
                    if id.is_empty() {
                        return Err(CoreError::InvalidData("JM 章节 ID 不能为空".into()));
                    }
                    let title = chapter
                        .name
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| format!("章节 {}", index + 1));
                    Ok(ChapterSummary { id, title })
                })
                .collect::<Result<Vec<_>, CoreError>>()?,
        };
        Ok(CatalogDetail {
            id: detail_id.clone(),
            title,
            author: data.author.map(AuthorData::into_text).unwrap_or_default(),
            cover_id: format!("jm-cover-{id}"),
            tags: data.tags.unwrap_or_default(),
            description: data.description.unwrap_or_default(),
            chapters,
        })
    }

    async fn cover_request(
        &self,
        catalog_id: &str,
        large: bool,
    ) -> Result<reqwest::Response, CoreError> {
        let filename = if large {
            format!("{catalog_id}_3x4.jpg")
        } else {
            format!("{catalog_id}.jpg")
        };
        let mut url = self.image_base_url.clone();
        url.path_segments_mut()
            .map_err(|_| CoreError::InvalidInput("JM 封面地址不能作为基础地址".into()))?
            .pop_if_empty()
            .extend(["media", "albums", &filename]);
        self.image_client
            .get(url)
            .header(USER_AGENT, JM_USER_AGENT)
            .header(ACCEPT, COVER_ACCEPT)
            .send()
            .await
            .map_err(cover_request_error)
    }
}

impl CatalogTransport for JmCatalogTransport {
    async fn search(&self, query: &str) -> Result<CatalogPage, CoreError> {
        let timestamp = upstream::current_timestamp()?;
        self.search_at(query, &timestamp).await
    }

    async fn search_page(
        &self,
        query: &str,
        page: u32,
        sort: CatalogSort,
    ) -> Result<CatalogPage, CoreError> {
        let timestamp = upstream::current_timestamp()?;
        self.search_page_at(query, page, sort, &timestamp).await
    }

    async fn detail(&self, id: &str) -> Result<CatalogDetail, CoreError> {
        let timestamp = upstream::current_timestamp()?;
        self.detail_at(id, &timestamp).await
    }

    async fn cover(&self, id: &str) -> Result<ImagePayload, CoreError> {
        let catalog_id = parse_cover_id(id)?;
        let response = self.cover_request(&catalog_id, true).await?;
        let response = if response.status() == StatusCode::NOT_FOUND {
            self.cover_request(&catalog_id, false).await?
        } else {
            response
        };
        if response.status() == StatusCode::NOT_FOUND {
            return Err(CoreError::UnknownResource(format!("catalog cover {id}")));
        }
        if response.status() != StatusCode::OK {
            return Err(CoreError::Transport(format!(
                "JM 封面服务返回 HTTP {}",
                response.status().as_u16()
            )));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .ok_or_else(|| CoreError::InvalidData("JM 封面缺少 Content-Type".into()))?
            .to_str()
            .map_err(|_| CoreError::InvalidData("JM 封面 Content-Type 编码无效".into()))?
            .to_owned();
        let bytes = cover_response_body(response).await?;
        normalize_image_payload(ImagePayload {
            bytes,
            content_type,
        })
        .map(|(payload, _)| payload)
    }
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

fn parse_cover_id(id: &str) -> Result<String, CoreError> {
    let catalog_id = id
        .strip_prefix("jm-cover-")
        .ok_or_else(|| CoreError::InvalidId("JM 封面 ID 不合法".into()))?;
    catalog_id
        .parse::<u32>()
        .map_err(|_| CoreError::InvalidId("JM 封面漫画 ID 必须是数字字符串".into()))?;
    Ok(catalog_id.to_owned())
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

fn request_error(error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport("JM 目录请求超时".into())
    } else {
        CoreError::Transport(format!("JM 目录请求失败: {error}"))
    }
}

fn cover_request_error(error: reqwest::Error) -> CoreError {
    if error.is_timeout() {
        CoreError::Transport("JM 封面请求超时".into())
    } else {
        CoreError::Transport(format!("JM 封面请求失败: {error}"))
    }
}

async fn cover_response_body(mut response: reqwest::Response) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(cover_request_error)? {
        if body.len().saturating_add(chunk.len()) > MAX_COVER_BYTES {
            return Err(CoreError::InvalidData(
                "JM 封面响应超过 10 MiB 大小限制".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn response_body(mut response: reqwest::Response) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(CoreError::InvalidData(
                "JM 目录响应超过 1 MiB 大小限制".into(),
            ));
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
        sync::{Arc, Mutex},
        thread::{self, JoinHandle},
    };

    use crate::session::MemorySecureStore;

    use super::*;

    const TIMESTAMP: &str = "1700566805";
    const SEARCH_RESPONSE: &str =
        include_str!("../../../../fixtures/catalog/jm-search-response.json");
    const DETAIL_RESPONSE: &str =
        include_str!("../../../../fixtures/catalog/jm-detail-response.json");
    const SINGLE_DETAIL_RESPONSE: &str =
        include_str!("../../../../fixtures/catalog/jm-single-detail-response.json");

    struct TestServer {
        base_url: String,
        request: Arc<Mutex<Vec<u8>>>,
        worker: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn respond(status: &str, body: &str, delay: Duration) -> Self {
            Self::respond_bytes(status, body.as_bytes().to_vec(), "application/json", delay)
        }

        fn respond_bytes(status: &str, body: Vec<u8>, content_type: &str, delay: Duration) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let request = Arc::new(Mutex::new(Vec::new()));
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
                *request_for_worker.lock().unwrap() = received;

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

        fn success(body: &str) -> Self {
            Self::respond("200 OK", body, Duration::ZERO)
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

    fn secret(domain: &str, cookie: &str) -> String {
        format!(
            r#"{{"version":1,"domain":"{domain}","cookie":"{cookie}","user":{{"id":"12345","username":"fixture-user"}}}}"#
        )
    }

    fn transport(server: &TestServer) -> JmCatalogTransport {
        JmCatalogTransport::new(&server.base_url, Duration::from_secs(1)).unwrap()
    }

    fn transport_with_session(
        server: &TestServer,
        store: Arc<MemorySecureStore>,
    ) -> JmCatalogTransport {
        JmCatalogTransport::with_session_store(&server.base_url, Duration::from_secs(1), store)
            .unwrap()
    }

    #[tokio::test]
    async fn search_signs_request_injects_cookie_and_normalizes_fields() {
        let server = TestServer::success(SEARCH_RESPONSE);
        let store = Arc::new(MemorySecureStore::default());
        store
            .save(&secret(&server.base_url, "AVS=fixture-session"))
            .unwrap();
        let page = transport_with_session(&server, store)
            .search_at("Rust & core", TIMESTAMP)
            .await
            .unwrap();

        assert_eq!(page.total, 1);
        assert_eq!(page.query, "Rust & core");
        assert_eq!(page.items[0].id, "100002");
        assert_eq!(page.items[0].title, "Tauri Field Guide");
        assert_eq!(page.items[0].author, "WebView Team, Rust Team");
        assert_eq!(page.items[0].cover_id, "jm-cover-100002");

        let request = server.request();
        assert!(
            request.starts_with("GET /api/search/?search_query=Rust+%26+core&o=mr HTTP/1.1\r\n")
        );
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
                .contains("cookie: avs=fixture-session\r\n")
        );
    }

    #[tokio::test]
    async fn search_page_sends_page_and_sort_parameters() {
        let server = TestServer::success(SEARCH_RESPONSE);
        transport(&server)
            .search_page_at("tauri", 2, CatalogSort::MostViewed, TIMESTAMP)
            .await
            .unwrap();

        assert!(
            server
                .request()
                .starts_with("GET /api/search/?search_query=tauri&page=2&o=mv HTTP/1.1\r\n")
        );
    }

    #[tokio::test]
    async fn detail_preserves_series_order_and_string_ids() {
        let server = TestServer::success(DETAIL_RESPONSE);
        let detail = transport(&server)
            .detail_at("100002", TIMESTAMP)
            .await
            .unwrap();

        assert_eq!(detail.id, "100002");
        assert_eq!(detail.author, "WebView Team");
        assert_eq!(detail.description, "Real protocol fixture");
        assert_eq!(detail.chapters[0].id, "200002");
        assert_eq!(detail.chapters[1].id, "200001");
        assert_eq!(detail.chapters[1].title, "First chapter");
        assert!(
            server
                .request()
                .starts_with("GET /api/album/?comicName=&id=100002 HTTP/1.1\r\n")
        );
    }

    #[tokio::test]
    async fn empty_series_falls_back_to_single_chapter() {
        let server = TestServer::success(SINGLE_DETAIL_RESPONSE);
        let detail = transport(&server)
            .detail_at("100003", TIMESTAMP)
            .await
            .unwrap();

        assert_eq!(detail.chapters.len(), 1);
        assert_eq!(detail.chapters[0].id, "100003");
        assert_eq!(detail.chapters[0].title, "Single chapter");
        assert!(detail.tags.is_empty());
        assert!(detail.description.is_empty());
    }

    #[tokio::test]
    async fn blank_search_returns_initial_state_without_network_or_storage() {
        let transport =
            JmCatalogTransport::new("http://127.0.0.1:1/api", Duration::from_secs(1)).unwrap();
        let page = transport.search_at("", TIMESTAMP).await.unwrap();
        assert_eq!(page.total, 0);
        assert!(page.items.is_empty());
        assert!(page.query.is_empty());
    }

    #[tokio::test]
    async fn missing_album_is_an_unknown_resource() {
        let server = TestServer::success(r#"{"code":200,"data":"9Urx817x6Qig1GdDWpYLiA=="}"#);
        let error = transport(&server)
            .detail_at("missing", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::UnknownResource(_)));
    }

    #[tokio::test]
    async fn http_and_business_401_are_unauthorized_without_deleting_secret() {
        let server = TestServer::respond("401 Unauthorized", "{}", Duration::ZERO);
        let store = Arc::new(MemorySecureStore::default());
        let saved = secret(&server.base_url, "AVS=fixture-session");
        store.save(&saved).unwrap();
        let error = transport_with_session(&server, store.clone())
            .search_at("tauri", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Unauthorized));
        assert_eq!(store.load().unwrap().as_deref(), Some(saved.as_str()));

        let business = TestServer::respond("200 OK", r#"{"code":401,"data":null}"#, Duration::ZERO);
        let error = transport(&business)
            .search_at("tauri", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Unauthorized));
    }

    #[tokio::test]
    async fn cookie_is_reloaded_and_never_crosses_domain() {
        let base_url = "http://127.0.0.1:1/api";
        let store = Arc::new(MemorySecureStore::default());
        store.save(&secret(base_url, "AVS=first")).unwrap();
        let transport =
            JmCatalogTransport::with_session_store(base_url, Duration::from_secs(1), store.clone())
                .unwrap();
        assert_eq!(
            transport.cookie_header().unwrap().as_deref(),
            Some("AVS=first")
        );

        store.save(&secret(base_url, "AVS=second")).unwrap();
        assert_eq!(
            transport.cookie_header().unwrap().as_deref(),
            Some("AVS=second")
        );

        store
            .save(&secret("https://example.invalid", "AVS=other"))
            .unwrap();
        assert!(matches!(
            transport.cookie_header(),
            Err(CoreError::Unauthorized)
        ));
    }

    #[tokio::test]
    async fn malformed_encrypted_response_is_invalid_data() {
        let server = TestServer::success(r#"{"code":200,"data":"not base64!"}"#);
        let error = transport(&server)
            .search_at("tauri", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(_)));
    }

    fn png_bytes() -> Vec<u8> {
        let image = image::DynamicImage::new_rgb8(1, 1);
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[tokio::test]
    async fn cover_returns_real_image_and_rejects_invalid_content_type() {
        let server = TestServer::respond_bytes("200 OK", png_bytes(), "image/png", Duration::ZERO);
        let transport = JmCatalogTransport::with_image_base_url(
            &server.base_url,
            &server.base_url,
            Duration::from_secs(1),
        )
        .unwrap();
        let payload = transport.cover("jm-cover-100002").await.unwrap();
        assert_eq!(payload.content_type, "image/png");
        assert!(!payload.bytes.is_empty());
        assert!(
            server
                .request()
                .starts_with("GET /api/media/albums/100002_3x4.jpg HTTP/1.1")
        );

        let invalid = TestServer::respond_bytes(
            "200 OK",
            b"<svg/>".to_vec(),
            "image/svg+xml",
            Duration::ZERO,
        );
        let transport = JmCatalogTransport::with_image_base_url(
            &invalid.base_url,
            &invalid.base_url,
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(transport.cover("jm-cover-100002").await.is_err());
    }

    #[tokio::test]
    async fn cover_falls_back_to_small_image_only_on_404() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let requests_for_worker = Arc::clone(&requests);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_for_worker = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            for (status, content_type, body) in [
                ("404 Not Found", "text/plain", Vec::new()),
                ("200 OK", "image/png", png_bytes()),
            ] {
                let (mut stream, _) = loop {
                    match listener.accept() {
                        Ok(connection) => break connection,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            if stop_for_worker.load(std::sync::atomic::Ordering::SeqCst) {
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
                let mut buffer = [0_u8; 1024];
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
                let headers = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(headers.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        let base_url = format!("http://{address}/api");
        let transport =
            JmCatalogTransport::with_image_base_url(&base_url, &base_url, Duration::from_secs(1))
                .unwrap();

        let payload = transport.cover("jm-cover-100002").await.unwrap();
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        worker.join().unwrap();

        assert_eq!(payload.content_type, "image/png");
        let requests = requests.lock().unwrap();
        assert!(requests[0].starts_with("GET /api/media/albums/100002_3x4.jpg"));
        assert!(requests[1].starts_with("GET /api/media/albums/100002.jpg"));
    }

    #[tokio::test]
    async fn invalid_cover_id_is_rejected_before_network() {
        let store = Arc::new(MemorySecureStore::default());
        let transport = JmCatalogTransport::with_session_store(
            "http://127.0.0.1:1/api",
            Duration::from_secs(1),
            store,
        )
        .unwrap();
        let error = transport.cover("reader-100002").await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidId(_)));
    }

    #[tokio::test]
    async fn timeout_and_response_limit_are_enforced() {
        let slow = TestServer::respond("200 OK", "{}", Duration::from_millis(100));
        let slow_transport =
            JmCatalogTransport::new(&slow.base_url, Duration::from_millis(20)).unwrap();
        let error = slow_transport
            .search_at("tauri", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Transport(message) if message.contains("超时")));

        let oversized = TestServer::success(&format!("\"{}\"", "x".repeat(MAX_RESPONSE_BYTES)));
        let error = transport(&oversized)
            .search_at("tauri", TIMESTAMP)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidData(message) if message.contains("1 MiB")));
    }

    #[test]
    fn invalid_base_urls_are_rejected() {
        for url in [
            "file:///tmp/jmcomic",
            "https://user:password@example.invalid/api",
            "https://example.invalid/api?token=secret",
            "https://example.invalid/api#fragment",
            "not a url",
        ] {
            assert!(JmCatalogTransport::new(url, Duration::from_secs(1)).is_err());
        }
    }
}
