use std::{
    fmt::Write as _,
    time::{SystemTime, UNIX_EPOCH},
};

use aes::Aes256;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ecb::{
    Decryptor,
    cipher::{BlockModeDecrypt, KeyInit, block_padding::Pkcs7},
};
use md5::{Digest as _, Md5};
use serde::Deserialize;

use crate::CoreError;

pub(crate) const DEFAULT_API_BASE_URL: &str = "https://www.cdnhjk.net";
pub(crate) const DEFAULT_IMAGE_BASE_URL: &str = "https://cdn-msp.jmapiproxy1.cc";
pub(crate) const APP_VERSION: &str = "2.1.2";
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 9; V1938CT Build/PQ3A.190705.11211812; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/91.0.4472.114 Safari/537.36";

const APP_SECRET: &str = "185Hcomic3PAPP7R";

type Aes256EcbDecryptor = Decryptor<Aes256>;

pub(crate) struct RequestAuth {
    pub(crate) token: String,
    pub(crate) tokenparam: String,
}

#[derive(Deserialize)]
pub(crate) struct ApiEnvelope {
    pub(crate) code: i64,
    pub(crate) data: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum JsonId {
    String(String),
    Number(serde_json::Number),
}

impl JsonId {
    pub(crate) fn into_string(self) -> String {
        match self {
            Self::String(value) => value,
            Self::Number(value) => value.to_string(),
        }
    }
}

pub(crate) fn current_timestamp() -> Result<String, CoreError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| CoreError::Transport("系统时间无效，无法生成 JM 请求签名".into()))?
        .as_secs()
        .to_string())
}

pub(crate) fn request_auth(timestamp: &str) -> RequestAuth {
    RequestAuth {
        token: md5_hex(&format!("{timestamp}{APP_SECRET}")),
        tokenparam: format!("{timestamp},{APP_VERSION}"),
    }
}

pub(crate) fn decode_response_data(data: &str, timestamp: &str) -> Result<Vec<u8>, CoreError> {
    let encrypted = BASE64
        .decode(data)
        .map_err(|_| CoreError::InvalidData("JM 响应不是有效的 Base64 数据".into()))?;
    let key = md5_hex(&format!("{timestamp}{APP_SECRET}"));
    let decryptor = Aes256EcbDecryptor::new_from_slice(key.as_bytes())
        .map_err(|_| CoreError::InvalidData("JM 响应解密密钥无效".into()))?;
    decryptor
        .decrypt_padded_vec::<Pkcs7>(&encrypted)
        .map_err(|_| CoreError::InvalidData("JM 响应解密失败".into()))
}

pub(crate) fn md5_hex(input: &str) -> String {
    let digest = Md5::digest(input.as_bytes());
    let mut encoded = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_matches_known_protocol_vector() {
        let auth = request_auth("1700566805");
        assert_eq!(auth.token, "cce2cb071cd0cf371a2e34fd5ad66fd6");
        assert_eq!(auth.tokenparam, "1700566805,2.1.2");
    }

    #[test]
    fn decrypts_aes_256_ecb_golden_vector() {
        let plaintext = decode_response_data(
            "/egmF2f5fxqVBS+W1/jvyYYkW9K0pmfj8U0FWgS9YvlnRjJXvl43QF0sxX3l/uWqeMhos400Z0pwNaZ8WE2/pFdk5T9Mnfvhx2Cu2zGQbI0=",
            "1700566805",
        )
        .unwrap();

        assert_eq!(
            String::from_utf8(plaintext).unwrap(),
            r#"{"name": "测试漫画", "total": 3, "content": [{"id": 123, "name": "abc"}]}"#
        );
    }

    #[test]
    fn rejects_invalid_base64_and_padding() {
        assert!(decode_response_data("not base64!", "1700566805").is_err());
        assert!(decode_response_data("YWJj", "1700566805").is_err());
    }
}
