//! Microphone capture through Windows audio (WASAPI) via cpal. Records only between start() and
//! stop(); the stream lives on its own thread and is dropped (mic released) as soon as stop() runs.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{mpsc, Arc, Mutex};

pub const WANTED_RATE: u32 = 48_000;

pub struct Recording {
    stop: mpsc::Sender<()>,
    thread: std::thread::JoinHandle<Result<(), String>>,
    samples: Arc<Mutex<Vec<f32>>>,
    pub sample_rate: u32,
    pub device: String,
}

fn push<T: Copy>(buf: &Arc<Mutex<Vec<f32>>>, data: &[T], channels: usize, to_f32: impl Fn(T) -> f32) {
    if let Ok(mut b) = buf.lock() {
        // Mix every frame down to mono.
        for frame in data.chunks(channels) {
            b.push(frame.iter().map(|&s| to_f32(s)).sum::<f32>() / channels as f32);
        }
    }
}

/// The full Windows name, e.g. "Microphone (Voicemod)" (several devices are just called "Microphone").
fn label(d: &cpal::Device) -> String {
    d.description().map(|x| x.extended().first().cloned().unwrap_or_else(|| x.name().to_string())).unwrap_or_else(|_| "microphone".into())
}

/// (stable id, Windows name) of every microphone Windows offers, virtual ones included.
pub fn input_devices() -> Vec<(String, String)> {
    cpal::default_host().input_devices()
        .map(|it| it.filter_map(|d| Some((d.id().ok()?.to_string(), label(&d)))).collect())
        .unwrap_or_default()
}

impl Recording {
    /// Records from the Windows default microphone.
    pub fn start() -> Result<Self, String> { Self::start_on(None) }

    /// Records from the microphone with this id (from `input_devices`), or the Windows default
    /// if `None` or no longer connected.
    pub fn start_on(id: Option<&str>) -> Result<Self, String> {
        let wanted = id.map(str::to_string);
        let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(WANTED_RATE as usize * 30)));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(u32, String), String>>();
        let buf = samples.clone();
        let thread = std::thread::spawn(move || -> Result<(), String> {
            let fail = |e: String| { let _ = ready_tx.send(Err(e.clone())); Err(e) };
            let host = cpal::default_host();
            let named = wanted.as_deref()
                .and_then(|w| <cpal::DeviceId as std::str::FromStr>::from_str(w).ok())
                .and_then(|id| host.device_by_id(&id));
            let Some(dev) = named.or_else(|| host.default_input_device()) else { return fail("no microphone found".into()) };
            let name = label(&dev);
            let def = match dev.default_input_config() { Ok(c) => c, Err(e) => return fail(e.to_string()) };
            // Prefer 48 kHz in the device's own sample format; fall back to the device default.
            let cfg = dev.supported_input_configs().ok()
                .and_then(|mut it| it.find(|r| r.sample_format() == def.sample_format()
                    && r.min_sample_rate() <= WANTED_RATE && r.max_sample_rate() >= WANTED_RATE))
                .map(|r| r.with_sample_rate(WANTED_RATE))
                .unwrap_or(def);
            let fmt = cfg.sample_format();
            let ch = cfg.channels() as usize;
            let rate = cfg.sample_rate();
            let sc: cpal::StreamConfig = cfg.into();
            let err = |e| eprintln!("mic error: {e}");
            let b = buf.clone();
            let stream = match fmt {
                cpal::SampleFormat::F32 => dev.build_input_stream(&sc, move |d: &[f32], _: &_| push(&b, d, ch, |s| s), err, None),
                cpal::SampleFormat::I16 => dev.build_input_stream(&sc, move |d: &[i16], _: &_| push(&b, d, ch, |s| s as f32 / 32_768.0), err, None),
                cpal::SampleFormat::I32 => dev.build_input_stream(&sc, move |d: &[i32], _: &_| push(&b, d, ch, |s| s as f32 / 2_147_483_648.0), err, None),
                other => return fail(format!("unsupported microphone format {other:?}")),
            };
            let stream = match stream { Ok(s) => s, Err(e) => return fail(e.to_string()) };
            if let Err(e) = stream.play() { return fail(e.to_string()); }
            let _ = ready_tx.send(Ok((rate, name)));
            let _ = stop_rx.recv(); // until stop() or the Recording is dropped
            drop(stream);
            Ok(())
        });
        let (sample_rate, device) = ready_rx.recv().map_err(|_| "microphone thread ended".to_string())??;
        Ok(Self { stop: stop_tx, thread, samples, sample_rate, device })
    }

    /// Stops recording, releases the mic and returns the mono samples.
    pub fn stop(self) -> Result<(u32, Vec<f32>), String> {
        let _ = self.stop.send(());
        self.thread.join().map_err(|_| "microphone thread crashed".to_string())??;
        let s = std::mem::take(&mut *self.samples.lock().map_err(|_| "recording lost")?);
        Ok((self.sample_rate, s))
    }
}
