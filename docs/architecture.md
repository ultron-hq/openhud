# Architecture

OpenHUD is one Rust workspace. The core has no UI, so every rule in it can be tested and
checked against the original without a screen.

```
crates/
  core/       routing, memory, sessions, tasks, IPC — no UI, no I/O beyond SQLite and files
  hands/      the `openhud` binary: the MCP server agents use (screenshots, mouse, keyboard,
              highlights), setup and the kill switch, and `openhud teach`
  desktop/    `openhud-app`, the Tauri app: island, prompt bar, welcome window, tray;
              its HTML/CSS/JS is in desktop/ui
  app/        `ultron-rs`, the front door kept for the original Python app during the port
  (planned)
  llm/        one `Llm` trait, one module per provider
  voice/      Whisper push-to-talk, Gemini Live
  abilities/  WebAssembly sandbox for self-written abilities
install/      the OpenHUD MCP installers served at openhud.ai (the website itself is not in this repo)
rust/         the port plan: DECISIONS, MAP, GLOSSARY, HANDOFF, research
```

## Request flow

1. A hotkey opens the prompt bar. (In the original app, `ultron-rs --prompt` sends `prompt\n` to the running agent over
   a local socket; if none is running it starts one, guarded by a lock file so there is only ever one.)
2. The prompt bar sends the text to the **router**. Skills declare patterns; the first unambiguous
   match wins. Opening apps uses fuzzy matching against the installed-apps index.
3. If nothing matches, or a skill says the request is unclear, the **LLM provider** is asked to
   rewrite it into a skill command or answer in one sentence. It is never given a shell.
4. The skill runs and its reply is shown in the **island**.

## Data

Everything stays on the machine, in the platform's data and config folders:

| File | Holds |
| --- | --- |
| `ultron.db` (SQLite; the name is kept from the original) | timer/stopwatch sessions and segments, memory, tasks |
| `preferences.json` | UI and behavior settings |
| `abilities/` | self-written abilities and their data |

The formats match the original app's exactly (ADR-005), so both versions can read the same data
during the switch.

## Platforms

Platform code sits behind traits with one module per OS:

| Concern | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Single instance IPC | Unix socket | named pipe | Unix socket |
| Input | enigo | enigo | enigo |
| Screenshots | xcap | xcap | xcap |
| Accessibility tree | AT-SPI | UI Automation | AX API |
| UI | Tauri (WebKitGTK) | Tauri (WebView2) | Tauri (WKWebView) |
