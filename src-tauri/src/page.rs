//! The page a phone's browser asks for: the same one the phone app shows.
use include_dir::{Dir, include_dir};

static PAGE: Dir = include_dir!("$CARGO_MANIFEST_DIR/../dist");
const CSP: &str = include_str!("../../public/csp.txt");

pub struct Asset {
    pub mime: String,
    pub csp: String,
    pub bytes: Vec<u8>,
}
pub fn asset(path: &str) -> Option<Asset> {
    let file = PAGE.get_file(path.trim_start_matches('/'))?;
    let mime = match path.rsplit('.').next()? {
        "html" => "text/html",
        "js" => "text/javascript",
        "css" => "text/css",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    };
    Some(Asset { mime: mime.into(), csp: CSP.into(), bytes: file.contents().to_vec() })
}
