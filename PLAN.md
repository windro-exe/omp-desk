# omp desk: plan

A native front end for omp, on desktop and phone. Not a terminal wrapper: it speaks omp's RPC protocol
(`omp --mode rpc-ui`, protocol 2) and draws every event itself.

## Shape

```
 desktop window ─┐                          ┌─ omp --mode rpc-ui  (one per open session)
                 ├─ encrypted WebSocket ─ host (Rust) ─ session files, git, omp config
 phone ──────────┘                          └─ ~/.omp
```

- **One interface, two layouts.** Desktop and phone load the same build, so the phone cannot fall behind.
- **The host owns the processes.** A session keeps running when a window or phone disconnects.
- **omp stays the only source of truth.** Same sessions, settings, logins and themes as the TUI.
- **Light.** System WebView, no Electron, no bundled omp.

## Security

- The key holder can run commands on this PC. Phone access is therefore off until switched on.
- Every message is sealed (XSalsa20-Poly1305) with a per-connection key; the pairing key is never sent.
- The phone's *browser* route loads the page over plain HTTP. Use it only on a network you trust, or Tailscale.

## Look

- Neutral grey surfaces and text; blue is only the accent. `src/theme.ts` holds this theme (`GREY`); every omp theme still works.
- The signature is halftone dots (`src/world.ts`): the π, session emblems, the effort dial, progress. Dots never sit under text.
- One stylesheet, `src/style.css`; sizes, weights, corners and spacing come from one scale. Text keeps 4.5:1 in every theme.

## Features

### Conversation
- [x] Streaming markdown, highlighted code, thinking blocks, images
- [x] Tool cards: bash, read, edit/write diffs, grep, glob, eval, task, todo, web search, wait, generic + MCP
- [x] Instant open of saved sessions, older messages on demand
- [x] Retry, compaction, fallback, rule-injection, advisor and notice rows
- [x] Rewind on a timeline; two conversations side by side; map of all sessions; approve from the session list

### Composer
- [x] Message box with model, effort dial, context ring, and a + menu for images, files, commands and modes
- [x] `/` commands, `@` files, `!` shell, word prediction, prompt history, drafts, image paste and drop
- [x] Steer, follow-up, queue chips, stop, stop-and-restore
- [ ] Dictation when omp offers it (built, not tested: needs a microphone and a speech model)

### Control
- [x] Tool approvals, plan approval, ask dialogs, forms, extension dialogs
- [x] Model picker with thinking levels and roles; fast, slow, plan, advisor, goal, loop
- [x] Session tree: branch, fork, jump, label
- [x] Subagents: live progress, transcript, steer, cancel
- [x] Todos, changes (git diff), files, side questions, context and cost, usage limits
- [ ] Provider sign in and out (list tested; signing in not tested, it needs a real account)

### Customisation
- [x] omp's 100 themes, the user's own omp themes, accent, fonts, size, density, motion (on, off, or like the system)
- [x] Every omp setting, searchable
- [x] Rebindable shortcuts, command palette

### Plugins
- [x] Installed: on/off, feature switches, every setting type, update, remove; what each plugin adds (skills, commands, agents, servers)
- [x] Browse marketplaces and install; install from a package, GitHub or a folder; add, refresh and remove marketplaces; health check
- [x] A plugin's commands, questions, status and widgets inside a session
- [x] Saved secrets are never sent to the interface

### Phone
- [x] Same features, touch layout, pairing by QR
- [ ] Android app (needs the Android SDK; until then the phone uses the browser)

## Build

```
npm install
npm test
npx tauri build --no-bundle
```

## Left out
Deleting or archiving sessions from the sidebar, Mermaid drawings, live voice calls, an embedded terminal emulator, a file editor. Vibe mode: omp offers it only in its terminal, not over RPC.
