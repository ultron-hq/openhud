//! `openhud teach "<goal>"`: Teach mode with no AI app installed. OpenHUD's own backend
//! (openhud.ai/api/teach) looks at each screenshot and says where to click; this loop
//! draws the box and caption, waits until the person has done the step (the screen
//! changes), and asks for the next one, until the server says the goal is reached.
//!
//! Screenshots go to the server for that one step and are not stored there. Nothing is
//! clicked or typed: the person does every step. The final answer goes to stdout (the
//! app shows it), progress goes to stderr.
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{json, Value};

use crate::{overlay, screen};

const API: &str = "https://openhud.ai/api/teach";
const MAX_STEPS: usize = 20;
/// How long a step waits for the person before the lesson stops.
const STEP_WAIT: Duration = Duration::from_secs(180);
/// Share of the screen that must change to count as "they did the step". Hovering a
/// button stays well under this; opening a menu or a page goes well over.
const CHANGE: f64 = 0.004;
/// Vercel refuses request bodies over 4.5 MB.
const MAX_PNG: usize = 3_000_000;

/// `openhud teach --status`: prints "live" and exits 0 when the service is switched on,
/// prints "off" and exits 1 otherwise (or when it can't be reached).
pub fn status() -> i32 {
    let url = std::env::var("OPENHUD_API").unwrap_or_else(|_| API.into());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    let live = agent
        .get(&url)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_to_string().ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["live"] == json!(true));
    println!("{}", if live { "live" } else { "off" });
    i32::from(!live)
}

/// Run a lesson; the exit code for the CLI.
pub fn run(goal: &str) -> i32 {
    let goal = goal.trim();
    if goal.is_empty() {
        eprintln!("Usage: openhud teach \"how do I add RSI on TradingView?\"");
        return 2;
    }
    match lesson(goal) {
        Ok(say) => {
            println!("{say}");
            0
        }
        Err(e) => {
            overlay::clear();
            eprintln!("{e}");
            1
        }
    }
}

fn lesson(goal: &str) -> Result<String, String> {
    let mut steps: Vec<String> = Vec::new();
    for n in 1..=MAX_STEPS {
        let mut png = screen::shot(1280, None).map_err(|e| e.0)?;
        if png.len() > MAX_PNG {
            png = screen::shot(1024, None).map_err(|e| e.0)?;
        }
        let f = screen::frame();
        let reply = ask(goal, &png, f.width, f.height, &steps)?;
        let say = reply["say"].as_str().unwrap_or("").trim().to_string();
        let b = reply["box"].as_array().filter(|b| b.len() == 4);
        if reply["done"].as_bool().unwrap_or(false) || b.is_none() {
            overlay::clear();
            return Ok(if say.is_empty() { "Done.".into() } else { say });
        }
        let v: Vec<i32> = b.unwrap().iter().map(|x| x.as_f64().unwrap_or(0.0).round() as i32).collect();
        let clamp = |x: i32, max: u32| x.clamp(0, max as i32 - 1);
        let (x0, y0) = (clamp(v[0].min(v[2]), f.width), clamp(v[1].min(v[3]), f.height));
        let (x1, y1) = (clamp(v[0].max(v[2]), f.width), clamp(v[1].max(v[3]), f.height));
        let (ax, ay) = screen::to_screen(x0, y0).map_err(|e| e.0)?;
        let (bx, by) = screen::to_screen(x1, y1).map_err(|e| e.0)?;
        let caption = reply["caption"].as_str().unwrap_or("Click here").to_string();
        if !overlay::highlight(ax, ay, (bx - ax).max(1), (by - ay).max(1), &caption, STEP_WAIT.as_secs_f64()) {
            return Err("On-screen highlights aren't available on this system.".into());
        }
        eprintln!(
            "step {n}: {caption}{}",
            if say.is_empty() { String::new() } else { format!(" ({say})") }
        );
        // the same record an agent's highlight leaves, so the app's pointer companion flies here
        let (p0, p1) = (screen::to_pixels(x0, y0), screen::to_pixels(x1, y1));
        let mut rec = serde_json::Map::new();
        rec.insert("tool".into(), json!("highlight"));
        rec.insert("args".into(), json!({"caption": caption, "seconds": STEP_WAIT.as_secs()}));
        rec.insert("ok".into(), json!(true));
        rec.insert("box_px".into(), json!([p0.0, p0.1, p1.0, p1.1]));
        rec.insert("source".into(), json!("teach"));
        crate::log::write(rec);
        let done = wait_for_step()?;
        overlay::clear();
        // the step is over: the companion goes back to the pointer
        let mut rec = serde_json::Map::new();
        rec.insert("tool".into(), json!("highlight"));
        rec.insert("args".into(), json!({"seconds": 0}));
        rec.insert("ok".into(), json!(true));
        rec.insert("source".into(), json!("teach"));
        crate::log::write(rec);
        if !done {
            return Ok(format!("I'll stop here. The next step was: {caption}."));
        }
        steps.push(caption);
    }
    Ok("That's a long one. Ask again and I'll pick up from where the screen is now.".into())
}

/// Wait until the screen changes (they did the step) and settles. False on timeout.
fn wait_for_step() -> Result<bool, String> {
    let before = screen::thumb(320).map_err(|e| e.0)?;
    let start = Instant::now();
    while start.elapsed() < STEP_WAIT {
        std::thread::sleep(Duration::from_millis(700));
        let now = screen::thumb(320).map_err(|e| e.0)?;
        if screen::changed(&before, &now) > CHANGE {
            // let a menu finish opening or a page finish loading
            std::thread::sleep(Duration::from_millis(900));
            return Ok(true);
        }
    }
    Ok(false)
}

fn ask(goal: &str, png: &[u8], width: u32, height: u32, steps: &[String]) -> Result<Value, String> {
    let url = std::env::var("OPENHUD_API").unwrap_or_else(|_| API.into());
    let body = json!({
        "goal": goal,
        "image": base64::engine::general_purpose::STANDARD.encode(png),
        "width": width,
        "height": height,
        "steps": steps,
    });
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent
        .post(&url)
        .header("content-type", "application/json")
        .header("x-openhud-device", device())
        .header("x-openhud-version", env!("CARGO_PKG_VERSION"))
        .send(body.to_string())
        .map_err(|e| format!("Couldn't reach OpenHUD's servers ({e}). Check your internet connection."))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status != 200 {
        return Err(v["error"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("OpenHUD's servers answered {status}. Try again in a minute.")));
    }
    Ok(v)
}

/// A random id for this computer, kept in OpenHUD's data folder, so the free daily
/// allowance is counted per computer. It says nothing about the person.
fn device() -> String {
    let dir = dirs::data_dir().unwrap_or_default().join("openhud");
    let path = dir.join("device-id");
    if let Ok(id) = std::fs::read_to_string(&path) {
        let id = id.trim();
        if id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()) {
            return id.to_string();
        }
    }
    let part = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        h.write_u32(std::process::id());
        h.finish()
    };
    let id = format!("{:016x}{:016x}", part(), part());
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&path, &id);
    id
}
