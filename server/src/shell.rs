//! What the host needs from the window it lives in. Here there is none: nobody looks, so a phone is told right away.
pub use crate::page::Asset;
use std::{net::IpAddr, path::Path, time::Duration};

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

#[derive(Clone)]
pub struct App {
    pub listen: IpAddr,
}
/// Every process this one has started and that still runs.
pub fn children() -> Vec<i32> {
    let me = std::process::id().to_string();
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|d| {
        let pid = d.file_name().to_str()?.parse().ok()?;
        let stat = std::fs::read_to_string(d.path().join("stat")).ok()?;
        // Behind the name, which may hold anything: what it is doing, and who started it.
        let mut more = stat.rsplit_once(") ")?.1.split(' ');
        (more.next()? != "Z" && more.next()? == me).then_some(pid)
    }).collect()
}
impl App {
    pub fn listen(&self) -> IpAddr {
        self.listen
    }
    pub fn hold(&self, _omp: &tokio::process::Child) {}
    /// Ends every omp at once, so that its work can go on later.
    pub fn cut(&self) {
        for pid in children() {
            // SAFETY: a plain call. The process is a child of this one, so its number is not used again before it is waited for.
            unsafe { kill(pid, 9) };
        }
    }
    pub fn focused(&self) -> bool {
        false
    }
    pub fn looking(&self, _tab: &str) -> bool {
        false
    }
    pub fn idle(&self) -> Duration {
        Duration::MAX
    }
    pub fn notify(&self, _a: &crate::host::Alert, _tab: &str, _answer: impl Fn(String) + Send + 'static) {}
    pub fn asset(&self, path: &str) -> Option<Asset> {
        crate::page::asset(path)
    }
}
fn nowhere() -> Result<(), String> {
    Err("A server has no screen to open this on".into())
}
pub fn browse(_url: &str) -> Result<(), String> {
    nowhere()
}
pub fn show(_path: &Path) -> Result<(), String> {
    nowhere()
}
pub fn point_at(_path: &Path) -> Result<(), String> {
    nowhere()
}
