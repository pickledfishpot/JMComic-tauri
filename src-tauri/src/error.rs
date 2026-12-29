use jmcomic_core::CoreError;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub(crate) fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
        }
    }

    pub(crate) fn state() -> Self {
        Self::new("state_unavailable", "应用核心状态不可用")
    }
}

impl From<CoreError> for CommandError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Cancelled => Self::new("cancelled", "下载已取消"),
            CoreError::Paused => Self::new("paused", "下载已暂停"),
            CoreError::InvalidId(_) => Self::new("invalid_id", "资源标识不合法"),
            CoreError::InvalidInput(message) => Self::new("invalid_input", &message),
            CoreError::InvalidCredentials => Self::new("invalid_credentials", "用户名或密码错误"),
            CoreError::Unauthorized => Self::new("unauthorized", "登录状态已失效"),
            CoreError::UnknownResource(_) => Self::new("not_found", "mock 资源不存在"),
            CoreError::Transport(message) => Self::new("upstream", &message),
            CoreError::Database(_) | CoreError::Io(_) => Self::new("storage", "本地存储操作失败"),
            CoreError::SecureStore(_) => Self::new("secure_store", "安全存储操作失败"),
            CoreError::UnsupportedSchema(_) => {
                Self::new("unsupported_schema", "本地数据库版本不受支持")
            }
            CoreError::InvalidData(_) | CoreError::Json(_) => {
                Self::new("invalid_data", "mock 数据格式无效")
            }
        }
    }
}
