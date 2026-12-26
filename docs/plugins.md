# Adding to omp desk from a plugin

A plugin can add switches, buttons and panels to the app. Put a file named `omp-desk.json` in the plugin's folder
(for loose extensions of your own: `~/.omp/agent/omp-desk.json`):

```json
{
  "switches": [{ "name": "Timer", "say": "Notes how long each task takes.", "icon": "clock", "on": "/log on", "off": "/log off", "status": "time-log" }],
  "buttons": [{ "name": "Log this", "icon": "history", "run": "/log now" }],
  "panels": [{ "name": "Time", "icon": "hourglass", "widget": "time-log", "run": "/log show" }]
}
```

- **switches** appear on the start screen beside Advisor and Loop, and under Modes in a session. A switch is on while the extension has a status under the key `status`: `ctx.ui.setStatus("time-log", "on")`, and `undefined` to clear it.
- **buttons** appear in the row of the message box.
- **panels** open beside the conversation. They show the widget with the key `widget`: `ctx.ui.setWidget("time-log", lines)`. `run` is optional and adds a Refresh link.

`on`, `off` and `run` are slash commands your extension registers with `pi.registerCommand`. Nothing else is sent, and no code of a plugin runs in the app's window. Up to eight of each kind per plugin.

## Lines of a panel

Each line is Markdown, or one JSON object:

| Line | Shows |
| --- | --- |
| `{"bar":0.7,"label":"Checkout","note":"42 min"}` | a bar of dots, from 0 to 1 |
| `{"row":["Total","1 h"]}` | a name and a value |
| `{"button":"/log now","label":"Log this task"}` | a button that sends the command |

Icons are Lucide names. One the app does not carry becomes a puzzle piece.

Dialogs need no file: `ctx.ui.select`, `confirm`, `input`, `editor` and `notify` already open in the app.
