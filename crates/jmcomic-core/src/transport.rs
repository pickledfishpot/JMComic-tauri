use std::time::Duration;

use crate::{CoreError, MockOptions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportResponse {
    pub body: Vec<u8>,
}

pub trait Transport: Send + Sync {
    fn get(&self, path: &str) -> Result<TransportResponse, CoreError>;

    fn chunk_delay(&self) -> Duration {
        Duration::ZERO
    }
}

fn reader_image(path: &str) -> Option<TransportResponse> {
    let image_id = path.strip_prefix("/images/")?;
    let image = crate::reader::mock_reader_image(image_id)?;
    Some(TransportResponse { body: image.bytes })
}

#[derive(Debug, Default)]
pub struct MockTransport {
    options: MockOptions,
}

impl MockTransport {
    pub fn set_options(&mut self, options: MockOptions) {
        self.options = options;
    }
}

impl Transport for MockTransport {
    fn get(&self, path: &str) -> Result<TransportResponse, CoreError> {
        if self.options.fail_download && path.starts_with("/download/") {
            return Err(CoreError::Transport(
                "mock download failure injected".to_owned(),
            ));
        }

        if let Some(response) = reader_image(path) {
            return Ok(response);
        }

        let body = match path {
            "/catalog/mock" => br#"{
                "id": "mock-item",
                "title": "Tauri Desktop PoC",
                "coverId": "mock-cover"
            }"#
            .to_vec(),
            "/images/mock-cover" => br##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="640" viewBox="0 0 480 640">
  <rect width="480" height="640" rx="32" fill="#1c2028"/>
  <circle cx="360" cy="140" r="90" fill="#337870" opacity=".65"/>
  <circle cx="120" cy="480" r="150" fill="#475587" opacity=".55"/>
  <text x="48" y="300" fill="#e8eaf0" font-family="system-ui" font-size="38" font-weight="700">JMComic Tauri</text>
  <text x="48" y="350" fill="#a6acb9" font-family="system-ui" font-size="22">Mock image protocol</text>
</svg>"##
                .to_vec(),
            "/download/mock-item" => b"JMComic Tauri desktop PoC\nThis file was downloaded through the mock transport.\n"
                .to_vec(),
            _ => return Err(CoreError::UnknownResource(path.to_owned())),
        };

        Ok(TransportResponse { body })
    }

    fn chunk_delay(&self) -> Duration {
        Duration::from_millis(u64::from(self.options.delay_ms))
    }
}
