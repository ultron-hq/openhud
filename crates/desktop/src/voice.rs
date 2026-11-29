//! Push-to-talk, on this computer: hold the shortcut, speak, let go. The microphone is
//! read with cpal while the key is held; Whisper (whisper.cpp, the multilingual "base"
//! model) turns it into text locally, so audio never leaves the machine. The model is
//! downloaded once, the first time you talk (about 140 MB).
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
/// Whisper wants 16 kHz mono.
const RATE: u32 = 16_000;

pub fn model_path() -> PathBuf {
    ultron_core::paths::data_dir().join("whisper").join("ggml-base.bin")
}

/// A recording in progress. The audio stream lives on its own thread (it isn't Send on
/// every platform); `finish` stops it and hands back 16 kHz mono samples.
pub struct Recording {
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Result<(Vec<f32>, u32), String>>,
}

/// Start listening on the default microphone. `level` gets the loudness (0 to 1) about
/// fifteen times a second, for a meter.
pub fn start(level: impl Fn(f32) + Send + 'static) -> Result<Recording, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let stop2 = stop.clone();
    let thread = std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(device) = host.default_input_device() else {
            let _ = ready_tx.send(Err("No microphone found.".into()));
            return Err("No microphone found.".into());
        };
        let config = match device.default_input_config() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Couldn't open the microphone ({e}).");
                let _ = ready_tx.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        let rate = config.sample_rate();
        let channels = config.channels().max(1) as usize;
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let peak = Arc::new(Mutex::new(0f32));
        let push = {
            let samples = samples.clone();
            let peak = peak.clone();
            move |mono: &mut dyn Iterator<Item = f32>| {
                let mut s = samples.lock().unwrap();
                let mut p = peak.lock().unwrap();
                for v in mono {
                    *p = p.max(v.abs());
                    s.push(v);
                }
            }
        };
        let err = |e| eprintln!("openhud: microphone error: {e}");
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                config.into(),
                move |data: &[f32], _: &_| push(&mut data.chunks(channels).map(|c| c.iter().sum::<f32>() / c.len() as f32)),
                err,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                config.into(),
                move |data: &[i16], _: &_| {
                    push(
                        &mut data
                            .chunks(channels)
                            .map(|c| c.iter().map(|v| *v as f32 / 32768.0).sum::<f32>() / c.len() as f32),
                    )
                },
                err,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                config.into(),
                move |data: &[u16], _: &_| {
                    push(
                        &mut data
                            .chunks(channels)
                            .map(|c| c.iter().map(|v| (*v as f32 - 32768.0) / 32768.0).sum::<f32>() / c.len() as f32),
                    )
                },
                err,
                None,
            ),
            other => {
                let msg = format!("This microphone's format ({other:?}) isn't supported.");
                let _ = ready_tx.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        let stream = match stream
            .map_err(|e| e.to_string())
            .and_then(|s| s.play().map(|_| s).map_err(|e| e.to_string()))
        {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("Couldn't start the microphone ({e}). On a Mac, allow OpenHUD in Privacy & Security > Microphone.");
                let _ = ready_tx.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        let _ = ready_tx.send(Ok(()));
        while !stop2.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(66));
            let mut p = peak.lock().unwrap();
            level((*p * 3.0).min(1.0));
            *p = 0.0;
        }
        drop(stream);
        let s = std::mem::take(&mut *samples.lock().unwrap());
        Ok((s, rate))
    });
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Recording { stop, thread }),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("The microphone stopped unexpectedly.".into()),
    }
}

impl Recording {
    pub fn finish(self) -> Result<Vec<f32>, String> {
        self.stop.store(true, Ordering::Relaxed);
        let (samples, rate) = self.thread.join().map_err(|_| "The recording crashed.".to_string())??;
        Ok(resample(&samples, rate, RATE))
    }
}

/// Linear resampling: plenty for speech going into Whisper.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = (input.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * ratio;
            let j = x as usize;
            let f = (x - j as f64) as f32;
            let a = input[j];
            let b = *input.get(j + 1).unwrap_or(&a);
            a + (b - a) * f
        })
        .collect()
}

/// Download the model once. `progress` gets 0 to 100.
pub fn ensure_model(progress: impl Fn(u8)) -> Result<PathBuf, String> {
    use std::io::{Read, Write};
    let path = model_path();
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 100_000_000) {
        return Ok(path);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(900)))
        .build()
        .into();
    let mut resp = agent
        .get(MODEL_URL)
        .call()
        .map_err(|e| format!("Couldn't download the voice model ({e}). Check your connection."))?;
    let total = resp.body().content_length().unwrap_or(147_951_465);
    let mut reader = resp.body_mut().with_config().limit(400_000_000).reader();
    let part = path.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let (mut buf, mut done, mut shown) = (vec![0u8; 1 << 16], 0u64, 255u8);
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("The voice model download stopped ({e})."))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        let pct = (done * 100 / total.max(1)).min(100) as u8;
        if pct != shown {
            progress(pct);
            shown = pct;
        }
    }
    drop(out);
    if done < 100_000_000 {
        let _ = std::fs::remove_file(&part);
        return Err("The voice model download was incomplete. Try again.".into());
    }
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

static MODEL: OnceLock<Result<whisper_rs::WhisperContext, String>> = OnceLock::new();

/// Speech to text, on this computer. The language is detected (English, French, Arabic…).
pub fn transcribe(samples: &[f32]) -> Result<String, String> {
    if samples.len() < (RATE as usize) / 3 {
        return Ok(String::new()); // under a third of a second: nothing said
    }
    let ctx = MODEL
        .get_or_init(|| {
            whisper_rs::WhisperContext::new_with_params(model_path(), whisper_rs::WhisperContextParameters::default())
                .map_err(|e| format!("Couldn't load the voice model ({e})."))
        })
        .as_ref()
        .map_err(|e| e.clone())?;
    let mut state = ctx.create_state().map_err(|e| e.to_string())?;
    let mut params = whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("auto"));
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    params.set_no_context(true);
    params.set_suppress_blank(true);
    params.set_n_threads(std::thread::available_parallelism().map(|n| n.get().min(8) as i32).unwrap_or(4));
    state
        .full(params, samples)
        .map_err(|e| format!("Couldn't understand the recording ({e})."))?;
    let mut text = String::new();
    for seg in state.as_iter() {
        if let Ok(t) = seg.to_str_lossy() {
            text.push_str(&t);
        }
    }
    Ok(text.trim().to_string())
}

/// Whether a lone word like "[BLANK_AUDIO]" or "(music)" is all Whisper heard.
pub fn is_noise(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')'))
}
