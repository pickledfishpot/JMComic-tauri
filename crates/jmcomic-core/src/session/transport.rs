use crate::CoreError;

use super::{AuthenticatedSession, LoginInput, UserProfile};

pub const MOCK_USERNAME: &str = "demo";
pub const MOCK_PASSWORD: &str = "correct-password";
const MOCK_COOKIE: &str = "mock-session-token";

pub trait SessionTransport: Send + Sync {
    fn login(&self, input: &LoginInput) -> Result<AuthenticatedSession, CoreError>;
    fn restore_session(&self, cookie: &str) -> Result<UserProfile, CoreError>;
}

#[derive(Debug, Default)]
pub struct MockSessionTransport {
    network_failure: bool,
}

impl MockSessionTransport {
    pub fn with_network_failure() -> Self {
        Self {
            network_failure: true,
        }
    }
}

impl SessionTransport for MockSessionTransport {
    fn login(&self, input: &LoginInput) -> Result<AuthenticatedSession, CoreError> {
        if self.network_failure {
            return Err(CoreError::Transport("mock network failure".into()));
        }
        if input.username != MOCK_USERNAME || input.password != MOCK_PASSWORD {
            return Err(CoreError::InvalidCredentials);
        }

        Ok(AuthenticatedSession {
            cookie: MOCK_COOKIE.to_owned(),
            user: UserProfile {
                id: "mock-user".to_owned(),
                username: MOCK_USERNAME.to_owned(),
            },
        })
    }

    fn restore_session(&self, cookie: &str) -> Result<UserProfile, CoreError> {
        if self.network_failure {
            return Err(CoreError::Transport("mock network failure".into()));
        }
        if cookie != MOCK_COOKIE {
            return Err(CoreError::Unauthorized);
        }

        Ok(UserProfile {
            id: "mock-user".to_owned(),
            username: MOCK_USERNAME.to_owned(),
        })
    }
}
