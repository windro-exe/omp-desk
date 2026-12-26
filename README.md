# omp desk

A desktop and phone app for [omp](https://github.com/can1357/oh-my-pi), the coding agent. It speaks omp's own RPC protocol, so sessions, settings, logins and themes are the ones you already have.

- Conversations with tool cards, diffs, subagents, todos, the advisor and vibe mode
- A map of all sessions, two conversations side by side, a side panel with changes, files and history
- Settings, providers, usage limits, themes, plugins and skills
- The same app on your phone, connected to your computer

## Install

You need omp itself on the computer. Then take a file from [Releases](../../releases/latest):

| File | For |
| --- | --- |
| `omp-desk-setup.exe` | Windows, with an installer |
| `omp-desk-portable.exe` | Windows, one file to start |
| `omp-desk.apk` | Android 8 and later |

The files for Windows are not signed, so Windows may ask before it starts them.

## Phone

Click the phone icon, switch on phone access, and scan the code with the Android app. On the same Wi-Fi that is all. To connect from anywhere, lead a tunnel to `http://localhost:4816` and enter its address in the same window.

**Whoever has the code can run commands on your computer.** Every message is encrypted with a key that is part of the code. "Unpair all" makes the old code useless.

## Build

Needs Node 24 and Rust.

```sh
npm ci
npm test
npm run app    # start it while working on it
npm run dist   # the Windows files, in src-tauri/target/release
npm run apk -- <Android SDK>   # needs a JDK; makes omp-desk.apk, signed with android/omp-desk.jks
```

| Folder | What |
| --- | --- |
| `src` | the interface, in Solid |
| `src-tauri` | the host: omp processes, session files, git, the phone connection |
| `android` | the Android app around the same interface |
| `native` | the same desktop app in pure Rust, without a web view. Not finished |

A plugin can add switches, buttons and panels: see [docs/plugins.md](docs/plugins.md).

## Release

Raise `version` in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then push a tag such as `v0.2.0`. GitHub builds the Windows files. Add the APK with `gh release upload v0.2.0 omp-desk.apk`.
