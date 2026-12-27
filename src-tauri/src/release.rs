//! The project's releases: what the owner's key signed, and only a newer version. A new program is tried before it is used.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FROM: &str = "https://github.com/windro-exe/omp-desk/releases/";
/// The owner's public key, as Windows takes it: six numbers of four bytes, then the exponent and the modulus.
const KEY: &[u8] = include_bytes!("../../native/assets/update.key");

pub fn newer(a: &str, b: &str) -> bool {
    let n = |v: &str| v.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>().filter(|v| v.len() == 3);
    n(a).zip(n(b)).is_some_and(|(a, b)| a > b)
}

/// Where releases are. Test builds can be sent to a computer of their own.
fn from() -> String {
    #[cfg(debug_assertions)]
    if let Ok(at) = std::env::var("OMP_DESK_FROM") {
        return at;
    }
    FROM.into()
}
/// The system brings a program that fetches; it knows the system's certificates and proxies.
pub fn curl() -> Command {
    #[cfg(windows)]
    let mut c = Command::new(std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\curl.exe"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    #[cfg(not(windows))]
    let mut c = Command::new("curl");
    let web = if from().starts_with("https:") { "=https" } else { "=http" };
    // No settings of the user's own, which could turn the checks off.
    c.args(["-q", "-fsSL", "--proto", web, "--proto-redir", web, "--connect-timeout", "15", "-A", "omp-desk"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
fn no_curl(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound { "This needs the program curl, which is not installed here.".into() } else { e.to_string() }
}
fn why(code: Option<i32>) -> String {
    match code {
        Some(22) => "There is no release to update to yet.".into(),
        Some(5..=7 | 28 | 35) => "GitHub cannot be reached right now.".into(),
        c => format!("The download stopped (curl {}).", c.unwrap_or(-1)),
    }
}

#[cfg(windows)]
fn signed(text: &[u8], sig: &[u8]) -> bool {
    use windows_sys::Win32::Security::Cryptography::*;
    let sum = Sha256::digest(text);
    let pad = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    let mut key = std::ptr::null_mut();
    // SAFETY: every pointer goes with its own length and outlives its call; the key is given back.
    unsafe {
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, std::ptr::null_mut(), BCRYPT_RSAPUBLIC_BLOB, &mut key, KEY.as_ptr(), KEY.len() as u32, 0) != 0 {
            return false;
        }
        let ok = BCryptVerifySignature(key, &pad as *const _ as _, sum.as_ptr(), 32, sig.as_ptr(), sig.len() as u32, BCRYPT_PAD_PKCS1) == 0;
        BCryptDestroyKey(key);
        ok
    }
}
#[cfg(not(windows))]
fn signed(text: &[u8], sig: &[u8]) -> bool {
    use rsa::{BigUint, Pkcs1v15Sign, RsaPublicKey};
    let (e, n) = KEY[24..].split_at(u32::from_le_bytes(KEY[8..12].try_into().expect("four bytes")) as usize);
    RsaPublicKey::new(BigUint::from_bytes_be(n), BigUint::from_bytes_be(e)).is_ok_and(|key| key.verify(Pkcs1v15Sign::new::<Sha256>(), &Sha256::digest(text), sig).is_ok())
}
/// What a release says about itself, once its signature holds.
fn checked(note: &[u8]) -> Result<Value, String> {
    use base64::Engine;
    let v: Value = serde_json::from_slice(note).map_err(|_| "The release has no note about updates.")?;
    let text = v["signed"].as_str().unwrap_or_default();
    let sig = base64::engine::general_purpose::STANDARD.decode(v["sig"].as_str().unwrap_or_default()).unwrap_or_default();
    if !signed(text.as_bytes(), &sig) {
        return Err("This update is not signed by omp desk. It was not used.".into());
    }
    serde_json::from_str(text).map_err(|e| e.to_string())
}
pub fn check() -> Result<Value, String> {
    let out = curl().args(["--max-time", "40", "--max-filesize", "262144"]).arg(format!("{}latest/download/update.json", from())).output().map_err(no_curl)?;
    if !out.status.success() {
        return Err(why(out.status.code()));
    }
    checked(&out.stdout)
}

/// Fetches the program `name` of a newer release to `to`, and tries it there. `done` hears how much has come.
pub fn get(news: &Value, name: &str, to: &Path, done: impl Fn(u64)) -> Result<(), String> {
    let v = news["v"].as_str().filter(|v| newer(v, VERSION)).ok_or("You already have the newest version.")?;
    let file = &news["files"][name];
    let (size, sum) = file[0].as_u64().zip(file[1].as_str()).ok_or("This release has no program for this computer.")?;
    let _ = std::fs::remove_file(to);
    let mut c = curl().args(["--max-filesize", &size.to_string(), "--speed-limit", "200", "--speed-time", "40", "-o"]).arg(to).arg(format!("{}download/v{v}/{name}", from())).spawn().map_err(no_curl)?;
    let ended = loop {
        done(std::fs::metadata(to).map_or(0, |m| m.len()));
        if let Some(s) = c.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        std::thread::sleep(Duration::from_millis(60));
    };
    let tried = if ended.success() { fits(to, size, sum, v) } else { Err(if ended.code() == Some(23) { "The new version cannot be saved beside this one. Is its folder read-only?".into() } else { why(ended.code()) }) };
    if tried.is_err() {
        let _ = std::fs::remove_file(to);
    }
    tried
}
/// It is what was signed, and it runs on this computer.
fn fits(file: &Path, size: u64, sum: &str, v: &str) -> Result<(), String> {
    let all = std::fs::read(file).map_err(|e| e.to_string())?;
    let is: String = Sha256::digest(&all).iter().map(|b| format!("{b:02x}")).collect();
    if all.len() as u64 != size || is != sum {
        return Err("The download is damaged. Try again.".into());
    }
    #[cfg(unix)]
    std::fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())?;
    let mut c = Command::new(file);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let said = c.arg("--version").stdin(Stdio::null()).output().map_err(|e| format!("The new version does not start here: {e}"))?;
    if String::from_utf8_lossy(&said.stdout).trim() != v { Err("The new version does not start here.".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_newer_and_only_ours() {
        assert!(newer("0.2.0", "0.1.9") && newer("0.10.0", "0.9.9") && !newer("0.2.0", "0.2.0") && !newer("0.1.0", "0.2.0") && !newer("../x", "0.1.0") && !newer("9.0", "0.1.0"));
        let good = include_bytes!("../../native/assets/update-test.json");
        assert_eq!(checked(good).unwrap()["v"], "0.0.1");
        let bad = String::from_utf8_lossy(good).replace("0.0.1", "9.0.1");
        assert!(checked(bad.as_bytes()).unwrap_err().contains("not signed"));
        assert!(checked(b"{}").is_err());
    }
    #[test]
    fn a_damaged_download_is_refused() {
        let f = std::env::temp_dir().join(format!("omp-update-{}", std::process::id()));
        std::fs::write(&f, b"abc").unwrap();
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(fits(&f, 3, &sum.replace('b', "c"), "0.0.1").unwrap_err().contains("damaged"));
        assert!(fits(&f, 4, sum, "0.0.1").unwrap_err().contains("damaged"));
        // The right file, but nothing that runs.
        assert!(!fits(&f, 3, sum, "0.0.1").unwrap_err().contains("damaged"));
        std::fs::remove_file(f).unwrap();
    }
}
