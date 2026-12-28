# omp desk: working guide

A window and a phone app for omp. Both drive the real omp with `omp --mode rpc-ui`. omp itself is never changed.
If `handoff/HANDOFF.md` exists (the owner's private copy, not in git), read it before the first change: history, past bugs, mistakes, the owner's taste.
`PLAN.md` and `native/PROGRESS.md` are old. `CHANGES.md`, `README.md` and `docs/` are current.

## Two apps, one feature

| Part | What it is |
| --- | --- |
| `native/` | The PC app: Rust, egui. The only PC app. |
| `src/` | The page inside the Android app, also served to browsers: SolidJS, TypeScript. |
| `src-tauri/src/` | The host: starts omp, sessions, files, phone link, plugins, logs. `native/` and `server/` include these files by path. Its own Tauri window is no longer shipped, but GitHub still compiles and tests it. |
| `server/` | The host without a window, for Linux. |
| `android/` | The Java shell round the page: notifications, downloads, updates. |

A visible feature is made twice: in `native/src` and in `src`. Say so when one side is left out on purpose.

| Rust | Page | What |
| --- | --- | --- |
| `convo.rs` | `convo.ts` | omp's events turned into a conversation |
| `desk.rs` | `store.ts` | state, and the way to host and omp (`Hand::with` for work in the background) |
| `views.rs` | `views.ts` | omp's commands as views; both read `src/views.json` |
| `prefs.rs` | `prefs.ts` | choices that are kept |
| `chat.rs`, `card.rs`, `composer.rs` | `Transcript.tsx`, `tools.tsx`, `Composer.tsx` | the chat |
| `side.rs`, `bench.rs`, `pages.rs`, `plugs.rs` | `Sidebar.tsx`, `Drawer.tsx`, `Overlays.tsx`, `Plugins.tsx` | list, side panel, windows, plugins |

`src-tauri/src/desk.ts` and `agents.ts` are extensions the host gives to omp.

## Check a change

```
node node_modules/typescript/bin/tsc --noEmit
node --test test/*.test.ts
cd native && cargo test        # CARGO_BUILD_JOBS=2 on a laptop
```

- GitHub's Check runs all of it, Linux too, on a push to `main` or `next`. Something that passes on Windows can fail on Linux (paths, quoting).
- The exe holds the page (`dist/`). After `npx vite build`, touch `src-tauri/src/page.rs`, or the old page stays inside.
- Tests passing is not enough for anything visible. Look at pictures: PC at a small window and at 150% scaling, phone at 390 px, long names, empty lists, omp at work.
- `handoff/test/try.mjs`, if it is there, runs the PC app or the phone page with a stand-in model and a profile of its own.
- Every test run of the app needs its own `PI_CODING_AGENT_DIR`, `USERPROFILE`, `OMP_DESK_PLACES` and `OMP_DESK_PORT`. Without `OMP_DESK_PLACES` it can replace the installed app.
- After a new icon in `src/ui.tsx`: `node native/icons.mjs`. After a change to the settings list: `node native/settings.mjs`.

## Traps

- A host request must not have an argument called `id` or `op`; they overwrite the request's own.
- `repaint_after` under 1/60 s makes egui spin a whole core. Measure CPU at rest after changing any animation.
- omp reads plugins, skills and rules only when it starts. Sessions at work, waiting for an answer or in a mode must not be restarted.
- A conversation can be several session files (going back, copies). Deleting one means all its versions.
- omp's text formats differ from what its docs suggest. Read its source or record a real message before you parse one.
- Commands that upload (`/share`) must never run just because a window opened.
- `SHELL` in `Update.java` goes up only when the page needs new Java. Then every phone must install the APK by hand.

## Rules

- This repository is public. No keys, addresses, names, home paths or private notes in files, commits or releases. Look through the diff before each commit.
- `android/omp-desk.jks` signs every update. Never commit it, print it, replace it or put it on GitHub. Without it no installed app updates any more.
- The pairing key in `desk.json` lets its holder run commands on the computer. Never print or log it.
- Do not weaken: approvals never take focus or grant themselves; phones cannot open programs or terminals, read saved secrets or change agents (`permitted` in `host.rs`); HTML from a model is cleaned; updates need a valid signature and a higher version.
- Never test with the owner's own omp profile, sessions or installed app.
- Publish only after the owner says yes to that version. One yes is for one release.

## Release

1. Same version in `package.json`, `package-lock.json` (twice), `src-tauri/tauri.conf.json`, and `Cargo.toml` plus `Cargo.lock` of `native`, `src-tauri` and `server`. Write the news in `CHANGES.md` for users; the apps show that list.
2. Commit. `git push origin main:next`, then `gh workflow run build.yml --ref next`. Wait until Check and Build have both passed.
3. `gh run download <build run> -D <folder>`, then check `<folder>/windows/omp-desk-native.exe --version`.
4. `git push origin main`. With the tree exactly at the built commit: `npm run release -- <Android SDK> <folder>`.
5. Read `release/notes.md`. Then `gh release create v<version> --target main --title "omp desk <version>" --notes-file release/notes.md` with the six files: `update.json`, `web.zip`, `omp-desk.exe`, `omp-desk.apk` and both `omp-desk-server-linux-*`.
6. Download them again and compare with `cmp`. Check that `releases/latest/download/update.json` names the new version. Delete `next`.

Apps look for updates about every five minutes, so a bad release reaches everyone fast. A version number that is too high cannot be taken back.
