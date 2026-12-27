//! What the host needs from the window it lives in. The Rust app has a file of its own by this name.
use tauri::Manager;
use tauri_plugin_notification::NotificationExt;

pub struct App(pub tauri::AppHandle);
pub struct Asset {
    pub mime: String,
    pub csp: String,
    pub bytes: Vec<u8>,
}
impl App {
    pub fn listen(&self) -> std::net::IpAddr {
        std::net::Ipv4Addr::UNSPECIFIED.into()
    }
    pub fn focused(&self) -> bool {
        self.0.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false)
    }
    pub fn looking(&self, _tab: &str) -> bool {
        self.focused()
    }
    pub fn idle(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
    pub fn notify(&self, a: &crate::host::Alert, _tab: &str, _answer: impl Fn(String) + Send + 'static) {
        let _ = self.0.notification().builder().title(&a.title).body(&a.body).show();
    }
    pub fn hold(&self, _omp: &tokio::process::Child) {}
    #[allow(dead_code)]
    pub fn cut(&self) {}
    /// The page a phone's browser asks for.
    pub fn asset(&self, path: &str) -> Option<Asset> {
        self.0.asset_resolver().get(path.into()).map(|a| Asset { mime: a.mime_type, csp: a.csp_header.unwrap_or_default(), bytes: a.bytes })
    }
}
pub fn browse(url: &str) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}
/// Opens a file or folder in the program chosen for it.
pub fn show(path: &std::path::Path) -> Result<(), String> {
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())
}
/// Shows a file in its folder.
pub fn point_at(path: &std::path::Path) -> Result<(), String> {
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|e| e.to_string())
}
