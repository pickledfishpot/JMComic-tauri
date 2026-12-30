mod catalog;
mod downloads;
mod error;
mod favorites;
mod offline;
mod poc;
mod progress;
mod reader;
mod session;
mod transport;

use serde::Serialize;
use tauri::Manager;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
struct RuntimeInfo {
    product_name: &'static str,
    version: &'static str,
    platform: &'static str,
    desktop: bool,
}

fn force_mobile_layout() -> bool {
    cfg!(debug_assertions)
        && std::env::var("JMCOMIC_FORCE_MOBILE_LAYOUT")
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
}

#[tauri::command]
fn runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        product_name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        desktop: cfg!(desktop) && !force_mobile_layout(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }))
            .plugin(tauri_plugin_window_state::Builder::default().build());
    }

    builder
        .setup(poc::setup)
        .register_uri_scheme_protocol("jmimg", poc::image_protocol)
        .invoke_handler(tauri::generate_handler![
            runtime_info,
            poc::refresh_catalog,
            poc::poc_snapshot,
            poc::start_download,
            poc::cancel_download,
            session::session_snapshot,
            session::login,
            session::logout,
            catalog::catalog_search,
            catalog::catalog_detail,
            catalog::load_catalog_cover,
            reader::reader_chapter,
            reader::reader_prefetch_plan,
            reader::prefetch_reader_image,
            reader::load_reader_image,
            reader::reader_cache_usage,
            reader::clear_reader_cache,
            downloads::chapter_downloads,
            downloads::download_chapter,
            downloads::cancel_chapter_download,
            downloads::pause_chapter_download,
            downloads::resume_chapter_download,
            downloads::delete_chapter_download,
            offline::offline_search,
            offline::offline_chapter,
            progress::reading_progress,
            progress::save_reading_progress,
            progress::recent_reading,
            favorites::favorite_add,
            favorites::favorite_remove,
            favorites::favorite_get,
            favorites::favorite_search,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_info_uses_crate_metadata() {
        let info = runtime_info();

        assert_eq!(info.product_name, "jmcomic-tauri");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.platform, std::env::consts::OS);
        assert!(info.desktop);
    }
}
