# omp desk

A desktop and phone app for [omp](https://github.com/can1357/oh-my-pi), the coding agent. It speaks omp's own RPC protocol, so sessions, settings, logins and themes are the ones you already have.

- Conversations with tool cards, diffs, subagents, todos, the advisor and vibe mode
- A map of all sessions, two conversations side by side, a side panel with changes, files and history
- Settings, providers, usage limits, themes, plugins and skills
- The same app on your phone, connected to your computer

## Install

Take a file from [Releases](../../releases/latest):

| File | For |
| --- | --- |
| `omp-desk.exe` | Windows, one file that sets itself up |
| `omp-desk.apk` | Android 8 and later |

Open `omp-desk.exe` and it goes into your own folder, without an administrator. If omp itself is missing, the first steps get it with [omp's own installer](https://omp.sh), help you sign in to a provider, and connect your phone. It also runs from where it is, if you would rather not install it. Removing it from the settings of Windows takes only the app; omp, your sessions and your settings stay.

The file is not signed for Windows, so Windows may ask before it starts it.

From then on both apps update themselves: Settings, Updates. They look at GitHub about every five minutes and only take what carries the owner's signature. On the phone most updates need no installation; when the app itself changes, Android asks you first.

## Phone

Click the phone icon, switch on phone access, and scan the code with the Android app. On the same Wi-Fi that is all. To connect from anywhere, lead a tunnel to `http://localhost:4816` and enter its address in the same window. For notifications while the app is closed, switch them on in the phone under Settings, Notifications.

**Whoever has the code can run commands on your computer.** Every message is encrypted with a key that is part of the code. "Unpair all" makes the old code useless.

## On a server

`omp-desk-server` runs omp on a Linux server or VPS without a screen and is controlled with commands: `start`, `stop`, `status`, `pair`, `phones`, `logs`, `update`, `service install`. The phone app or a browser connects to it. See [the guide](docs/server.md).

## When something breaks

Settings, Logs shows what happened: starts and ends, sessions, phones, updates, errors, and the place in the program where a crash happened. "Copy report" takes it along. Look through it before you post it: it names your folders, though never your messages, the contents of files, or keys. The file is `desk-log/desk.log` in omp's agent folder, usually `~/.omp/agent`.

## Build

Needs Node 24 and Rust.

```sh
npm ci
npm test
npx vite build                                  # the page for phones, which the app for Windows carries
cargo run --manifest-path native/Cargo.toml     # the app for Windows
npm run apk -- <Android SDK>   # needs a JDK; makes omp-desk.apk, signed with android/omp-desk.jks
```

| Folder | What |
| --- | --- |
| `native` | the app for Windows, in pure Rust |
| `server` | the server for Linux, without a screen |
| `src` | the interface on the phone, in Solid |
| `android` | the Android app around it |
| `src-tauri/src` | the host both share: omp processes, session files, git, the phone connection. The rest of `src-tauri` is the earlier desktop app |

A plugin can add switches, buttons and panels: see [docs/plugins.md](docs/plugins.md).

## Release

1. Raise `version` in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `native/Cargo.toml` and `server/Cargo.toml`, and write what is new into `CHANGES.md`.
2. When `android/src` changed in a way the page depends on, raise `SHELL` in `Update.java`: phones with an older app then get the whole app instead of only the page.
3. Commit and push. Build the programs with `gh workflow run build.yml` and fetch them with `gh run download <run> -D <folder>`.
4. `npm run release -- <Android SDK> <folder> --publish`

The script signs with `android/omp-desk.jks`, which is not in this repository. Without that file no installed app takes an update any more, so keep a copy of it.
