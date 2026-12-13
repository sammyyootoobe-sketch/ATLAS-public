//! ATLAS voice: speech-to-text with Parakeet TDT 0.6B v3 and speech with Kokoro 82M v1.0.
//! Both run on the CPU through sherpa-onnx so the GPU stays free for the chat models.
//! Audio is only ever written as uncompressed PCM WAV (Owner's rule: never compressed).

use std::path::{Path, PathBuf};

pub mod mic;
pub mod words;

pub fn asr_dir(models: &Path) -> PathBuf { models.join("speech").join("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8") }
pub fn tts_dir(models: &Path) -> PathBuf { models.join("voice").join("kokoro-multi-lang-v1_0") }

/// Voices offered in ATLAS (Kokoro speaker id, name). British first.
pub const VOICES: &[(i32, &str)] = &[
    (26, "bm_george"), (24, "bm_daniel"), (27, "bm_lewis"), (25, "bm_fable"),
    (21, "bf_emma"), (20, "bf_alice"), (22, "bf_isabella"), (23, "bf_lily"),
    (3, "af_heart"), (16, "am_michael"),
];
pub const DEFAULT_VOICE: i32 = 26;

fn need(p: PathBuf) -> Result<String, String> {
    if p.exists() { Ok(p.to_string_lossy().into_owned()) } else { Err(format!("missing voice file: {}", p.display())) }
}

/// Speech-to-text. Keep one loaded; it takes about a second to load.
pub struct Listener(sherpa_onnx::OfflineRecognizer);

impl Listener {
    pub fn load(models: &Path, threads: i32) -> Result<Self, String> {
        let d = asr_dir(models);
        let mut c = sherpa_onnx::OfflineRecognizerConfig::default();
        c.model_config.transducer = sherpa_onnx::OfflineTransducerModelConfig {
            encoder: Some(need(d.join("encoder.int8.onnx"))?),
            decoder: Some(need(d.join("decoder.int8.onnx"))?),
            joiner: Some(need(d.join("joiner.int8.onnx"))?),
        };
        c.model_config.tokens = Some(need(d.join("tokens.txt"))?);
        c.model_config.model_type = Some("nemo_transducer".into());
        c.model_config.num_threads = threads;
        sherpa_onnx::OfflineRecognizer::create(&c).map(Self).ok_or_else(|| "Parakeet failed to load".into())
    }

    /// Any sample rate is fine; sherpa-onnx resamples to 16 kHz internally.
    pub fn transcribe(&self, sample_rate: i32, samples: &[f32]) -> String {
        let s = self.0.create_stream();
        s.accept_waveform(sample_rate, samples);
        self.0.decode(&s);
        s.get_result().map(|r| r.text.trim().to_string()).unwrap_or_default()
    }
}

/// Text-to-speech. Kokoro speaks at 24 kHz.
pub struct Speaker { tts: sherpa_onnx::OfflineTts, known: std::collections::HashSet<String> }

/// What Kokoro said, plus any words it still couldn't pronounce (never silently dropped).
pub struct Spoken { pub sample_rate: i32, pub samples: Vec<f32>, pub unknown: Vec<String> }

impl Speaker {
    pub fn load(models: &Path, threads: i32) -> Result<Self, String> {
        let d = tts_dir(models);
        // British English lexicon, plus the -s/-ed/-ing forms it lacks (built once, ~1 s).
        let gb = need(d.join("lexicon-gb-en.txt"))?;
        let lex = words::load_lexicon(Path::new(&gb)).map_err(|e| e.to_string())?;
        let extra = models.join("voice").join("atlas-lexicon-gb-en.txt");
        if !extra.exists() { words::build_extra_lexicon(&lex, &extra).map_err(|e| e.to_string())?; }
        let extra_lex = words::load_lexicon(&extra).map_err(|e| e.to_string())?;
        let known = lex.into_keys().chain(extra_lex.into_keys()).collect();
        let mut c = sherpa_onnx::OfflineTtsConfig::default();
        c.model.kokoro.model = Some(need(d.join("model.onnx"))?);
        c.model.kokoro.voices = Some(need(d.join("voices.bin"))?);
        c.model.kokoro.tokens = Some(need(d.join("tokens.txt"))?);
        c.model.kokoro.lexicon = Some(format!("{gb},{},{}", extra.display(), need(d.join("lexicon-zh.txt"))?));
        c.model.num_threads = threads;
        c.max_num_sentences = 1;
        let tts = sherpa_onnx::OfflineTts::create(&c).ok_or("Kokoro failed to load")?;
        Ok(Self { tts, known })
    }

    pub fn speak(&self, text: &str, voice: i32, speed: f32) -> Result<Spoken, String> {
        let (text, unknown) = words::prepare(text, &|w| self.known.contains(w));
        let g = sherpa_onnx::GenerationConfig { sid: voice, speed, ..Default::default() };
        let a = self.tts.generate_with_config(&text, &g, None::<fn(&[f32], f32) -> bool>).ok_or("Kokoro could not speak that")?;
        Ok(Spoken { sample_rate: a.sample_rate(), samples: a.samples().to_vec(), unknown })
    }
}

/// Mono PCM WAV, 24-bit, uncompressed. Mic recordings use 48 kHz; Kokoro output stays at its native 24 kHz
/// (upsampling would add size, not quality).
pub fn write_wav_24(path: &Path, sample_rate: u32, samples: &[f32]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    std::fs::write(path, wav_24_bytes(sample_rate, samples))
}

pub fn wav_24_bytes(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 3) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    b.extend_from_slice(&1u16.to_le_bytes()); // 1 = PCM (no compression)
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 3).to_le_bytes()); // byte rate
    b.extend_from_slice(&3u16.to_le_bytes()); // block align
    b.extend_from_slice(&24u16.to_le_bytes()); // bits per sample
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        b.extend_from_slice(&v.to_le_bytes()[..3]);
    }
    b
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Word error rate: (substitutions + deletions + insertions) / reference words.
pub fn word_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let (r, h) = (words(reference), words(hypothesis));
    if r.is_empty() { return if h.is_empty() { 0.0 } else { 1.0 }; }
    let mut prev: Vec<usize> = (0..=h.len()).collect();
    for i in 1..=r.len() {
        let mut cur = vec![i; h.len() + 1];
        for j in 1..=h.len() {
            let sub = prev[j - 1] + usize::from(r[i - 1] != h[j - 1]);
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
        }
        prev = cur;
    }
    prev[h.len()] as f64 / r.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_is_uncompressed_24_bit() {
        let b = wav_24_bytes(48_000, &[0.0, 1.0, -1.0]);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u16::from_le_bytes([b[20], b[21]]), 1, "PCM format");
        assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), 48_000);
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 24);
        assert_eq!(b.len(), 44 + 9);
        assert_eq!(&b[47..50], &[0xFF, 0xFF, 0x7F]); // +1.0 = max 24-bit value
        assert_eq!(&b[50..53], &[0x01, 0x00, 0x80]); // -1.0
    }

    #[test]
    fn wer_ignores_case_and_punctuation() {
        assert_eq!(word_error_rate("Hello, ATLAS.", "hello atlas"), 0.0);
        assert_eq!(word_error_rate("one two three four", "one too three four"), 0.25);
        assert_eq!(word_error_rate("one two", "one two three"), 0.5);
    }
}
