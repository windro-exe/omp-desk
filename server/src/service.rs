//! The server as a service of systemd: for the whole computer when root puts it in, for one user otherwise.
use crate::{Out, ask, text};
use serde_json::json;
use std::{net::IpAddr, path::PathBuf, process::Command};

const NAME: &str = "omp-desk-server.service";

fn root() -> bool {
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: a plain call that cannot fail.
    unsafe { geteuid() == 0 }
}
fn unit() -> PathBuf {
    if root() {
        return PathBuf::from("/etc/systemd/system").join(NAME);
    }
    std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| std::env::home_dir().unwrap_or_default().join(".config"), PathBuf::from).join("systemd/user").join(NAME)
}
pub fn there() -> bool {
    unit().is_file()
}
fn systemctl(args: &[&str]) -> Out {
    let mut c = Command::new("systemctl");
    if !root() {
        c.arg("--user");
    }
    let out = c.args(args).output().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "This computer has no systemd. Use `omp-desk-server start`, or run `omp-desk-server run` from what starts things here.".into() } else { text(e) })?;
    if out.status.success() { Ok(()) } else { Err(format!("systemctl {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())) }
}
pub fn start() -> Out {
    systemctl(&["start", NAME])
}

/// A word as systemd reads it: in quotes, with its own signs written twice.
fn word(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}
fn written(program: &str, listen: IpAddr, env: &[(&str, String)], root: bool) -> String {
    // In `Environment=` a dollar sign is only a sign.
    let env: String = env.iter().map(|(k, v)| format!("Environment={}\n", word(&format!("{k}={v}")).replace("$$", "$"))).collect();
    // Only the server hears that it should end: it cuts omp off itself, so that its work can go on later.
    format!("[Unit]\nDescription=omp desk server\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nExecStart={} run --listen {listen}\n{env}Restart=on-failure\nRestartSec=5\nKillMode=mixed\n\n[Install]\nWantedBy={}\n", word(program), if root { "multi-user.target" } else { "default.target" })
}
pub fn install(listen: IpAddr) -> Out {
    let me = std::env::current_exe().map_err(text)?;
    // omp and what it runs are looked for where you find them yourself.
    let env: Vec<(&str, String)> = ["PATH", "HOME", "PI_CODING_AGENT_DIR"].into_iter().filter_map(|k| Some((k, std::env::var(k).ok()?))).collect();
    systemctl(&["--version"])?;
    if !there() && crate::try_ask(json!({ "op": "about" })).is_some() {
        return Err("The server runs already. Stop it first: omp-desk-server stop".into());
    }
    let to = unit();
    std::fs::create_dir_all(to.parent().expect("a folder")).and_then(|()| std::fs::write(&to, written(&me.to_string_lossy(), listen, &env, root()))).map_err(|e| format!("{}: {e}", to.display()))?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", NAME])?;
    systemctl(&["restart", NAME])?;
    if !crate::until(true, 15) {
        return Err(format!("It did not start. {}", crate::last_words()));
    }
    println!("Installed. It runs now, and starts with this computer.");
    if !root() {
        // Without this, the services of a user end when they log out.
        let user = std::env::var("USER").unwrap_or("<you>".into());
        let stays = PathBuf::from("/var/lib/systemd/linger").join(&user).exists() || Command::new("loginctl").arg("enable-linger").output().is_ok_and(|o| o.status.success());
        if !stays {
            println!("It will end when you log out, until an administrator runs: sudo loginctl enable-linger {user}");
        }
    }
    println!("A service does not see the keys you set in your shell, such as ANTHROPIC_API_KEY. Sign in to providers in omp itself.\nLet your phone or a browser in with: omp-desk-server pair");
    Ok(())
}
pub fn remove() -> Out {
    if !there() {
        return Err("It is not installed as a service.".into());
    }
    let _ = ask(json!({ "op": "stop" }));
    systemctl(&["disable", "--now", NAME])?;
    std::fs::remove_file(unit()).map_err(text)?;
    systemctl(&["daemon-reload"])?;
    println!("Removed. omp, your sessions and your settings stay.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_path_stays_one_word() {
        let t = written("/opt/my apps/100%/omp", [127, 0, 0, 1].into(), &[("PATH", "/a b:/c$d".into())], true);
        assert!(t.contains("ExecStart=\"/opt/my apps/100%%/omp\" run --listen 127.0.0.1\n"), "{t}");
        assert!(t.contains("Environment=\"PATH=/a b:/c$d\"\n") && t.contains("WantedBy=multi-user.target"), "{t}");
    }
}
