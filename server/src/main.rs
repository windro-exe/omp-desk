//! omp desk on a computer without a screen: runs omp there, and lets the phone app or a browser in. Everything it can
//! do is a command, which asks the running server over a socket that only this user can open.
#[path = "../../src-tauri/src/agents.rs"]
mod agents;
#[path = "../../src-tauri/src/host.rs"]
#[allow(dead_code)]
mod host;
#[path = "../../src-tauri/src/link.rs"]
mod link;
#[path = "../../src-tauri/src/log.rs"]
mod log;
#[path = "../../src-tauri/src/notes.rs"]
mod notes;
#[path = "../../src-tauri/src/open.rs"]
mod open;
#[path = "../../src-tauri/src/page.rs"]
mod page;
#[path = "../../src-tauri/src/plugins.rs"]
mod plugins;
#[path = "../../src-tauri/src/release.rs"]
mod release;
mod service;
#[path = "../../src-tauri/src/services.rs"]
mod services;
#[path = "../../src-tauri/src/sessions.rs"]
#[allow(dead_code)]
mod sessions;
mod shell;
#[path = "../../src-tauri/src/shop.rs"]
mod shop;

use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::IpAddr,
    os::unix::{fs::DirBuilderExt, net::UnixStream, process::CommandExt},
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
    time::Duration,
};
use tokio::{
    io::AsyncBufReadExt,
    signal::unix::{SignalKind, signal},
    sync::mpsc,
};

const HELP: &str = "omp desk server: runs omp on this computer, for your phone or a browser.

  start [--listen <ip>]   run in the background
  stop                    end it, and every session with it
  restart                 end it and start it again; omp goes on with its work
  run [--listen <ip>]     run right here, for Docker or to see what happens
  status                  whether it runs, and what it does

  pair                    the link and the code that let a phone or a browser in
  address <url>|off       the HTTPS address that leads here from outside
  phones                  who was let in
  forget <name|number>    lets one of them in no more

  logs [-f]               what happened; -f stays and shows what comes
  update                  fetch the newest version and go on with it
  service install [--listen <ip>]
                          start it with this computer, by systemd
  service remove

It listens on 127.0.0.1 alone unless you name another address, such as --listen 0.0.0.0.
Whoever has the link of `pair` can run commands on this computer.";

type Out<T = ()> = Result<T, String>;

fn text(e: impl ToString) -> String {
    e.to_string()
}
fn folder() -> PathBuf {
    sessions::agent_dir().join("desk-server")
}
fn socket() -> PathBuf {
    folder().join("socket")
}

/// One question to the running server. Nothing when none runs.
fn try_ask(req: Value) -> Option<Out<Value>> {
    let mut s = UnixStream::connect(socket()).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    let said = s.write_all(format!("{req}\n").as_bytes()).map_err(text).and_then(|()| {
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).map_err(text)?;
        serde_json::from_str::<Value>(&line).map_err(|_| "The server ended before it answered.".to_string())
    });
    Some(said.and_then(|v| v["error"].as_str().map_or_else(|| Ok(v["data"].clone()), |e| Err(e.into()))))
}
fn ask(req: Value) -> Out<Value> {
    try_ask(req).unwrap_or_else(|| Err("The server does not run. Start it with: omp-desk-server start".into()))
}

/// `--listen <ip>` behind a command; the server alone when it is not there.
fn listen(args: &[String]) -> Out<IpAddr> {
    match args {
        [] => Ok(IpAddr::from([127, 0, 0, 1])),
        [flag, ip] if flag == "--listen" => ip.parse().map_err(|_| format!("{ip} is not an IP address")),
        _ => Err(format!("I do not know what {} means here. See: omp-desk-server help", args.join(" "))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["--version" | "version"] => { println!("{}", release::VERSION); Ok(()) }
        ["run", ..] => listen(&args[1..]).and_then(run),
        ["start", ..] => listen(&args[1..]).and_then(start),
        ["stop"] => stop(),
        ["restart"] => restart(),
        ["status"] => return status(),
        ["pair"] => pair(),
        ["address", to] => address(to),
        ["phones"] => phones(),
        ["forget", ref who @ ..] if !who.is_empty() => forget(&who.join(" ")),
        ["logs"] => logs(false),
        ["logs", "-f"] => logs(true),
        ["update"] => update(),
        ["service", "install", ..] => listen(&args[2..]).and_then(service::install),
        ["service", "remove"] => service::remove(),
        [] | ["help" | "--help" | "-h"] => { println!("{HELP}"); Ok(()) }
        _ => Err(format!("I do not know the command {}. See: omp-desk-server help", words.join(" "))),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
    }
}

// ---- the server ----

enum End {
    /// You stopped it, and with it the sessions.
    Stop,
    /// The system ends it. What is at work goes on at the next start.
    Term,
    Restart,
}

fn run(listen: IpAddr) -> Out {
    if try_ask(json!({ "op": "about" })).is_some() {
        return Err("The server runs already. See: omp-desk-server status".into());
    }
    // An update puts another file in its place, so where this one lies is asked first.
    let me = std::env::current_exe().map_err(text)?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(crash) = log::start("omp desk server") {
        log::warn(format!("The run before this one crashed: {crash}"));
    }
    if host::omp_at().is_none() {
        log::warn("omp is not installed, or not in the PATH of the server");
        eprintln!("omp is not installed here, or not in PATH. Get it from https://omp.sh");
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(text)?;
    let end = rt.block_on(serve(listen)).inspect_err(|e| log::end(&format!("The server could not start: {}", log::plain(e))))?;
    drop(rt);
    if let End::Restart = end {
        log::end("The server starts anew");
        return Err(format!("Could not start {} again: {}", me.display(), Command::new(&me).args(args).exec()));
    }
    log::end(if let End::Stop = end { "The server was stopped" } else { "The server was ended by the system" });
    Ok(())
}

async fn serve(listen: IpAddr) -> Out<End> {
    let began = std::time::SystemTime::now();
    let host = host::Host::start(shell::App { listen }).await;
    let me = |op: Value| { let host = host.clone(); async move { host.answer(0, false, &op).await } };
    // The door for phones may be shut in the settings of the app with a window; a server is nothing without it.
    if me(json!({ "op": "remote" })).await?["on"] != true {
        me(json!({ "op": "remote", "on": true })).await?;
    }
    host.carry_on();

    // Nobody else may enter the folder, so nobody else reaches the socket.
    let _ = std::fs::remove_file(socket());
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder()).map_err(text)?;
    std::fs::set_permissions(folder(), std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(text)?;
    let door = tokio::net::UnixListener::bind(socket()).map_err(|e| format!("{}: {e}", socket().display()))?;
    let (tx, mut ends) = mpsc::channel(1);
    let inside = host.clone();
    tokio::spawn(async move {
        while let Ok((s, _)) = door.accept().await {
            let (host, tx) = (inside.clone(), tx.clone());
            tokio::spawn(async move {
                let (from, mut to) = s.into_split();
                let mut line = String::new();
                let _ = tokio::io::BufReader::new(from).read_line(&mut line).await;
                // `until` only knocks.
                if line.is_empty() {
                    return;
                }
                let req: Value = serde_json::from_str(&line).unwrap_or_default();
                let mut end = None;
                let r = match req["op"].as_str() {
                    Some("about") => Ok(json!({ "version": release::VERSION, "pid": std::process::id(), "listen": listen, "since": log::stamp(began) })),
                    Some("stop") => { end = Some(End::Stop); Ok(Value::Null) }
                    Some("restart") => { end = Some(End::Restart); Ok(Value::Null) }
                    _ => host.answer(0, false, &req).await,
                };
                let said = r.map_or_else(|e| json!({ "error": e }), |v| json!({ "data": v }));
                let _ = tokio::io::AsyncWriteExt::write_all(&mut to, format!("{said}\n").as_bytes()).await;
                if let Some(e) = end {
                    let _ = tx.send(e).await;
                }
            });
        }
    });
    println!("omp desk server {} runs, on {listen}. The link for your phone or a browser: omp-desk-server pair", release::VERSION);

    let (mut int, mut term, mut hup) = (signal(SignalKind::interrupt()).map_err(text)?, signal(SignalKind::terminate()).map_err(text)?, signal(SignalKind::hangup()).map_err(text)?);
    let end = tokio::select! {
        e = ends.recv() => e.unwrap_or(End::Term),
        _ = int.recv() => End::Stop,
        _ = term.recv() => End::Term,
        _ = hup.recv() => End::Term,
    };
    let _ = std::fs::remove_file(socket());
    if let End::Stop = end {
        let all = me(json!({ "op": "hello" })).await.unwrap_or_default();
        for t in all["tabs"].as_array().into_iter().flatten() {
            let _ = me(json!({ "op": "close", "tab": t["id"] })).await;
        }
        // Each omp saves its session on the way out.
        for _ in 0..50 {
            if shell::children().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        host.leave(false, None);
    } else {
        host.leave(true, None);
        // Time for the system to clear them away.
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Ok(end)
}

// ---- the commands ----

/// Waits for the server to be there, or gone.
fn until(there: bool, seconds: u64) -> bool {
    (0..seconds * 10).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        UnixStream::connect(socket()).is_ok() == there
    })
}
fn last_words() -> String {
    log::lines().pop().and_then(|l| l.splitn(3, ' ').nth(2).map(String::from)).unwrap_or_default()
}
fn start(listen: IpAddr) -> Out {
    if try_ask(json!({ "op": "about" })).is_some() {
        println!("It runs already.");
        return Ok(());
    }
    if service::there() {
        service::start()?;
    } else {
        let mut c = Command::new(std::env::current_exe().map_err(text)?);
        c.args(["run", "--listen", &listen.to_string()]).current_dir(std::env::home_dir().unwrap_or("/".into())).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        unsafe extern "C" {
            fn setsid() -> i32;
        }
        // SAFETY: a plain call. It leaves this terminal, so the server stays when the terminal closes.
        unsafe { c.pre_exec(|| { setsid(); Ok(()) }) };
        c.spawn().map_err(text)?;
    }
    if !until(true, 15) {
        return Err(format!("It did not start. {}", last_words()));
    }
    println!("Started. Let your phone or a browser in with: omp-desk-server pair");
    Ok(())
}
fn stop() -> Out {
    ask(json!({ "op": "stop" }))?;
    if !until(false, 5) {
        return Err("It does not end. See: omp-desk-server logs".into());
    }
    println!("Stopped.");
    Ok(())
}
fn restart() -> Out {
    let before = ask(json!({ "op": "about" }))?["since"].clone();
    ask(json!({ "op": "restart" }))?;
    for _ in 0..150 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(Ok(now)) = try_ask(json!({ "op": "about" })) && now["since"] != before {
            println!("Version {} runs.", now["version"].as_str().unwrap_or_default());
            return Ok(());
        }
    }
    Err(format!("It did not come back. {}", last_words()))
}
fn status() -> ExitCode {
    let Some(Ok(a)) = try_ask(json!({ "op": "about" })) else {
        println!("Stopped. Start it with: omp-desk-server start");
        return ExitCode::from(3);
    };
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let r = ask(json!({ "op": "remote" })).unwrap_or_default();
    let h = ask(json!({ "op": "hello" })).unwrap_or_default();
    let of = |v: &Value, f: &dyn Fn(&Value) -> bool| v.as_array().into_iter().flatten().filter(|x| f(x)).count();
    let row = |name: &str, what: String| println!("{name:<10}{what}");
    row("Runs", format!("version {}, since {}, process {}", s(&a["version"]), s(&a["since"]), a["pid"]));
    row("Listens", format!("{}, port {}", s(&a["listen"]), r["port"]));
    row("Address", r["address"].as_str().unwrap_or("none, see: omp-desk-server help").into());
    row("Phones", format!("{} known, {} here now", of(&r["phones"], &|_| true), of(&r["phones"], &|p| p["on"] == true || p["watch"] == true)));
    row("Sessions", format!("{} open, {} at work", of(&h["tabs"], &|t| t["service"] != true), of(&h["tabs"], &|t| t["busy"] == true)));
    row("omp", host::omp_at().map_or("not found. Get it from https://omp.sh".into(), |p| p.display().to_string()));
    row("Service", if service::there() { "starts with this computer" } else { "not installed" }.into());
    ExitCode::SUCCESS
}

/// A code to scan, two rows of it in each line of the terminal.
fn code(url: &str) -> String {
    let qr = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Low).expect("short text");
    let edge = 2;
    (-edge..qr.size() + edge).step_by(2).map(|y| {
        let row: String = (-edge..qr.size() + edge).map(|x| match (qr.get_module(x, y), qr.get_module(x, y + 1)) { (true, true) => '█', (true, false) => '▀', (false, true) => '▄', _ => ' ' }).collect();
        // Black on white, whatever the colours of the terminal are.
        format!("  \x1b[30;107m{row}\x1b[0m\n")
    }).collect()
}
fn pair() -> Out {
    let r = ask(json!({ "op": "remote" }))?;
    let links = r["links"].as_array().cloned().unwrap_or_default();
    let port = &r["port"];
    let url = |l: &Value| l["url"].as_str().unwrap_or_default().to_string();
    let by = |name: &str| links.iter().find(|l| l["name"] == name);
    if let Some(l) = by("Your address").or(by("Same Wi-Fi")).or(by("This address")) {
        println!("Scan this with the omp app, or open the link in a browser:\n\n{}\n  {}\n", code(&url(l)), url(l));
    }
    if by("Your address").is_none() && let Some(l) = by("On the server") {
        let local = url(l).replace(&format!("//127.0.0.1:{port}/"), "//localhost:4817/");
        println!("Only this computer itself reaches the server so far. To get in from yours, open a way through SSH there:\n\n  ssh -N -L 4817:127.0.0.1:{port} <user>@<this server>\n\nand while that runs, open in its browser:\n\n  {local}\n");
        println!("For a phone, lead an HTTPS address to http://127.0.0.1:{port}, with a tunnel or a web server, and tell it here:\n\n  omp-desk-server address https://desk.example.com\n");
    }
    println!("Whoever has this link can run commands on this computer.");
    Ok(())
}
fn address(to: &str) -> Out {
    let r = ask(json!({ "op": "remote", "address": if to == "off" { "" } else { to } }))?;
    println!("{}", r["address"].as_str().map_or("No address any more.".into(), |a| format!("The link now leads to {a}. See: omp-desk-server pair")));
    Ok(())
}
fn known() -> Out<Vec<Value>> {
    Ok(ask(json!({ "op": "remote" }))?["phones"].as_array().cloned().unwrap_or_default())
}
fn phones() -> Out {
    let all = known()?;
    if all.is_empty() {
        println!("Nobody yet. See: omp-desk-server pair");
    }
    for (i, p) in all.iter().enumerate() {
        let since = log::stamp(std::time::UNIX_EPOCH + Duration::from_millis(p["since"].as_u64().unwrap_or(0)));
        let how = if p["on"] == true { "here since" } else if p["watch"] == true { "waits for notifications, last open" } else { "last here" };
        println!("{:>3}  {:<28}{:<10}{how} {since}", i + 1, log::plain(p["name"].as_str().unwrap_or_default()), if p["app"] == true { "omp app" } else { "browser" });
    }
    Ok(())
}
/// The one of this name, or with this number in the list.
fn which<'a>(all: &'a [Value], who: &str) -> Out<&'a Value> {
    let named: Vec<&Value> = all.iter().filter(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(who))).collect();
    match named[..] {
        [one] => Ok(one),
        [] => who.parse::<usize>().ok().and_then(|n| all.get(n.checked_sub(1)?)).ok_or(format!("Nobody here is called {who}. See: omp-desk-server phones")),
        _ => Err(format!("{} are called {who}. Take its number from: omp-desk-server phones", named.len())),
    }
}
fn forget(who: &str) -> Out {
    let all = known()?;
    let one = which(&all, who)?;
    ask(json!({ "op": "forget", "phone": one["id"] }))?;
    println!("{} can no longer connect. The link of `pair` is a new one.", log::plain(one["name"].as_str().unwrap_or(who)));
    Ok(())
}
fn logs(stay: bool) -> Out {
    log::lines().iter().for_each(|l| println!("{l}"));
    let long = || std::fs::metadata(log::file()).map_or(0, |m| m.len());
    let mut at = long();
    while stay {
        std::thread::sleep(Duration::from_millis(400));
        let now = long();
        if now == at {
            continue;
        }
        // It began anew when it got too long.
        let from = if now < at { 0 } else { at };
        let all = std::fs::read(log::file()).map_err(text)?;
        print!("{}", String::from_utf8_lossy(all.get(from as usize..).unwrap_or_default()));
        at = all.len() as u64;
    }
    Ok(())
}
fn update() -> Out {
    let news = release::check()?;
    let v = news["v"].as_str().unwrap_or_default();
    if !release::newer(v, release::VERSION) {
        println!("You have the newest version, {}.", release::VERSION);
        return Ok(());
    }
    println!("Fetching version {v} …");
    let me = std::env::current_exe().map_err(text)?;
    let (new, old) = (me.with_extension("new"), me.with_extension("old"));
    release::get(&news, if cfg!(target_arch = "aarch64") { "omp-desk-server-linux-arm64" } else { "omp-desk-server-linux-x64" }, &new, |_| ())?;
    std::fs::copy(&me, &old).and_then(|_| std::fs::rename(&new, &me)).map_err(|e| format!("{}: {e}", me.display()))?;
    for n in news["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        println!("- {n}");
    }
    if try_ask(json!({ "op": "about" })).is_none() {
        println!("Version {v} is in place. The server does not run.");
        return Ok(());
    }
    restart().map_err(|e| format!("{e}\nThe version before is still here: {}", old.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_listens_to_itself_alone_unless_told() {
        let of = |a: &[&str]| listen(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(of(&[]).unwrap().is_loopback() && of(&["--listen", "0.0.0.0"]).unwrap().is_unspecified());
        assert!(of(&["--listen"]).is_err() && of(&["--listen", "all"]).is_err() && of(&["--lisen", "0.0.0.0"]).is_err());
    }
    #[test]
    fn the_right_one_is_forgotten() {
        let all = [json!({ "id": "a", "name": "Pixel 8" }), json!({ "id": "b", "name": "iPhone" }), json!({ "id": "c", "name": "iPhone" })];
        assert_eq!(which(&all, "pixel 8").unwrap()["id"], "a");
        assert_eq!(which(&all, "3").unwrap()["id"], "c");
        assert!(which(&all, "iPhone").is_err() && which(&all, "0").is_err() && which(&all, "4").is_err() && which(&all, "Pixel").is_err());
    }
}
