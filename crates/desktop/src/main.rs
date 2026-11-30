//! OpenHUD, the desktop app: a flip-clock island at the top of the screen, a prompt bar on
//! Ctrl+Space, and a tray icon. Timers are handled here and logged to the sessions
//! database (so reports keep working); anything else goes to Claude Code or Codex,
//! which can use the computer through OpenHUD.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod intent;
mod onboard;
mod voice;

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use ultron_core::sessions::Tracker;

use intent::Intent;

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// What the island shows. Times are Unix seconds.
#[derive(Default, Clone, Serialize)]
struct Clock {
    /// "" (just the time), "timer" or "stopwatch"
    kind: String,
    label: String,
    started: f64,
    planned: Option<f64>,
    paused_at: Option<f64>,
    paused_total: f64,
}

impl Clock {
    fn elapsed(&self) -> f64 {
        let end = self.paused_at.unwrap_or_else(now);
        (end - self.started - self.paused_total).max(0.0)
    }
}

type SessionTracker = Tracker<fn() -> f64, fn() -> f64>;

/// The last few exchanges (when, asked, answered), so a follow-up like "and then?" makes
/// sense to the AI. Only the last 15 minutes count; older ones are dropped.
static HISTORY: Mutex<Vec<(f64, String, String)>> = Mutex::new(Vec::new());
const HISTORY_KEEP: usize = 4;
const HISTORY_MINUTES: f64 = 15.0;

fn remember(asked: &str, answered: &str) {
    let mut h = HISTORY.lock().unwrap();
    h.push((now(), asked.to_string(), answered.chars().take(1200).collect()));
    let len = h.len();
    if len > HISTORY_KEEP {
        h.drain(..len - HISTORY_KEEP);
    }
}

/// Recent exchanges, written for the AI, or "" when there are none.
fn recent_context() -> String {
    let h = HISTORY.lock().unwrap();
    let recent: Vec<_> = h.iter().filter(|(t, _, _)| now() - t < HISTORY_MINUTES * 60.0).collect();
    if recent.is_empty() {
        return String::new();
    }
    let mut out = String::from("Earlier in this conversation (use it only if the new request follows on from it):\n");
    for (_, q, a) in recent {
        out.push_str(&format!("- They asked: {q}\n  You answered: {a}\n"));
    }
    out.push('\n');
    out
}

pub struct App {
    clock: Mutex<Clock>,
    tracker: Mutex<SessionTracker>,
    pub shortcut: Mutex<String>,
    /// the registered shortcut as typed ("alt+space"), to swap it out
    shortcut_raw: Mutex<String>,
    request: Mutex<Option<Request>>,
}

/// The tray's "Ask OpenHUD (shortcut)" item, relabelled when the shortcut changes.
struct TrayAsk(MenuItem<tauri::Wry>);

fn setting(name: &str) -> std::path::PathBuf {
    ultron_core::paths::data_dir().join(name)
}

/// How hard the agent thinks before acting ("desktop-effort": low, medium, high, or
/// default to leave the agent's own choice). Low by default: a desktop step needs a quick
/// look and a click, and a thinking model spends most of its time thinking.
fn effort() -> Option<String> {
    match saved("desktop-effort").as_deref() {
        Some("default") => None,
        Some(e @ ("low" | "medium" | "high")) => Some(e.to_string()),
        _ => Some("low".into()),
    }
}

/// Older Claude Code builds reject `--effort`; ask once.
fn claude_has_effort(claude: &std::path::Path) -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        agent::hidden(claude)
            .arg("--help")
            .stdin(std::process::Stdio::null())
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--effort"))
    })
}

fn saved(name: &str) -> Option<String> {
    std::fs::read_to_string(setting(name))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn save(name: &str, value: &str) {
    let path = setting(name);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, value);
}

/// Change the shortcut that opens the bar. The new one is registered before the old one
/// is let go, so a shortcut another app holds leaves the current one working.
#[tauri::command]
fn set_shortcut(app: AppHandle, st: State<'_, App>, key: String) -> Result<String, String> {
    let key = key.trim().to_lowercase();
    let new: Shortcut = key.parse().map_err(|_| format!("OpenHUD can't use \"{key}\" as a shortcut."))?;
    let gs = app.global_shortcut();
    let old = st.shortcut_raw.lock().unwrap().clone();
    if old != key {
        gs.register(new)
            .map_err(|_| "Another app already uses that shortcut. Try another one.".to_string())?;
        if let Ok(o) = old.parse::<Shortcut>() {
            let _ = gs.unregister(o);
        }
    }
    let label = pretty(&key);
    *st.shortcut_raw.lock().unwrap() = key.clone();
    *st.shortcut.lock().unwrap() = label.clone();
    save("desktop-shortcut", &key);
    if let Some(t) = app.try_state::<TrayAsk>() {
        let _ = t.0.set_text(format!("Ask OpenHUD ({label})"));
    }
    let _ = app.emit("shortcut-changed", label.clone());
    Ok(label)
}

/// Which AI answers in the bar: "claude", "codex", "openhud" (OpenHUD's own Teach
/// service), or "" for whichever is installed (OpenHUD AI when neither is).
#[tauri::command]
fn answerer() -> String {
    saved("desktop-answerer").unwrap_or_default()
}

#[tauri::command]
fn set_answerer(name: String) -> String {
    let name = match name.as_str() {
        "claude" | "codex" | "openhud" => name,
        _ => String::new(),
    };
    save("desktop-answerer", &name);
    agent::name().to_string()
}

#[tauri::command]
fn shortcut(app: State<App>) -> String {
    app.shortcut.lock().unwrap().clone()
}

#[tauri::command]
fn clock(app: State<App>) -> Clock {
    let mut c = app.clock.lock().unwrap();
    // a finished timer goes back to the time on its own
    if c.kind == "timer" && c.paused_at.is_none() && c.planned.is_some_and(|p| c.elapsed() >= p) {
        app.tracker.lock().unwrap().finish("completed");
        *c = Clock::default();
    }
    c.clone()
}

/// The request the prompt bar shows: what was asked and where it stands. It lives here,
/// not in the bar, so hiding and reopening the bar never loses it.
#[derive(Clone, Serialize, Default)]
struct Request {
    id: u64,
    prompt: String,
    /// "running", "done", "error" or "cancelled"
    status: String,
    output: String,
    /// While a lesson runs: "<n>\t<caption>" for the step on screen
    step: String,
    /// While an agent works: what it's doing right now, in plain words ("Clicking")
    activity: String,
    #[serde(skip)]
    pid: Option<u32>,
    /// When an agent request finished (Unix seconds), 0 for local ones
    #[serde(skip)]
    ended: f64,
}

/// "Keep the clock on screen": off by default, so the island only shows while your AI works
/// or teaches (and, on Windows and Linux, while a timer runs).
fn island_always() -> bool {
    saved("desktop-island").as_deref() == Some("always")
}

#[tauri::command]
fn island_mode() -> bool {
    island_always()
}

#[tauri::command]
fn set_island_always(app: AppHandle, on: bool) -> bool {
    save("desktop-island", if on { "always" } else { "auto" });
    if let Some(t) = app.try_state::<TrayIsland>() {
        let _ = t.0.set_checked(on);
    }
    on
}

/// The companion beside the mouse pointer: on unless switched off.
fn cursor_on() -> bool {
    saved("desktop-cursor").as_deref() != Some("off")
}

#[tauri::command]
fn cursor_mode() -> bool {
    cursor_on()
}

#[tauri::command]
fn set_cursor_on(app: AppHandle, on: bool) -> bool {
    save("desktop-cursor", if on { "on" } else { "off" });
    if let Some(t) = app.try_state::<TrayCursor>() {
        let _ = t.0.set_checked(on);
    }
    on
}

/// "Read answers aloud" with the system voice: off unless switched on.
#[tauri::command]
fn voice_on() -> bool {
    saved("desktop-voice").as_deref() == Some("on")
}

#[tauri::command]
fn set_voice_on(app: AppHandle, on: bool) -> bool {
    save("desktop-voice", if on { "on" } else { "off" });
    if let Some(t) = app.try_state::<TrayVoice>() {
        let _ = t.0.set_checked(on);
    }
    let _ = app.emit("voice-changed", on);
    on
}

/// The tray's "Read answers aloud" switch.
struct TrayVoice(tauri::menu::CheckMenuItem<tauri::Wry>);

/// The tray's "Show OpenHUD by the pointer" switch.
struct TrayCursor(tauri::menu::CheckMenuItem<tauri::Wry>);

/// The tray's "Keep the clock on screen" switch.
struct TrayIsland(tauri::menu::CheckMenuItem<tauri::Wry>);

/// Whether OpenHUD's hosted Teach is switched on (checked at start and every 30 minutes).
static TEACH_LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
fn teach_live() -> bool {
    TEACH_LIVE.load(std::sync::atomic::Ordering::Relaxed)
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn publish(handle: &AppHandle, r: &Request) {
    let _ = handle.emit("request", r.clone());
}

#[tauri::command]
fn request(app: State<'_, App>) -> Option<Request> {
    app.request.lock().unwrap().clone()
}

/// Stop the running request: its process (and everything it started) is killed, and a
/// late answer can no longer replace what the bar shows.
#[tauri::command]
fn cancel(app: State<'_, App>, handle: AppHandle) -> Option<Request> {
    let mut slot = app.request.lock().unwrap();
    let r = slot.as_mut()?;
    if r.status == "running" {
        if let Some(pid) = r.pid.take() {
            agent::kill_tree(pid);
        }
        r.status = "cancelled".into();
        r.output = "Cancelled. It stopped before answering.".into();
        r.step.clear();
        r.ended = now();
        publish(&handle, r);
    }
    Some(r.clone())
}

#[tauri::command]
fn ask(text: String, app: State<'_, App>, handle: AppHandle) -> Request {
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // A new request replaces the old one; stop it if it's still working.
    if let Some(old) = app.request.lock().unwrap().as_mut() {
        if old.status == "running" {
            if let Some(pid) = old.pid.take() {
                agent::kill_tree(pid);
            }
            old.status = "cancelled".into();
        }
    }
    let mut r = Request {
        id,
        prompt: text.clone(),
        status: "running".into(),
        ..Request::default()
    };
    if matches!(intent::parse(&text), Intent::Agent) {
        *app.request.lock().unwrap() = Some(r.clone());
        std::thread::spawn(move || {
            let state = handle.state::<App>();
            let result = agent::run(
                &text,
                id,
                |pid| {
                    if let Some(cur) = state.request.lock().unwrap().as_mut().filter(|c| c.id == id) {
                        cur.pid = Some(pid);
                    }
                },
                |step| {
                    let mut slot = state.request.lock().unwrap();
                    if let Some(cur) = slot.as_mut().filter(|c| c.id == id && c.status == "running") {
                        // "@…" is the agent's live activity; anything else is a lesson step
                        match step.strip_prefix('@') {
                            Some(a) => cur.activity = a.to_string(),
                            None => cur.step = step,
                        }
                        publish(&handle, cur);
                    }
                },
            );
            let mut slot = state.request.lock().unwrap();
            // Only the current, still-running request may take the answer.
            let Some(cur) = slot.as_mut().filter(|c| c.id == id && c.status == "running") else {
                return;
            };
            cur.pid = None;
            cur.step.clear();
            cur.activity.clear();
            cur.ended = now();
            match result {
                Ok(out) => {
                    cur.status = "done".into();
                    remember(&cur.prompt, &out);
                    cur.output = out;
                }
                Err(e) => {
                    cur.status = "error".into();
                    cur.output = e;
                }
            }
            publish(&handle, cur);
        });
        return r;
    }
    match local(&text, &app) {
        Ok(out) => {
            r.status = "done".into();
            r.output = out;
        }
        Err(e) => {
            r.status = "error".into();
            r.output = e;
        }
    }
    *app.request.lock().unwrap() = Some(r.clone());
    r
}

/// Requests answered on the spot: timers, the stopwatch, pause, resume and stop.
fn local(text: &str, app: &App) -> Result<String, String> {
    match intent::parse(text) {
        Intent::Timer { seconds, label } => {
            let mut t = app.tracker.lock().unwrap();
            if t.running() {
                t.finish("stopped");
            }
            t.start("timer", label.as_deref(), Some(seconds));
            *app.clock.lock().unwrap() = Clock {
                kind: "timer".into(),
                label: label.clone().unwrap_or_default(),
                started: now(),
                planned: Some(seconds),
                ..Clock::default()
            };
            Ok(format!(
                "Timer started: {}{}",
                intent::human(seconds),
                label.map(|l| format!(" for {l}")).unwrap_or_default()
            ))
        }
        Intent::Stopwatch { label } => {
            let mut t = app.tracker.lock().unwrap();
            if t.running() {
                t.finish("stopped");
            }
            t.start("stopwatch", label.as_deref(), None);
            *app.clock.lock().unwrap() = Clock {
                kind: "stopwatch".into(),
                label: label.unwrap_or_default(),
                started: now(),
                ..Clock::default()
            };
            Ok("Stopwatch started".into())
        }
        Intent::Pause => {
            let mut c = app.clock.lock().unwrap();
            if c.kind.is_empty() || c.paused_at.is_some() {
                return Ok("Nothing is running".into());
            }
            c.paused_at = Some(now());
            app.tracker.lock().unwrap().pause();
            Ok("Paused".into())
        }
        Intent::Resume => {
            let mut c = app.clock.lock().unwrap();
            let Some(at) = c.paused_at.take() else {
                return Ok("Nothing is paused".into());
            };
            c.paused_total += now() - at;
            app.tracker.lock().unwrap().resume();
            Ok("Resumed".into())
        }
        Intent::Stop => {
            let mut c = app.clock.lock().unwrap();
            if c.kind.is_empty() {
                return Ok("Nothing is running".into());
            }
            let took = intent::human(c.elapsed());
            app.tracker.lock().unwrap().finish("stopped");
            *c = Clock::default();
            Ok(format!("Stopped after {took}"))
        }
        Intent::Agent => Err("That needs Claude Code or Codex.".into()),
    }
}

static GLASS: Mutex<&'static str> = Mutex::new("");

/// "liquid" (macOS 26 Liquid Glass), "vibrancy" (older macOS) or "" (a solid surface).
#[tauri::command]
fn glass_kind() -> &'static str {
    *GLASS.lock().unwrap()
}

/// "macos", "windows" or "linux", so each window can follow its OS's conventions.
#[tauri::command]
fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

/// Which AI answers what the bar can't: shown in the bar's footer.
#[tauri::command]
fn agent_name() -> &'static str {
    agent::name()
}

/// The bar's window follows its content, so no invisible part of it blocks clicks.
#[tauri::command]
fn fit_bar(app: AppHandle, height: f64) {
    if let Some(w) = app.get_webview_window("bar") {
        let _ = w.set_size(tauri::LogicalSize::new(BAR_W, height.clamp(64.0, 520.0)));
    }
}

const BAR_W: f64 = 680.0;

#[tauri::command]
fn hide_bar(app: AppHandle) {
    if let Some(w) = app.get_webview_window("bar") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn toggle_bar(app: AppHandle) {
    toggle(&app);
}

fn toggle(app: &AppHandle) {
    let Some(w) = app.get_webview_window("bar") else { return };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
    } else {
        BAR_OPENED.store((now() * 1000.0) as u64, std::sync::atomic::Ordering::Relaxed);
        let at = bar_spot(app);
        put_bar(app, at);
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("bar-open", ());
        // the window manager may move it on show; put it back
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(60));
            put_bar(&app, at);
        });
    }
}

/// The Hands action log, where every highlight leaves its box in screen pixels.
fn hands_log() -> std::path::PathBuf {
    let base = if cfg!(target_os = "linux") {
        std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".cache"))
    } else {
        dirs::cache_dir().unwrap_or_default()
    };
    base.join("openhud").join("hands.log.jsonl")
}

/// New highlights in the Hands log since `from`: Some((box, caption, until)) to point at
/// one, None (inside Some) when a step ended. Returns the new end of the file.
/// A highlight to point at: its box, its caption, and until when (Unix seconds).
type Highlight = ([f64; 4], String, f64);

fn read_highlights(from: u64) -> (u64, Option<Option<Highlight>>) {
    use std::io::{Read, Seek, SeekFrom};
    let path = hands_log();
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if len <= from {
        return (len, None);
    }
    let mut text = String::new();
    if let Ok(mut f) = std::fs::File::open(&path) {
        let _ = f.seek(SeekFrom::Start(from));
        let _ = f.take(256 * 1024).read_to_string(&mut text);
    }
    let mut last = None;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if v["tool"] != "highlight" || v["ok"] != true {
            continue;
        }
        let secs = v["args"]["seconds"].as_f64().unwrap_or(15.0);
        let b: Vec<f64> = v["box_px"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default();
        last = Some(if secs <= 0.0 || b.len() != 4 {
            None
        } else {
            let caption = v["args"]["caption"].as_str().unwrap_or("").to_string();
            Some(([b[0], b[1], b[2], b[3]], caption, now() + secs.min(180.0)))
        });
    }
    (len, last)
}

/// A flight in progress: when it started, from where, and to where.
type Flight = (std::time::Instant, (f64, f64), (f64, f64));

/// The pointer companion's loop (see the setup comment).
fn companion(handle: AppHandle) {
    let Some(w) = handle.get_webview_window("cursor") else { return };
    // GTK gives a webview a 200 px minimum height; keep the window its own size. (Click-
    // through is set after the window is shown: on Linux the native window doesn't exist
    // before that, and asking earlier crashes tao.)
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::{GtkWindowExt, WidgetExt};
        let w2 = w.clone();
        let _ = w.run_on_main_thread(move || {
            if let Ok(gw) = w2.gtk_window() {
                gw.set_size_request(COMPANION_W, COMPANION_H);
                gw.resize(COMPANION_W, COMPANION_H);
            }
            if let Ok(vbox) = w2.default_vbox() {
                vbox.set_size_request(COMPANION_W, COMPANION_H);
            }
        });
    }
    let mut log_end = std::fs::metadata(hands_log()).map(|m| m.len()).unwrap_or(0);
    let mut point: Option<([f64; 4], f64)> = None; // box, until
    let mut flight: Option<Flight> = None;
    let (mut at, mut visible, mut want, mut n) = ((f64::NAN, f64::NAN), false, false, 0u32);
    let mut scale = f64::NAN;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(16));
        n = n.wrapping_add(1);
        // new highlights, ten times a second
        if n % 6 == 0 {
            let (end, change) = read_highlights(log_end);
            log_end = end;
            if let Some(change) = change {
                let from = if at.0.is_nan() { None } else { Some(at) };
                match change {
                    Some((b, caption, until)) => {
                        point = Some((b, until));
                        let _ = w.emit("point", caption);
                    }
                    None => {
                        point = None;
                        let _ = w.emit("point", serde_json::Value::Null);
                    }
                }
                if let Some(from) = from {
                    flight = Some((std::time::Instant::now(), from, from));
                }
            }
            if point.is_some_and(|(_, until)| now() > until) {
                point = None;
                let _ = w.emit("point", serde_json::Value::Null);
                if !at.0.is_nan() {
                    flight = Some((std::time::Instant::now(), at, at));
                }
            }
        }
        // shown: when switched on, or for an interaction; never over the open bar
        if n % 8 == 0 {
            let st = handle.state::<App>();
            let busy = st
                .request
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|r| r.status == "running" || (r.ended > 0.0 && now() - r.ended < 8.0));
            let bar_open = handle.get_webview_window("bar").is_some_and(|b| b.is_visible().unwrap_or(false));
            let talking = VOICE_BUSY.load(std::sync::atomic::Ordering::Relaxed);
            want = (cursor_on() || busy || talking || point.is_some()) && !bar_open;
            if want != visible {
                if want {
                    // never take the keyboard from what you're typing in
                    let _ = w.set_focusable(false);
                    let _ = w.show();
                    std::thread::sleep(std::time::Duration::from_millis(60));
                    let _ = w.set_ignore_cursor_events(true);
                    let _ = w.set_focusable(false);
                } else {
                    let _ = w.hide();
                }
                visible = want;
            }
        }
        if !want {
            continue;
        }
        let Ok(p) = handle.cursor_position() else { continue };
        // which display the pointer is on, refreshed twice a second (on a Mac, looking it up
        // walks every screen, which is too much at 60 frames a second)
        if n % 30 == 0 || scale.is_nan() {
            scale = handle
                .monitor_from_point(p.x, p.y)
                .ok()
                .flatten()
                .map(|m| m.scale_factor())
                .unwrap_or(1.0);
        }
        // where it belongs: beside the pointer, or parked at the box's right edge
        let target = match point {
            Some((b, _)) => (b[2] + 8.0 * scale, (b[1] + b[3]) / 2.0 - 16.0 * scale),
            None => (p.x + 14.0 * scale, p.y + 14.0 * scale),
        };
        let pos = match &mut flight {
            Some((t0, from, to)) => {
                *to = target;
                // ease along a curve that rises a little, about half a second end to end
                let t = (t0.elapsed().as_secs_f64() / 0.55).min(1.0);
                let e = 1.0 - (1.0 - t).powi(3);
                let mid = (
                    (from.0 + to.0) / 2.0,
                    (from.1 + to.1) / 2.0 - ((to.0 - from.0).hypot(to.1 - from.1) * 0.2).min(120.0 * scale),
                );
                let q = |a: f64, m: f64, b: f64| (1.0 - e).powi(2) * a + 2.0 * (1.0 - e) * e * m + e * e * b;
                let pos = (q(from.0, mid.0, to.0), q(from.1, mid.1, to.1));
                if t >= 1.0 {
                    flight = None;
                }
                pos
            }
            None => target,
        };
        if (pos.0.round(), pos.1.round()) != (at.0.round(), at.1.round()) {
            at = pos;
            let _ = w.set_position(tauri::PhysicalPosition::new(pos.0 as i32, pos.1 as i32));
        }
    }
}

/// The companion window's size: room for the reticle, a status line and an answer bubble.
const COMPANION_W: i32 = 320;
const COMPANION_H: i32 = 132;

// ── push-to-talk ──

/// Held at least this long, the shortcut means "listen" instead of "open the bar".
const HOLD_FOR_VOICE_MS: u64 = 350;
static KEY_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static KEY_PRESS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// True from the moment listening starts until the words are sent (the companion shows).
pub static VOICE_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RECORDING: Mutex<Option<voice::Recording>> = Mutex::new(None);

fn voice_event(app: &AppHandle, state: &str, detail: serde_json::Value) {
    let _ = app.emit("voice", serde_json::json!({ "state": state, "detail": detail }));
}

fn key_down(app: &AppHandle) {
    use std::sync::atomic::Ordering::Relaxed;
    // keyboards repeat a held key: only the first press counts
    if KEY_HELD.swap(true, Relaxed) {
        return;
    }
    let press = (now() * 1000.0) as u64;
    KEY_PRESS.store(press, Relaxed);
    // an open bar closes on the press, like before
    if app.get_webview_window("bar").is_some_and(|b| b.is_visible().unwrap_or(false)) {
        toggle(app);
        KEY_PRESS.store(0, Relaxed);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(HOLD_FOR_VOICE_MS));
        if !KEY_HELD.load(Relaxed) || KEY_PRESS.load(Relaxed) != press {
            return;
        }
        VOICE_BUSY.store(true, Relaxed);
        let level_app = app.clone();
        match voice::start(move |l| voice_event(&level_app, "listening", serde_json::json!(l))) {
            Ok(rec) => {
                *RECORDING.lock().unwrap() = Some(rec);
                voice_event(&app, "listening", serde_json::json!(0));
            }
            Err(e) => {
                VOICE_BUSY.store(false, Relaxed);
                voice_event(&app, "error", serde_json::json!(e));
            }
        }
    });
}

fn key_up(app: &AppHandle) {
    use std::sync::atomic::Ordering::Relaxed;
    KEY_HELD.store(false, Relaxed);
    let press = KEY_PRESS.swap(0, Relaxed);
    if press == 0 {
        return;
    }
    let held = (now() * 1000.0) as u64 - press;
    let rec = RECORDING.lock().unwrap().take();
    match rec {
        Some(rec) => {
            let app = app.clone();
            std::thread::spawn(move || {
                let words = (|| {
                    let samples = rec.finish()?;
                    if !voice::model_path().exists() {
                        let a = app.clone();
                        voice::ensure_model(move |p| voice_event(&a, "downloading", serde_json::json!(p)))?;
                    }
                    voice_event(&app, "transcribing", serde_json::Value::Null);
                    voice::transcribe(&samples)
                })();
                VOICE_BUSY.store(false, Relaxed);
                match words {
                    Ok(text) if !voice::is_noise(&text) => {
                        voice_event(&app, "heard", serde_json::json!(text));
                        let st = app.state::<App>();
                        let _ = ask(text, st, app.clone());
                    }
                    Ok(_) => voice_event(&app, "error", serde_json::json!("Didn't catch that. Hold the shortcut and speak.")),
                    Err(e) => voice_event(&app, "error", serde_json::json!(e)),
                }
            });
        }
        // a quick tap (or a hold that ended before listening began): open the bar
        None if held < HOLD_FOR_VOICE_MS + 50 => toggle(app),
        None => {}
    }
}

// ── the panel under the menu-bar / tray icon ──

static PANEL_OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Open the panel under the icon (or near the top right when the icon's spot is unknown),
/// or close it if it's open.
fn toggle_panel(app: &AppHandle, icon: Option<(f64, f64, f64, f64)>) {
    let Some(w) = app.get_webview_window("panel") else { return };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    PANEL_OPENED.store((now() * 1000.0) as u64, std::sync::atomic::Ordering::Relaxed);
    let m = icon
        .and_then(|(x, y, _, _)| app.monitor_from_point(x, y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = m {
        let s = m.scale_factor();
        let (mx, my) = (m.position().x as f64, m.position().y as f64);
        let (mw, mh) = (m.size().width as f64, m.size().height as f64);
        let pw = 312.0 * s;
        let (x, y) = match icon {
            // under the icon in a top menu bar, above it in a bottom taskbar
            Some((ix, iy, iw, ih)) => {
                let x = (ix + iw / 2.0 - pw / 2.0).clamp(mx + 8.0 * s, mx + mw - pw - 8.0 * s);
                let below = iy < my + mh / 2.0;
                (x, if below { iy + ih + 4.0 * s } else { iy - 520.0 * s })
            }
            None => (mx + mw - pw - 16.0 * s, my + 40.0 * s),
        };
        let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y.max(my) as i32));
    }
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit("panel-open", ());
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    if let Some(w) = app.get_webview_window("panel") {
        let _ = w.hide();
    }
}

/// The panel window is exactly as tall as its content.
#[tauri::command]
fn fit_panel(app: AppHandle, height: f64) {
    if let Some(w) = app.get_webview_window("panel") {
        let _ = w.set_size(tauri::LogicalSize::new(312.0, height.clamp(120.0, 720.0)));
    }
}

/// The bundled hands' path, for pasting into another app's MCP settings.
#[tauri::command]
fn hands_path() -> String {
    onboard::hands().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The kill switch Hands checks before every action (`openhud stop` / `resume`).
fn kill_switch_path() -> std::path::PathBuf {
    hands_log().with_file_name("hands.stop")
}

#[tauri::command]
fn kill_switch() -> bool {
    kill_switch_path().exists()
}

#[tauri::command]
fn set_kill_switch(on: bool) -> bool {
    let path = kill_switch_path();
    if on {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, "stopped from the OpenHUD panel\n");
    } else {
        let _ = std::fs::remove_file(&path);
    }
    kill_switch()
}

#[tauri::command]
fn open_setup(app: AppHandle) {
    onboard::show(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// When the bar last opened (Unix ms).
static BAR_OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Where the bar opens: at the mouse pointer, its reticle right under it, kept inside the
/// pointer's screen and with room to grow downward for an answer. None: the old spot,
/// centred near the top (when the pointer can't be read).
fn bar_spot(app: &AppHandle) -> Option<(i32, i32)> {
    let w = app.get_webview_window("bar")?;
    let p = app.cursor_position().ok()?;
    let m = app.monitor_from_point(p.x, p.y).ok()??;
    let s = m.scale_factor();
    let (mx, my) = (m.position().x as f64, m.position().y as f64);
    let (mw, mh) = (m.size().width as f64, m.size().height as f64);
    // (a hidden window can report no size on Linux, so never assume less than the bar's own)
    let bw = w.outer_size().map(|z| z.width as f64).unwrap_or(0.0).max(680.0 * s);
    let room = 380.0 * s;
    let x = (p.x - 30.0 * s).clamp(mx + 8.0 * s, (mx + mw - bw - 8.0 * s).max(mx));
    let mut y = p.y - 30.0 * s;
    if y + room > my + mh {
        y = my + mh - room;
    }
    Some((x as i32, y.max(my + 8.0 * s) as i32))
}

fn put_bar(app: &AppHandle, at: Option<(i32, i32)>) {
    match (at, app.get_webview_window("bar")) {
        (Some((x, y)), Some(w)) => {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        _ => place(app, "bar", 180.0),
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const ISLAND_MAC_WIDTH: f64 = 340.0;

/// Place a window horizontally centred on the primary monitor, `top` logical px down.
fn place(app: &AppHandle, label: &str, top: f64) {
    let Some(w) = app.get_webview_window(label) else { return };
    // Some window managers grow small undecorated windows; the island must stay its own
    // size, or its invisible part would block clicks on whatever is under it.
    if label == "island" {
        // macOS shows a live status (the task, the step, a timer readout), so it's wider
        let width = if cfg!(target_os = "macos") { ISLAND_MAC_WIDTH } else { 236.0 };
        let _ = w.set_size(tauri::LogicalSize::new(width, 52.0));
        // GTK gives the webview a 200 px minimum height; ask for the island's own size.
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::{GtkWindowExt, WidgetExt};
            if let Ok(gw) = w.gtk_window() {
                gw.set_size_request(236, 52);
                gw.resize(236, 52);
            }
            if let Ok(vbox) = w.default_vbox() {
                vbox.set_size_request(236, 52);
            }
        }
    }
    let Ok(Some(m)) = w.primary_monitor() else { return };
    let (size, pos, scale) = (m.size(), m.position(), m.scale_factor());
    let Ok(ws) = w.outer_size() else { return };
    let x = pos.x + (size.width as i32 - ws.width as i32) / 2;
    let y = pos.y + (top * scale) as i32;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

mod agent {
    use std::io::Read;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    fn which(bin: &str) -> Option<PathBuf> {
        let exts: Vec<&str> = if cfg!(windows) { vec![".exe", ".cmd", ""] } else { vec![""] };
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).find_map(|d| exts.iter().map(|e| d.join(format!("{bin}{e}"))).find(|p| p.is_file()))
    }

    /// The agent the bar uses: the one chosen in the welcome window if it's installed,
    /// otherwise Claude Code, then Codex, then OpenHUD AI (hosted Teach, needs no setup).
    fn pick() -> Option<(&'static str, PathBuf)> {
        let pref = super::saved("desktop-answerer").unwrap_or_default();
        let claude = || which("claude").map(|p| ("claude", p));
        let codex = || which("codex").map(|p| ("codex", p));
        // OpenHUD AI: when chosen, or as the fallback once the service is switched on
        let live = super::TEACH_LIVE.load(std::sync::atomic::Ordering::Relaxed);
        let ours = || {
            super::onboard::hands()
                .filter(|_| live || pref == "openhud")
                .map(|p| ("openhud", p))
        };
        match pref.as_str() {
            "openhud" => ours().or_else(claude).or_else(codex),
            "codex" => codex().or_else(claude).or_else(ours),
            _ => claude().or_else(codex).or_else(ours),
        }
    }

    pub fn name() -> &'static str {
        match pick() {
            Some(("claude", _)) => "Claude Code",
            Some(("codex", _)) => "Codex",
            Some(_) => "OpenHUD AI",
            None => "",
        }
    }

    const BRIEF: &str = "You are OpenHUD, a desktop assistant the person reached with Ctrl+Space. \
        Answer in one or two short sentences. If the request needs the computer, use the openhud tools.";

    /// A background command: no console window on Windows (the whole chain, so a
    /// `codex.cmd` wrapper and the node it starts stay hidden too), its own process
    /// group elsewhere so cancelling stops everything it started.
    pub fn hidden(bin: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = Command::new(bin);
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        c
    }

    /// A tool call in plain words, for the live status line.
    fn describe(name: &serde_json::Value, input: &serde_json::Value) -> String {
        let tool = name.as_str().unwrap_or("").rsplit("__").next().unwrap_or("");
        let s = |k: &str| input[k].as_str().unwrap_or("").to_string();
        match tool {
            "screenshot" | "screen_info" => "Looking at the screen".into(),
            "click" => "Clicking".into(),
            "move_mouse" => "Moving the pointer".into(),
            "drag" => "Dragging".into(),
            "scroll" => "Scrolling".into(),
            "type_text" => "Typing".into(),
            "key" => format!("Pressing {}", s("keys")),
            "highlight" if !s("caption").is_empty() => format!("Pointing: {}", s("caption")),
            "highlight" => "Pointing at it".into(),
            "open_url" => {
                let url = s("url");
                let host = url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("").to_string();
                format!("Opening {host}")
            }
            "open_app" => format!("Opening {}", s("name")),
            "focus_window" | "list_windows" => "Finding the window".into(),
            "wait" => "Waiting for it to load".into(),
            _ => "Working".into(),
        }
    }

    /// Kill a request's process and everything it started.
    pub fn kill_tree(pid: u32) {
        #[cfg(windows)]
        let _ = hidden("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output();
        #[cfg(unix)]
        let _ = Command::new("kill").args(["-TERM", "--", &format!("-{pid}")]).output();
    }

    /// Hand the request to Claude Code, or Codex, with OpenHUD available. `started`
    /// gets the process id so the request can be cancelled.
    pub fn run(text: &str, id: u64, started: impl FnOnce(u32), progress: impl Fn(String)) -> Result<String, String> {
        let prompt = format!("{BRIEF}\n\n{}{text}", super::recent_context());
        let mut answer_file = None;
        // The prompt goes in on stdin, never as an argument: npm installs Claude Code and
        // Codex as .cmd launchers on Windows, which refuse arguments with line breaks.
        let picked = pick();
        let streaming = matches!(picked, Some(("claude", _)));
        let mut cmd = if let Some(("openhud", hands)) = picked.clone() {
            // hosted Teach: the goal alone, no agent brief (the server has its own)
            let mut c = hidden(hands);
            c.args(["teach", "-"]);
            c.stdin(Stdio::piped());
            let mut child = c.spawn().map_err(|e| e.to_string())?;
            started(child.id());
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            // the answer on stdout; each "step <n>: <caption> (<why>)" on stderr as it happens
            let mut out_pipe = child.stdout.take();
            let reader = std::thread::spawn(move || {
                let mut s = String::new();
                if let Some(p) = out_pipe.as_mut() {
                    let _ = p.read_to_string(&mut s);
                }
                s
            });
            let mut last_err = String::new();
            if let Some(err) = child.stderr.take() {
                use std::io::BufRead;
                for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                    if let Some(rest) = line.strip_prefix("step ") {
                        if let Some((n, caption)) = rest.split_once(": ") {
                            let caption = caption.split(" (").next().unwrap_or(caption);
                            progress(format!("{n}\t{caption}"));
                            continue;
                        }
                    }
                    if !line.trim().is_empty() {
                        last_err = line;
                    }
                }
            }
            let status = child.wait().map_err(|e| e.to_string())?;
            let answer = reader.join().unwrap_or_default().trim().to_string();
            return if status.success() && !answer.is_empty() {
                Ok(answer)
            } else if last_err.is_empty() {
                Err("OpenHUD AI didn't answer.".into())
            } else {
                Err(last_err)
            };
        } else if let Some(("claude", claude)) = picked.clone() {
            // Stream events so the person sees each step as it happens, and use Sonnet unless
            // they chose another model ("desktop-claude-model"): the bar wants quick answers.
            let model = super::saved("desktop-claude-model").unwrap_or_else(|| "sonnet".into());
            let mut c = hidden(&claude);
            c.args([
                "-p",
                "--output-format",
                "stream-json",
                "--verbose",
                "--allowedTools",
                "mcp__openhud",
            ]);
            if model != "default" {
                c.args(["--model", &model]);
            }
            // Thinking is most of the wait on a desktop task; skip it unless asked for.
            if let Some(effort) = super::effort() {
                if super::claude_has_effort(&claude) {
                    c.args(["--effort", &effort]);
                }
            }
            c
        } else if let Some((_, codex)) = picked {
            let file = std::env::temp_dir().join(format!("openhud-answer-{}-{id}.txt", std::process::id()));
            let mut c = hidden(codex);
            c.args([
                "exec",
                "--skip-git-repo-check",
                "-c",
                "mcp_servers.openhud.default_tools_approval_mode=\"approve\"",
            ]);
            if let Some(effort) = super::effort() {
                c.args(["-c", &format!("model_reasoning_effort=\"{effort}\"")]);
            }
            c.args(["-o"]).arg(&file).arg("-");
            answer_file = Some(file);
            c
        } else {
            return Err("Install Claude Code or Codex so OpenHUD can answer that (timers work without them).".into());
        };
        cmd.stdin(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        started(child.id());
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(prompt.as_bytes());
        }
        // Read both pipes while it runs, so a long answer can't fill one and stall it.
        let mut err_pipe = child.stderr.take();
        let err_reader = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(p) = err_pipe.as_mut() {
                let _ = p.read_to_string(&mut s);
            }
            s
        });
        let mut stdout = String::new();
        let mut streamed: Option<String> = None;
        if let Some(out) = child.stdout.take() {
            use std::io::BufRead;
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if !streaming {
                    stdout.push_str(&line);
                    stdout.push('\n');
                    continue;
                }
                // anything that isn't the event stream (an older Claude Code) is the answer itself
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
                    stdout.push_str(&line);
                    stdout.push('\n');
                    continue;
                };
                match v["type"].as_str() {
                    Some("assistant") => {
                        for c in v["message"]["content"].as_array().into_iter().flatten() {
                            match c["type"].as_str() {
                                Some("tool_use") => progress(format!("@{}", describe(&c["name"], &c["input"]))),
                                Some("text") => progress("@Writing the answer".into()),
                                _ => {}
                            }
                        }
                    }
                    Some("result") => streamed = v["result"].as_str().map(str::to_string),
                    _ => {}
                }
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let err = err_reader.join().unwrap_or_default();
        if let Some(answer) = streamed.filter(|a| !a.trim().is_empty()) {
            return Ok(answer.trim().to_string());
        }
        if let Some(file) = answer_file {
            if let Ok(answer) = std::fs::read_to_string(&file) {
                let _ = std::fs::remove_file(&file);
                if !answer.trim().is_empty() {
                    return Ok(answer.trim().to_string());
                }
            }
        }
        let text = stdout.trim().to_string();
        if status.success() && !text.is_empty() {
            Ok(text)
        } else {
            Err(err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("The agent didn't answer.")
                .to_string())
        }
    }
}

/// What the menu bar shows beside the icon: a timer's time left, a stopwatch's time, or
/// nothing at all.
fn menu_bar_time(c: &Clock) -> String {
    let secs = match (c.kind.as_str(), c.planned) {
        ("timer", Some(p)) => (p - c.elapsed()).max(0.0).ceil() as u64,
        ("stopwatch", _) => c.elapsed().floor() as u64,
        _ => return String::new(),
    };
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let t = if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    };
    if c.paused_at.is_some() {
        format!("{t} paused")
    } else {
        t
    }
}

/// "ctrl+alt+space" → "Ctrl+Alt+Space" (Windows, Linux) or "⌃⌥ Space" (macOS).
fn pretty(key: &str) -> String {
    let parts: Vec<&str> = key.split('+').collect();
    if cfg!(target_os = "macos") {
        let mut mods = String::new();
        let mut rest = Vec::new();
        for p in &parts {
            match p.to_lowercase().as_str() {
                "ctrl" | "control" => mods.push('⌃'),
                "alt" | "option" => mods.push('⌥'),
                "shift" => mods.push('⇧'),
                "cmd" | "super" | "command" | "meta" => mods.push('⌘'),
                other => rest.push(cap(other)),
            }
        }
        return format!("{mods} {}", rest.join(" ")).trim().to_string();
    }
    parts.iter().map(|p| cap(p)).collect::<Vec<_>>().join("+")
}

fn cap(p: &str) -> String {
    let mut c = p.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The default shortcut. On a Mac Ctrl+Space switches the keyboard's input source, so
/// OpenHUD takes ⌥ Space there.
fn default_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "alt+space"
    } else {
        "ctrl+space"
    }
}

fn main() {
    let tracker: SessionTracker = Tracker::system(None);
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                // Tap: open (or close) the bar. Hold: talk, and let go to ask.
                .with_handler(|app, _shortcut, event| match event.state() {
                    ShortcutState::Pressed => key_down(app),
                    ShortcutState::Released => key_up(app),
                })
                .build(),
        )
        .manage(App {
            clock: Mutex::new(Clock::default()),
            tracker: Mutex::new(tracker),
            shortcut: Mutex::new(String::new()),
            shortcut_raw: Mutex::new(String::new()),
            request: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            clock,
            ask,
            request,
            platform,
            glass_kind,
            onboard::reveal_app,
            onboard::pin_welcome,
            agent_name,
            set_shortcut,
            answerer,
            set_answerer,
            teach_live,
            island_mode,
            set_island_always,
            cursor_mode,
            set_cursor_on,
            voice_on,
            set_voice_on,
            hide_panel,
            fit_panel,
            app_version,
            hands_path,
            kill_switch,
            set_kill_switch,
            open_setup,
            quit_app,
            onboard::agent_list,
            onboard::connect_agent,
            fit_bar,
            cancel,
            hide_bar,
            toggle_bar,
            shortcut,
            onboard::onboard_state,
            onboard::move_to_applications,
            onboard::connect_agents,
            onboard::open_settings,
            onboard::set_autostart,
            onboard::finish_onboarding,
            onboard::permissions,
            onboard::request_permission,
            onboard::relaunch
        ])
        .on_window_event(|w, e| {
            if w.label() == "panel" {
                if let WindowEvent::Focused(false) = e {
                    if now() - PANEL_OPENED.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0 > 0.5 {
                        let _ = w.hide();
                    }
                }
            }
            if w.label() == "bar" {
                // Clicking elsewhere closes the bar, but not the focus flicker some window
                // systems send as it appears under the pointer.
                if let WindowEvent::Focused(false) = e {
                    if now() - BAR_OPENED.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0 > 0.5 {
                        let _ = w.hide();
                    }
                }
            }
        })
        .setup(|app| {
            // Window managers place new windows themselves; move the island once it's up.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                for delay in [150, 600, 1500] {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    place(&handle, "island", 8.0);
                }
            });

            // Ctrl+Space (⌥ Space on a Mac), or OPENHUD_SHORTCUT; fall back if something else holds it.
            let wanted = std::env::var("OPENHUD_SHORTCUT")
                .ok()
                .or_else(|| saved("desktop-shortcut"))
                .unwrap_or_else(|| default_shortcut().into());
            let mut bound = None;
            for key in [wanted.as_str(), default_shortcut(), "ctrl+alt+space"] {
                if let Ok(s) = key.parse::<Shortcut>() {
                    if app.global_shortcut().register(s).is_ok() {
                        bound = Some(key.to_string());
                        break;
                    }
                }
            }
            let hint = bound.clone().map(|k| pretty(&k)).unwrap_or_else(|| "click".into());
            *app.state::<App>().shortcut.lock().unwrap() = hint.clone();
            *app.state::<App>().shortcut_raw.lock().unwrap() = bound.clone().unwrap_or_default();

            let ask_item = MenuItem::with_id(app, "bar", format!("Ask OpenHUD ({hint})"), true, None::<&str>)?;
            let welcome = MenuItem::with_id(app, "welcome", "Set up OpenHUD…", true, None::<&str>)?;
            let panel_item = MenuItem::with_id(app, "panel", "OpenHUD panel…", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit OpenHUD", true, None::<&str>)?;
            let keep = tauri::menu::CheckMenuItem::with_id(app, "island", "Keep the clock on screen", true, island_always(), None::<&str>)?;
            let buddy = tauri::menu::CheckMenuItem::with_id(app, "cursor", "Show OpenHUD by the pointer", true, cursor_on(), None::<&str>)?;
            let voice = tauri::menu::CheckMenuItem::with_id(app, "voice", "Read answers aloud", true, voice_on(), None::<&str>)?;
            let menu = Menu::with_items(app, &[&ask_item, &panel_item, &buddy, &voice, &keep, &welcome, &quit])?;
            app.manage(TrayVoice(voice.clone()));
            app.manage(TrayIsland(keep.clone()));
            app.manage(TrayCursor(buddy.clone()));
            app.manage(TrayAsk(ask_item.clone()));
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("OpenHUD")
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "bar" => toggle(app),
                    "welcome" => onboard::show(app),
                    "panel" => toggle_panel(app, None),
                    "voice" => {
                        let on = !voice_on();
                        set_voice_on(app.clone(), on);
                    }
                    "cursor" => {
                        let on = !cursor_on();
                        set_cursor_on(app.clone(), on);
                    }
                    "island" => {
                        let on = !island_always();
                        set_island_always(app.clone(), on);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                });
            // macOS: a monochrome menu-bar icon that follows light and dark menu bars, and the
            // menu on click. Windows and Linux: click the tray icon to ask, right-click for the menu.
            #[cfg(target_os = "macos")]
            {
                let img = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;
                tray = tray.icon(img).icon_as_template(true);
            }
            #[cfg(not(target_os = "macos"))]
            {
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
            }
            // Click the icon: the panel (status, ask, switches, kill switch). Right-click: the
            // plain menu. (Linux trays only show the menu; it has an item for the panel.)
            tray = tray.show_menu_on_left_click(false).on_tray_icon_event(|tray, ev| {
                if let tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    rect,
                    ..
                } = ev
                {
                    let app = tray.app_handle();
                    let scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
                    let p = rect.position.to_physical::<f64>(scale);
                    let sz = rect.size.to_physical::<f64>(scale);
                    toggle_panel(app, Some((p.x, p.y, sz.width, sz.height)));
                }
            });
            let _tray = tray.build(app)?;

            // Is hosted Teach switched on? Ask the bundled hands now and then.
            std::thread::spawn(|| loop {
                if let Some(hands) = onboard::hands() {
                    let live = agent::hidden(hands).args(["teach", "--status"]).status().is_ok_and(|s| s.success());
                    TEACH_LIVE.store(live, std::sync::atomic::Ordering::Relaxed);
                }
                std::thread::sleep(std::time::Duration::from_secs(1800));
            });

            // The companion rides beside the pointer. When any AI highlights something on
            // screen (an agent's `highlight`, or a hosted Teach step), it flies there along a
            // curve, parks beside the box with the caption, and flies back when the step ends.
            // With "Show OpenHUD by the pointer" off it still appears for an interaction, like
            // Clicky's transient mode. It hides while the bar is open; clicks pass through it.
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || companion(handle));
            }

            // The island appears only while your AI works or teaches (and a moment after),
            // unless "Keep the clock on screen" is on. A running timer shows beside the
            // menu-bar icon on a Mac; Windows and Linux have no such spot, so there the
            // island shows while a timer runs.
            {
                if let Some(w) = app.get_webview_window("island") {
                    let _ = w.hide();
                }
                let handle = app.handle().clone();
                #[cfg(target_os = "macos")]
                let tray = _tray.clone();
                std::thread::spawn(move || {
                    #[allow(unused_mut, unused_variables)]
                    let (mut shown, mut title) = (false, String::new());
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        let st = handle.state::<App>();
                        let working = st
                            .request
                            .lock()
                            .unwrap()
                            .as_ref()
                            // only agent requests run; timers answer at once
                            .is_some_and(|r| r.status == "running" || (r.ended > 0.0 && now() - r.ended < 4.0));
                        let timing = !cfg!(target_os = "macos") && !st.clock.lock().unwrap().kind.is_empty();
                        let want = working || timing || island_always();
                        if want != shown {
                            if let Some(w) = handle.get_webview_window("island") {
                                if want {
                                    place(&handle, "island", 8.0);
                                    let _ = w.show();
                                } else {
                                    let _ = w.hide();
                                }
                            }
                            shown = want;
                        }
                        let t = {
                            let mut c = st.clock.lock().unwrap();
                            if c.kind == "timer" && c.paused_at.is_none() && c.planned.is_some_and(|p| c.elapsed() >= p) {
                                st.tracker.lock().unwrap().finish("completed");
                                *c = Clock::default();
                            }
                            menu_bar_time(&c)
                        };
                        #[cfg(target_os = "macos")]
                        if t != title {
                            let _ = tray.set_title(if t.is_empty() { None } else { Some(t.as_str()) });
                            title = t;
                        }
                        #[cfg(not(target_os = "macos"))]
                        let _ = t;
                    }
                });
            }

            // macOS 26+: Liquid Glass behind the bar and the island; older macOS: frosted
            // glass (NSVisualEffectView). The windows read which one with `glass_kind`.
            #[cfg(target_os = "macos")]
            {
                use tauri::window::{Effect, EffectState, EffectsBuilder};
                use window_vibrancy::{apply_liquid_glass, LiquidGlassOptions, NSGlassEffectViewStyle};
                let mut kind = "liquid";
                for (label, radius) in [("bar", 16.0), ("island", 26.0)] {
                    if let Some(w) = app.get_webview_window(label) {
                        let glass = apply_liquid_glass(
                            &w,
                            LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular)
                                .radius(radius)
                                .tint_color((14, 15, 18, 200)),
                        );
                        if glass.is_err() {
                            kind = "vibrancy";
                            let _ = w.set_effects(
                                EffectsBuilder::new()
                                    .effect(Effect::HudWindow)
                                    .state(EffectState::Active)
                                    .radius(radius)
                                    .build(),
                            );
                        }
                    }
                }
                *GLASS.lock().unwrap() = kind;
            }
            // macOS: no Dock icon; OpenHUD lives in the menu bar and the island.
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                // Hands for every agent runs under OpenHUD, so one permission grant covers all.
                if let Some(child) = onboard::start_broker() {
                    app.manage(Mutex::new(Some(child)));
                }
            }
            if onboard::first_run() {
                onboard::show(app.handle());
            }
            // For screenshots and tests: OPENHUD_ASK runs a request at start, and
            // OPENHUD_SHOW=bar,welcome opens those windows.
            if let Ok(text) = std::env::var("OPENHUD_ASK") {
                let handle = app.handle().clone();
                let st = app.state::<App>();
                let _ = ask(text, st, handle);
            }
            if let Ok(show) = std::env::var("OPENHUD_SHOW") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1800));
                    for w in show.split(',') {
                        match w.trim() {
                            "bar" => toggle(&handle),
                            "welcome" => onboard::show(&handle),
                            "panel" => toggle_panel(&handle, None),
                            _ => {}
                        }
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("OpenHUD failed to start");
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    #[test]
    fn follow_ups_carry_the_last_few_exchanges() {
        HISTORY.lock().unwrap().clear();
        assert_eq!(recent_context(), "");
        for i in 0..6 {
            remember(&format!("question {i}"), &format!("answer {i}"));
        }
        let c = recent_context();
        // only the last four are kept, oldest first
        assert!(!c.contains("question 1") && c.contains("question 2") && c.contains("answer 5"));
        assert!(c.find("question 2").unwrap() < c.find("question 5").unwrap());
        // anything older than the window is left out
        HISTORY.lock().unwrap().iter_mut().for_each(|e| e.0 -= HISTORY_MINUTES * 60.0 + 1.0);
        assert_eq!(recent_context(), "");
    }
}
