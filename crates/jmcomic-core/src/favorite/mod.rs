mod model;
mod service;

pub use model::{FavoriteInput, FavoriteItem, FavoritePage};
pub use service::FavoriteService;

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::{CoreError, download::DownloadService, reader::MockReaderTransport};

    fn service(temp: &TempDir) -> FavoriteService {
        FavoriteService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
        )
    }

    fn input() -> FavoriteInput {
        FavoriteInput {
            catalog_id: "100002".into(),
            catalog_title: "Tauri Field Guide".into(),
            author: "WebView Team".into(),
            cover_id: "mock-cover".into(),
        }
    }

    #[test]
    fn add_is_idempotent_and_preserves_created_time() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        service.add(input()).unwrap();
        let connection = rusqlite::Connection::open(temp.path().join("poc.sqlite")).unwrap();
        connection
            .execute("UPDATE favorite_catalog SET created_at = 100", [])
            .unwrap();
        drop(connection);
        let mut updated = input();
        updated.catalog_title = "Updated title".into();

        let favorite = service.add(updated).unwrap();

        assert_eq!(favorite.created_at, 100);
        assert_eq!(favorite.catalog_title, "Updated title");
        assert_eq!(service.search("").unwrap().total, 1);
    }

    #[test]
    fn search_and_remove_survive_reopen() {
        let temp = TempDir::new().unwrap();
        service(&temp).add(input()).unwrap();
        let reopened = service(&temp);

        assert_eq!(reopened.search("tauri").unwrap().total, 1);
        assert_eq!(reopened.search("webview").unwrap().total, 1);
        assert_eq!(reopened.search("missing").unwrap().total, 0);
        assert!(reopened.remove("100002").unwrap());
        assert!(!reopened.remove("100002").unwrap());
        assert!(reopened.get("100002").unwrap().is_none());
    }

    #[test]
    fn invalid_favorites_are_rejected() {
        let temp = TempDir::new().unwrap();
        let service = service(&temp);
        let mut invalid = input();
        invalid.catalog_id = "../escape".into();

        let error = service.add(invalid).unwrap_err();
        let empty_query = service.search(&"x".repeat(51)).unwrap_err();

        assert!(matches!(error, CoreError::InvalidId(_)));
        assert!(matches!(empty_query, CoreError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn offline_chapter_tracks_local_file_availability() {
        let temp = TempDir::new().unwrap();
        let downloads = DownloadService::new(
            temp.path().join("poc.sqlite"),
            temp.path().join("downloads"),
            MockReaderTransport::default(),
        );
        downloads
            .create_or_retry("100002-chapter-001")
            .await
            .unwrap();
        downloads
            .download("100002-chapter-001", || false, |_| {})
            .await
            .unwrap();
        let service = service(&temp);
        service.add(input()).unwrap();

        assert_eq!(
            service.get("100002").unwrap().unwrap().offline_chapter_id,
            Some("100002-chapter-001".into())
        );
        std::fs::remove_file(
            temp.path()
                .join("downloads/100002/100002-chapter-001/0001.svg"),
        )
        .unwrap();
        assert_eq!(
            service.get("100002").unwrap().unwrap().offline_chapter_id,
            None
        );
    }
}
