//! Closed-loop voice test, no human needed: Kokoro speaks each sentence, the audio is saved as
//! 24-bit WAV, Parakeet transcribes it, and the words are compared.
//! Usage: voice-check [voice id]   (exit code 1 if average word error rate is above 10%)

use atlas_voice::*;
use std::path::Path;
use std::time::Instant;

const SENTENCES: &[&str] = &[
    "Good morning, the main model is loaded and ready.",
    "The Council voted three to nothing, so the plan is approved.",
    "Keep at least 50 GB free on the C drive.",
    "Backups finished at two in the morning and were verified.",
    "Light mode moves part of the model into system memory so you can play games.",
    "The Software Engineering office needs your approval before it changes any files.",
    "Download complete: 12 files, no errors.",
    "It generated 118.5 tok/s using 12GB of VRAM.",
    "The NVME drive was checked, cleaned and indexed; the backups were verified.",
    "Remind me to finish my electronics coursework on Thursday.",
];

fn main() {
    if std::env::args().any(|a| a == "--mics") {
        for (id, name) in atlas_voice::mic::input_devices() {
            let r = match atlas_voice::mic::Recording::start_on(Some(&id)) { Ok(r) => r, Err(e) => { println!("{name}: {e}"); continue } };
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let rate = r.sample_rate;
            let (_, s) = r.stop().unwrap_or_default();
            let peak = s.iter().fold(0f32, |m, x| m.max(x.abs()));
            let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt();
            println!("{name} | {rate} Hz | peak {peak:.4} | rms {rms:.5} | discarded");
        }
        return;
    }
    if std::env::args().any(|a| a == "--mic") {
        // 2-second mic check: reports format and level only; the audio is discarded, never saved.
        let r = atlas_voice::mic::Recording::start().unwrap_or_else(|e| { eprintln!("mic: {e}"); std::process::exit(2) });
        let dev = r.device.clone();
        std::thread::sleep(std::time::Duration::from_secs(2));
        let (rate, s) = r.stop().unwrap_or_else(|e| { eprintln!("mic: {e}"); std::process::exit(2) });
        let peak = s.iter().fold(0f32, |m, x| m.max(x.abs()));
        println!("mic: {dev} | {rate} Hz | {} samples ({:.2} s) | peak {:.3} | discarded", s.len(), s.len() as f32 / rate as f32, peak);
        return;
    }
    let voice: i32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_VOICE);
    let models = Path::new(r"C:\ATLAS-Fast\models");
    let out = Path::new(r"C:\ATLAS-Fast\temp\voice-check");
    let threads = 6;

    let t = Instant::now();
    let speaker = Speaker::load(models, threads).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    println!("Kokoro loaded in {:.1} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let listener = Listener::load(models, threads).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    println!("Parakeet loaded in {:.1} s", t.elapsed().as_secs_f64());

    let name = VOICES.iter().find(|v| v.0 == voice).map(|v| v.1).unwrap_or("?");
    println!("voice {voice} ({name})\n");
    let (mut total_wer, mut audio_s, mut tts_s, mut asr_s) = (0.0, 0.0, 0.0, 0.0);
    for (i, text) in SENTENCES.iter().enumerate() {
        let t = Instant::now();
        let said = speaker.speak(text, voice, 1.0).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
        let (sr, samples) = (said.sample_rate, said.samples);
        if !said.unknown.is_empty() { println!("     still unknown to Kokoro: {:?}", said.unknown); }
        let speak = t.elapsed().as_secs_f64();
        let secs = samples.len() as f64 / sr as f64;
        write_wav_24(&out.join(format!("{i:02}.wav")), sr as u32, &samples).expect("write wav");
        let t = Instant::now();
        let heard = listener.transcribe(sr, &samples);
        let hear = t.elapsed().as_secs_f64();
        // Compare words, not number formatting ("12" vs "twelve").
        let wer = word_error_rate(&words::normalise(text), &words::normalise(&heard));
        println!("{:>4.0}% WER | {:.1}s audio, speak {:.2}s, hear {:.2}s | {heard}", wer * 100.0, secs, speak, hear);
        total_wer += wer; audio_s += secs; tts_s += speak; asr_s += hear;
    }
    let n = SENTENCES.len() as f64;
    let avg = total_wer / n;
    println!("\naverage WER {:.1}% | speech speed {:.0}x real time | listening speed {:.0}x real time",
        avg * 100.0, audio_s / tts_s, audio_s / asr_s);
    println!("WAVs (24-bit PCM, {} kHz): {}", 24, out.display());
    if avg > 0.10 { std::process::exit(1); }
}
