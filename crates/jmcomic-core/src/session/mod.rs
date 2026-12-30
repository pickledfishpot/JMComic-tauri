mod http;
mod model;
mod service;
mod store;
mod transport;

pub use http::HttpSessionTransport;
pub(crate) use http::session_cookie;
pub use model::{AuthenticatedSession, LoginInput, SessionView, UserProfile};
pub use service::SessionService;
pub use store::{MemorySecureStore, SecureStore};
pub use transport::{MOCK_PASSWORD, MOCK_USERNAME, MockSessionTransport, SessionTransport};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;

    fn input(password: &str) -> LoginInput {
        LoginInput {
            username: MOCK_USERNAME.to_owned(),
            password: password.to_owned(),
        }
    }

    #[tokio::test]
    async fn login_success_persists_and_restores_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );

        let login = service.login(input(MOCK_PASSWORD)).await.unwrap();
        assert!(login.authenticated);
        assert_eq!(login.user.unwrap().username, MOCK_USERNAME);

        let restored = service.restore().await.unwrap();
        assert!(restored.authenticated);
        assert_eq!(restored.user.unwrap().id, "mock-user");
    }

    #[tokio::test]
    async fn wrong_password_never_writes_a_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );

        let error = service.login(input("wrong-password")).await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidCredentials));
        assert!(!service.restore().await.unwrap().authenticated);
    }

    #[tokio::test]
    async fn failed_login_preserves_the_existing_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );
        service.login(input(MOCK_PASSWORD)).await.unwrap();

        let error = service.login(input("wrong-password")).await.unwrap_err();
        assert!(matches!(error, CoreError::InvalidCredentials));
        let restored = service.restore().await.unwrap();
        assert_eq!(restored.user.unwrap().username, MOCK_USERNAME);
    }

    #[tokio::test]
    async fn network_failure_never_writes_a_session() {
        let service = SessionService::new(
            MockSessionTransport::with_network_failure(),
            MemorySecureStore::default(),
        );

        let error = service.login(input(MOCK_PASSWORD)).await.unwrap_err();
        assert!(matches!(error, CoreError::Transport(_)));
        assert!(!service.restore().await.unwrap().authenticated);
    }

    #[tokio::test]
    async fn failed_restore_preserves_the_saved_session() {
        let store = MemorySecureStore::default();
        store.save("mock-session-token").unwrap();
        let service =
            SessionService::new(MockSessionTransport::with_network_failure(), store.clone());

        let error = service.restore().await.unwrap_err();
        assert!(matches!(error, CoreError::Transport(_)));
        assert_eq!(store.load().unwrap().as_deref(), Some("mock-session-token"));
    }

    #[tokio::test]
    async fn invalid_saved_session_is_cleared() {
        let store = MemorySecureStore::default();
        store.save("invalid-cookie").unwrap();
        let service = SessionService::new(MockSessionTransport::default(), store);

        assert!(!service.restore().await.unwrap().authenticated);
        assert!(!service.restore().await.unwrap().authenticated);
    }

    #[tokio::test]
    async fn logout_clears_the_saved_session() {
        let service = SessionService::new(
            MockSessionTransport::default(),
            MemorySecureStore::default(),
        );
        service.login(input(MOCK_PASSWORD)).await.unwrap();

        assert!(!service.logout().unwrap().authenticated);
        assert!(!service.restore().await.unwrap().authenticated);
    }
}
