# omp desk on a server

`omp-desk-server` runs omp on a Linux computer without a screen, such as a VPS, and lets the omp app on your phone or a browser in. You control it with commands over SSH. It is one file and needs nothing else besides [omp](https://omp.sh) and, for updates, `curl`.

The omp desk app for Windows cannot connect to a server yet; use a browser there.

## Install

```sh
# x64; for ARM take omp-desk-server-linux-arm64
mkdir -p ~/.local/bin
curl -fL -o ~/.local/bin/omp-desk-server https://github.com/windro-exe/omp-desk/releases/latest/download/omp-desk-server-linux-x64
chmod +x ~/.local/bin/omp-desk-server
~/.local/bin/omp-desk-server service install
```

The last line starts it with the computer, by systemd: as a service of your own, or of the whole computer when root runs it. Without systemd use `omp-desk-server start`, and in Docker `omp-desk-server run` with `--init`.

If the short name `omp-desk-server` is not found afterwards, log out and in once.

omp itself has to be installed and signed in for the same user. A service does not see keys you set in your shell, such as `ANTHROPIC_API_KEY`; sign in to providers in omp instead.

## Connect

By default only the server itself reaches it, on port 4816. `omp-desk-server pair` shows the link, a code to scan, and what to do next. There are three ways:

1. **From your computer, through SSH.** Nothing has to be opened on the server. Run this on your computer, then open the link in its browser:

   ```sh
   ssh -N -L 4817:127.0.0.1:4816 you@server
   ```

2. **From anywhere, by an HTTPS address.** Lead a tunnel or your web server to `http://127.0.0.1:4816`, WebSockets included, and tell omp desk:

   ```sh
   omp-desk-server address https://desk.example.com
   omp-desk-server pair
   ```

3. **In a private network**, such as Tailscale: `omp-desk-server service install --listen 100.64.0.1`, with the server's own address there.

**Whoever has the link can run commands on the server.** Every message is encrypted with a key that is part of the link. Do not open the port to the internet with `--listen 0.0.0.0`: over plain HTTP the page itself could be changed on its way to a browser.

## Commands

| Command | What it does |
| --- | --- |
| `start`, `stop`, `restart` | runs it in the background; `restart` goes on with the work, `stop` ends the sessions |
| `run` | runs it right here, for Docker or to see what happens |
| `status` | version, address, phones, sessions at work. Ends with code 3 when it does not run |
| `pair` | the link and the code to scan |
| `address <url>`, `address off` | the HTTPS address that leads here |
| `phones`, `forget <name>` | who was let in, and letting one in no more |
| `logs`, `logs -f` | what happened, crashes included |
| `update` | fetches the newest version, checks its signature, and goes on with the work in it |
| `service install`, `service remove` | starts it with the computer, or no longer |

`start`, `run` and `service install` take `--listen <ip>`. To change it for a service, run `service install` again.
