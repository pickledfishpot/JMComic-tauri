use std::future::Future;

use crate::CoreError;

use super::{AuthenticatedSession, LoginInput, UserProfile};

pub const MOCK_USERNAME: &str = "demo";
pub const MOCK_PASSWORD: &str = "correct-password";
const MOCK_COOKIE: &str = "mock-session-token";

pub trait SessionTransport: Send + Sync {
    fn login(
        &self,
        input: &LoginInput,
    ) -> impl Future<Output = Result<AuthenticatedSession, CoreError>> + Send;

    fn restore_session(
        &self,
        secret: &str,
    ) -> impl Future<Output = Result<UserProfile, CoreError>> + Send;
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
    async fn login(&self, input: &LoginInput) -> Result<AuthenticatedSession, CoreError> {
        if self.network_failure {
            return Err(CoreError::Transport("mock network failure".into()));
        }
        if input.username != MOCK_USERNAME || input.password != MOCK_PASSWORD {
            return Err(CoreError::InvalidCredentials);
        }

        Ok(AuthenticatedSession {
            secret: MOCK_COOKIE.to_owned(),
            user: UserProfile {
                id: "mock-user".to_owned(),
                username: MOCK_USERNAME.to_owned(),
            },
        })
    }

    async fn restore_session(&self, secret: &str) -> Result<UserProfile, CoreError> {
        if self.network_failure {
            return Err(CoreError::Transport("mock network failure".into()));
        }
        if secret != MOCK_COOKIE {
            return Err(CoreError::Unauthorized);
        }

        Ok(UserProfile {
            id: "mock-user".to_owned(),
            username: MOCK_USERNAME.to_owned(),
        })
    }
}
