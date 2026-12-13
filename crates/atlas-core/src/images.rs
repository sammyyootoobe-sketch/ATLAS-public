//! Visual Design Office: pictures from a local ComfyUI server on this PC (Z-Image Turbo).
//! Nothing is sent online. Settings are the official ComfyUI Z-Image Turbo template's
//! (8 steps, cfg 1, res_multistep/simple, AuraFlow shift 3, 1024x1024).

use crate::{AtlasError, Result};

pub const CHANNEL: &str = "visual";
pub const MODEL: &str = "Z-Image Turbo";
pub const EDIT_MODEL: &str = "Qwen-Image-Edit 2511";
pub const VIDEO_MODEL: &str = "Wan 2.2 I2V A14B";
/// Default video model (Owner chose the faster option, 8 Dec): 5 s at 704x704 in ~5 min (121 frames, 24 fps).
pub const FAST_VIDEO_MODEL: &str = "Wan 2.2 TI2V 5B";
pub const FAST_VIDEO_FRAMES: u32 = 121;
pub const FAST_VIDEO_SIZE: u32 = 704;
/// Fast editor (8 Dec test: ~10 s once loaded, ~40 s cold, vs ~10 min for Qwen-Image-Edit).
pub const QUICK_EDIT_MODEL: &str = "FLUX.2 Klein 4B";
/// Clip settings measured on the RTX 5060 Ti (8 Dec): 33 frames at 16 fps = 2 s, 640x640, 20 steps -> 701 s.
/// The 4-step distill LoRA on the GGUF experts needed 38 GB of RAM (PC has 34 GB), so it isn't used.
pub const VIDEO_FRAMES: u32 = 33;
pub const VIDEO_SIZE: u32 = 640;
pub const VIDEO_STEPS: u32 = 20;
/// Z-Image and FLUX.2 Klein load their weights as fp8 with fast fp8 maths (RTX 50 series). Measured 8 Dec,
/// same prompt and seed: Z-Image 12.2 -> 8.5 s warm, 25.6 -> 21.6 s cold; Klein 4.7 -> 3.2 s and
/// 13.7 -> 10.1 GB peak GPU memory. Pictures look the same side by side (temp\fp8-sheet.png).
const FAST_WEIGHTS: &str = "fp8_e4m3fn_fast";

/// What the Owner asked for. "Edit:" (or "Quick edit:") changes the most recent picture fast with
/// FLUX.2 Klein (QuickEdit); "Slow edit:" uses Qwen-Image-Edit (Edit, ~10 min, sometimes bolder);
/// "Animate:" turns it into a 5 s clip (Wan 2.2 5B), "Slow animate:" a 2 s clip with the bigger, more faithful
/// A14B model; anything else draws a new picture. (Owner, 8 Dec: Edit = Klein, Animate = 5B.)
#[derive(Debug, Clone, PartialEq)]
pub enum Job { Draw(String), Edit(String), QuickEdit(String), Animate(String), SlowAnimate(String), Video(String) }

pub fn parse(text: &str) -> Job {
    let t = text.trim();
    let starts = |p: &str| t.get(..p.len()).map(|x| x.eq_ignore_ascii_case(p)).unwrap_or(false);
    if starts("slow edit:") { Job::Edit(t[10..].trim().to_string()) }
    else if starts("quick edit:") { Job::QuickEdit(t[11..].trim().to_string()) }
    else if starts("edit:") { Job::QuickEdit(t[5..].trim().to_string()) }
    else if starts("slow animate:") { Job::SlowAnimate(t[13..].trim().to_string()) }
    else if starts("animate:") { Job::Animate(t[8..].trim().to_string()) }
    else if starts("video:") { Job::Video(t[6..].trim().to_string()) }
    else { Job::Draw(t.to_string()) }
}

/// A video asked for in plain words (Owner, 13 Dec: "when I ask it to make a video it never does").
#[derive(Debug, Clone, PartialEq)]
pub enum VideoAsk { New(String), Last }

/// Words for words-on-screen animations, which the Motion animator makes, not the video model.
const TEXTY: &[&str] = &["text", "title", "titles", "words", "intro", "trailer", "quote", "lyric", "lyrics", "typography",
    "caption", "captions", "slide", "slides", "pitch", "promo", "logo", "credits", "end card", "endcard"];

/// "make a video of a fox in the snow" -> New("a fox in the snow"); "turn it into a video", "animate this",
/// "make it move" -> Last (the most recent picture). Text animations ("a title intro video") are left to Motion.
pub fn video_request(text: &str) -> Option<VideoAsk> {
    let t = format!(" {} ", text.trim().to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
    if text.len() > 1000 || TEXTY.iter().any(|w| t.contains(&format!(" {w} "))) { return None; }
    let has = |w: &str| t.contains(&format!(" {w} "));
    let video_word = ["video", "videos", "clip", "movie", "film", "gif", "footage", "animation", "animate", "animated"].iter().any(|w| has(w));
    let moving = ["make it move", "make them move", "make this move", "bring it to life", "bring this to life"].iter().any(|p| t.contains(p));
    if !video_word && !moving { return None; }
    if ["how ", "what ", "why ", "which ", "where ", "who ", "when "].iter().any(|q| t.trim_start().starts_with(q)) { return None; }
    // "animation" alone ("make an animation for my channel") stays with Motion unless it says what it shows.
    let explicit = ["video", "videos", "clip", "movie", "film", "gif", "footage", "animate"].iter().any(|w| has(w)) || moving;
    for marker in [" of ", " showing ", " where ", " with ", " about "] {
        if let Some(i) = t.find(marker) {
            let subject = t[i + marker.len()..].trim().to_string();
            let refers = ["it", "this", "that", "them", "the picture", "this picture", "the last picture", "the image", "the photo", "my photo"]
                .iter().any(|r| subject == *r || subject.starts_with(&format!("{r} ")));
            if refers { return Some(VideoAsk::Last); }
            if marker == " with " || marker == " about " { if !explicit { return None; } continue; }
            if subject.split_whitespace().count() >= 2 { return Some(VideoAsk::New(text_after(text, marker.trim()))); }
        }
    }
    if moving || [" it ", " this ", " that ", " the picture ", " the image ", " the photo ", " my photo "].iter().any(|r| t.contains(r)) {
        return Some(VideoAsk::Last);
    }
    None
}

/// The Owner's own words after the first `marker` word (keeps their spelling and capitals).
fn text_after(text: &str, marker: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let i = words.iter().position(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case(marker)).unwrap_or(0);
    words[i + 1..].join(" ").trim_end_matches(['.', '!', '?']).to_string()
}

/// A short follow-up that changes the last picture: "make it night", "add a dog", "same but red".
pub fn edit_followup(text: &str) -> bool {
    let t = format!(" {} ", text.trim().to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
    if text.len() > 400 || text.split_whitespace().count() > 40 || picture_request(text).is_some() { return false; }
    if ["how ", "what ", "why ", "which ", "who ", "when ", "is ", "are ", "can you explain", "tell me"].iter().any(|q| t.trim_start().starts_with(q)) { return false; }
    const CUES: &[&str] = &[" make it ", " make him ", " make her ", " make them ", " make the ", " make everything ", " add ", " remove ",
        " change ", " turn it ", " turn the ", " turn him ", " turn her ", " now ", " but ", " instead ", " more ", " less ", " without ",
        " put ", " give it ", " give him ", " give her ", " same ", " replace ", " swap ", " darker ", " brighter ", " lighter ",
        " background ", " zoom ", " closer ", " bigger ", " smaller ", " get rid of ", " take out ", " fix ", " colour ", " color "];
    CUES.iter().any(|c| t.contains(c))
}

/// Plain words to Visual Design's own commands, using what came before (Owner, 13 Dec: "it forgets all
/// context"). `has_picture`: there is a last picture to change or animate. None: draw it as a new picture.
pub fn understand(text: &str, has_picture: bool) -> Option<String> {
    let t = text.trim();
    if !matches!(parse(t), Job::Draw(_)) { return None; }
    match video_request(t) {
        Some(VideoAsk::New(subject)) => return Some(format!("Video: {subject}")),
        Some(VideoAsk::Last) if has_picture => return Some(format!("Animate: {t}")),
        _ => {}
    }
    (has_picture && edit_followup(t)).then(|| format!("Edit: {t}"))
}

/// A picture request typed in the ATLAS chat ("draw a fox", "craete a photo of a monkey"). Returns what to
/// draw, so it goes to Visual Design instead of the chat model, which can't draw (Owner's test, 8 Dec).
/// Small typos in the first word are fine; "make a plan for the image folder" is not a picture.
pub fn picture_request(text: &str) -> Option<String> {
    const VERBS: &[&str] = &["create", "make", "draw", "generate", "paint", "render", "design"];
    const NOUNS: &[&str] = &["photo", "photograph", "picture", "pic", "image", "drawing", "painting", "illustration",
        "portrait", "wallpaper", "sketch", "artwork", "poster", "logo"];
    let t = text.trim();
    if t.len() > 2000 { return None; }
    let words: Vec<&str> = t.split_whitespace().collect();
    let clean = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let first = clean(words.first()?);
    let verb = *VERBS.iter().find(|v| first == **v || (v.len() >= 6 && first.len() >= 5 && edits(&first, v) <= 2))?;
    let mut rest = &words[1..];
    if rest.first().map(|w| ["me", "us"].contains(&clean(w).as_str())).unwrap_or(false) { rest = &rest[1..]; }
    if rest.first().map(|w| clean(w) == "up").unwrap_or(false) { return None; } // "draw up a plan"
    // The picture word must come early ("a photo of", "an image of", "a quick sketch of") with something after it.
    let noun_at = rest.iter().take(3).position(|w| { let w = clean(w); NOUNS.contains(&w.as_str()) || NOUNS.contains(&w.trim_end_matches('s')) });
    const NOT_A_PICTURE: &[&str] = &["folder", "folders", "file", "files", "size", "sizes", "format", "pipeline", "settings", "library", "upload"];
    let enough = |i: usize| rest.len() > i + 1 && !NOT_A_PICTURE.contains(&clean(rest[i + 1]).as_str());
    match noun_at {
        Some(i) if enough(i) => Some(rest.join(" ")),
        None if verb == "draw" || verb == "paint" => (rest.len() >= 2).then(|| rest.join(" ")),
        _ => None,
    }
}

/// Letters to change, add, remove or swap to turn `a` into `b` (swaps count once, so "craete" is 1 from "create").
fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() { d[i][0] = i; }
    for j in 0..=b.len() { d[0][j] = j; }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1); }
        }
    }
    d[a.len()][b.len()]
}

/// Finds the newest [[image:...]] in a list of message texts (newest last).
pub fn last_marker<'a>(texts: impl DoubleEndedIterator<Item = &'a str>) -> Option<String> {
    texts.rev().find_map(|t| t.split("[[image:").nth(1).and_then(|r| r.split("]]").next()).map(str::to_string))
}

/// Owner rule from the ATLAS spec: no sexual content, ever. A simple word check on the request;
/// the refusal is shown and audited.
const BLOCKED: &[&str] = &[
    "nude", "nudes", "naked", "nsfw", "porn", "porno", "pornographic", "sex", "sexual", "sexy", "erotic",
    "topless", "lingerie", "undressed", "undressing", "explicit", "hentai", "genitals", "nipples", "fetish",
];

pub fn check_prompt(prompt: &str) -> std::result::Result<(), String> {
    let lower = prompt.to_lowercase();
    let hit = lower.split(|c: char| !c.is_alphanumeric()).find(|w| BLOCKED.contains(w));
    match hit {
        Some(w) => Err(format!("The Visual Design Office won't make that (\"{w}\"): ATLAS never makes sexual images.")),
        None => Ok(()),
    }
}

/// ComfyUI API-format workflow for one Z-Image Turbo picture.
pub fn z_image_workflow(prompt: &str, seed: u64, width: u32, height: u32) -> serde_json::Value {
    serde_json::json!({
        "28": {"class_type": "UNETLoader", "inputs": {"unet_name": "z_image_turbo_bf16.safetensors", "weight_dtype": FAST_WEIGHTS}},
        "30": {"class_type": "CLIPLoader", "inputs": {"clip_name": "qwen_3_4b_fp8_mixed.safetensors", "type": "lumina2", "device": "default"}},
        "29": {"class_type": "VAELoader", "inputs": {"vae_name": "ae.safetensors"}},
        "11": {"class_type": "ModelSamplingAuraFlow", "inputs": {"model": ["28", 0], "shift": 3}},
        "27": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["30", 0], "text": prompt}},
        "33": {"class_type": "ConditioningZeroOut", "inputs": {"conditioning": ["27", 0]}},
        "13": {"class_type": "EmptySD3LatentImage", "inputs": {"width": width, "height": height, "batch_size": 1}},
        "3": {"class_type": "KSampler", "inputs": {"model": ["11", 0], "positive": ["27", 0], "negative": ["33", 0],
              "latent_image": ["13", 0], "seed": seed, "steps": 8, "cfg": 1, "sampler_name": "res_multistep",
              "scheduler": "simple", "denoise": 1}},
        "8": {"class_type": "VAEDecode", "inputs": {"samples": ["3", 0], "vae": ["29", 0]}},
        "9": {"class_type": "SaveImage", "inputs": {"images": ["8", 0], "filename_prefix": "atlas/visual"}},
    })
}

/// Qwen-Image-Edit 2511 (Q4_K_M GGUF, needs the ComfyUI-GGUF node), following the official ComfyUI
/// template without the Lightning LoRA: 40 steps, cfg 3, euler/simple, AuraFlow shift 3.1, CFGNorm 1.
/// `source` is a picture in ComfyUI's output folder (D:\ATLAS\media\images), e.g. "atlas/visual_00002_.png".
pub fn qwen_edit_workflow(source: &str, instruction: &str, seed: u64) -> serde_json::Value {
    serde_json::json!({
        "1": {"class_type": "UnetLoaderGGUF", "inputs": {"unet_name": "qwen-image-edit-2511-Q4_K_M.gguf"}},
        "2": {"class_type": "ModelSamplingAuraFlow", "inputs": {"model": ["1", 0], "shift": 3.1}},
        "3": {"class_type": "CFGNorm", "inputs": {"model": ["2", 0], "strength": 1}},
        "4": {"class_type": "CLIPLoader", "inputs": {"clip_name": "qwen_2.5_vl_7b_fp8_scaled.safetensors", "type": "qwen_image", "device": "default"}},
        "5": {"class_type": "VAELoader", "inputs": {"vae_name": "qwen_image_vae.safetensors"}},
        "6": {"class_type": "LoadImage", "inputs": {"image": format!("{source} [output]")}},
        "7": {"class_type": "FluxKontextImageScale", "inputs": {"image": ["6", 0]}},
        "8": {"class_type": "VAEEncode", "inputs": {"pixels": ["7", 0], "vae": ["5", 0]}},
        "9": {"class_type": "TextEncodeQwenImageEditPlus", "inputs": {"clip": ["4", 0], "vae": ["5", 0], "image1": ["7", 0], "prompt": instruction}},
        "10": {"class_type": "TextEncodeQwenImageEditPlus", "inputs": {"clip": ["4", 0], "vae": ["5", 0], "image1": ["7", 0], "prompt": ""}},
        "11": {"class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": {"conditioning": ["9", 0], "reference_latents_method": "index_timestep_zero"}},
        "12": {"class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": {"conditioning": ["10", 0], "reference_latents_method": "index_timestep_zero"}},
        "13": {"class_type": "KSampler", "inputs": {"model": ["3", 0], "positive": ["11", 0], "negative": ["12", 0], "latent_image": ["8", 0],
               "seed": seed, "steps": 40, "cfg": 3, "sampler_name": "euler", "scheduler": "simple", "denoise": 1}},
        "14": {"class_type": "VAEDecode", "inputs": {"samples": ["13", 0], "vae": ["5", 0]}},
        "15": {"class_type": "SaveImage", "inputs": {"images": ["14", 0], "filename_prefix": "atlas/edit"}},
    })
}

/// Wan 2.2 image-to-video (two GGUF experts: high noise for the first half of the steps, low noise
/// for the rest), following ComfyUI's template video_wan2_2_14B_i2v without the 4-step LoRA:
/// cfg 3.5, shift 5, euler/simple, 16 fps. `source` is a picture in D:\ATLAS\media\images.
pub fn wan_i2v_workflow(source: &str, motion: &str, seed: u64, frames: u32) -> serde_json::Value {
    const NEG: &str = "色调艳丽，过曝，静态，细节模糊不清，字幕，风格，作品，画作，画面，静止，整体发灰，最差质量，低质量，JPEG压缩残留，丑陋的，残缺的，多余的手指，画得不好的手部，画得不好的脸部，畸形的，毁容的，形态畸形的肢体，手指融合，静止不动的画面，杂乱的背景，三条腿，背景人很多，倒着走";
    let split = VIDEO_STEPS / 2;
    serde_json::json!({
        "1": {"class_type": "UnetLoaderGGUF", "inputs": {"unet_name": "Wan2.2-I2V-A14B-HighNoise-Q4_K_M.gguf"}},
        "2": {"class_type": "UnetLoaderGGUF", "inputs": {"unet_name": "Wan2.2-I2V-A14B-LowNoise-Q4_K_M.gguf"}},
        "3": {"class_type": "CLIPLoader", "inputs": {"clip_name": "umt5_xxl_fp8_e4m3fn_scaled.safetensors", "type": "wan", "device": "default"}},
        "4": {"class_type": "VAELoader", "inputs": {"vae_name": "wan_2.1_vae.safetensors"}},
        "5": {"class_type": "LoadImage", "inputs": {"image": format!("{source} [output]")}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["3", 0], "text": motion}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["3", 0], "text": NEG}},
        "8": {"class_type": "WanImageToVideo", "inputs": {"positive": ["6", 0], "negative": ["7", 0], "vae": ["4", 0], "start_image": ["5", 0],
              "width": VIDEO_SIZE, "height": VIDEO_SIZE, "length": frames, "batch_size": 1}},
        "9": {"class_type": "ModelSamplingSD3", "inputs": {"model": ["1", 0], "shift": 5.0}},
        "10": {"class_type": "ModelSamplingSD3", "inputs": {"model": ["2", 0], "shift": 5.0}},
        "11": {"class_type": "KSamplerAdvanced", "inputs": {"model": ["9", 0], "positive": ["8", 0], "negative": ["8", 1], "latent_image": ["8", 2],
               "add_noise": "enable", "noise_seed": seed, "steps": VIDEO_STEPS, "cfg": 3.5, "sampler_name": "euler", "scheduler": "simple",
               "start_at_step": 0, "end_at_step": split, "return_with_leftover_noise": "enable"}},
        "12": {"class_type": "KSamplerAdvanced", "inputs": {"model": ["10", 0], "positive": ["8", 0], "negative": ["8", 1], "latent_image": ["11", 0],
               "add_noise": "disable", "noise_seed": 0, "steps": VIDEO_STEPS, "cfg": 3.5, "sampler_name": "euler", "scheduler": "simple",
               "start_at_step": split, "end_at_step": 10000, "return_with_leftover_noise": "disable"}},
        "13": {"class_type": "VAEDecode", "inputs": {"samples": ["12", 0], "vae": ["4", 0]}},
        "14": {"class_type": "CreateVideo", "inputs": {"images": ["13", 0], "fps": 16}},
        "15": {"class_type": "SaveVideo", "inputs": {"video": ["14", 0], "filename_prefix": "atlas/clip", "format": "auto", "codec": "auto"}},
    })
}

/// FLUX.2 Klein 4B distilled, single-picture edit, following ComfyUI's template
/// image_flux2_klein_image_edit_4b_distilled: picture scaled to 1 MP and given as a reference latent,
/// 4 steps, cfg 1, euler, Flux2Scheduler. Output keeps the picture's size.
pub fn klein_edit_workflow(source: &str, instruction: &str, seed: u64) -> serde_json::Value {
    serde_json::json!({
        "70": {"class_type": "UNETLoader", "inputs": {"unet_name": "flux-2-klein-4b.safetensors", "weight_dtype": FAST_WEIGHTS}},
        "71": {"class_type": "CLIPLoader", "inputs": {"clip_name": "qwen_3_4b_fp4_flux2.safetensors", "type": "flux2", "device": "default"}},
        "72": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
        "76": {"class_type": "LoadImage", "inputs": {"image": format!("{source} [output]")}},
        "80": {"class_type": "ImageScaleToTotalPixels", "inputs": {"image": ["76", 0], "upscale_method": "nearest-exact", "megapixels": 1, "resolution_steps": 1}},
        "99": {"class_type": "GetImageSize", "inputs": {"image": ["80", 0]}},
        "122": {"class_type": "VAEEncode", "inputs": {"pixels": ["80", 0], "vae": ["72", 0]}},
        "74": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["71", 0], "text": instruction}},
        "82": {"class_type": "ConditioningZeroOut", "inputs": {"conditioning": ["74", 0]}},
        "123": {"class_type": "ReferenceLatent", "inputs": {"conditioning": ["74", 0], "latent": ["122", 0]}},
        "121": {"class_type": "ReferenceLatent", "inputs": {"conditioning": ["82", 0], "latent": ["122", 0]}},
        "63": {"class_type": "CFGGuider", "inputs": {"model": ["70", 0], "positive": ["123", 0], "negative": ["121", 0], "cfg": 1}},
        "61": {"class_type": "KSamplerSelect", "inputs": {"sampler_name": "euler"}},
        "62": {"class_type": "Flux2Scheduler", "inputs": {"steps": 4, "width": ["99", 0], "height": ["99", 1]}},
        "66": {"class_type": "EmptyFlux2LatentImage", "inputs": {"width": ["99", 0], "height": ["99", 1], "batch_size": 1}},
        "73": {"class_type": "RandomNoise", "inputs": {"noise_seed": seed}},
        "64": {"class_type": "SamplerCustomAdvanced", "inputs": {"noise": ["73", 0], "guider": ["63", 0], "sampler": ["61", 0], "sigmas": ["62", 0], "latent_image": ["66", 0]}},
        "65": {"class_type": "VAEDecode", "inputs": {"samples": ["64", 0], "vae": ["72", 0]}},
        "9": {"class_type": "SaveImage", "inputs": {"images": ["65", 0], "filename_prefix": "atlas/quickedit"}},
    })
}

/// Wan 2.2 TI2V 5B (Q8_0 GGUF on D:), following ComfyUI's template video_wan2_2_5B_ti2v:
/// shift 8, 20 steps, cfg 5, uni_pc/simple, Wan 2.2 VAE, 24 fps. 8 Dec test: 295 s for 5 s at 704x704.
pub fn wan5b_workflow(source: &str, motion: &str, seed: u64) -> serde_json::Value {
    const NEG: &str = "色调艳丽，过曝，静态，细节模糊不清，字幕，风格，作品，画作，画面，静止，整体发灰，最差质量，低质量，JPEG压缩残留，丑陋的，残缺的，多余的手指，画得不好的手部，画得不好的脸部，畸形的，毁容的，形态畸形的肢体，手指融合，静止不动的画面，杂乱的背景，三条腿，背景人很多，倒着走";
    serde_json::json!({
        "37": {"class_type": "UnetLoaderGGUF", "inputs": {"unet_name": "Wan2.2-TI2V-5B-Q8_0.gguf"}},
        "38": {"class_type": "CLIPLoader", "inputs": {"clip_name": "umt5_xxl_fp8_e4m3fn_scaled.safetensors", "type": "wan", "device": "default"}},
        "39": {"class_type": "VAELoader", "inputs": {"vae_name": "wan2.2_vae.safetensors"}},
        "56": {"class_type": "LoadImage", "inputs": {"image": format!("{source} [output]")}},
        "48": {"class_type": "ModelSamplingSD3", "inputs": {"model": ["37", 0], "shift": 8}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["38", 0], "text": motion}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["38", 0], "text": NEG}},
        "55": {"class_type": "Wan22ImageToVideoLatent", "inputs": {"vae": ["39", 0], "start_image": ["56", 0],
               "width": FAST_VIDEO_SIZE, "height": FAST_VIDEO_SIZE, "length": FAST_VIDEO_FRAMES, "batch_size": 1}},
        "3": {"class_type": "KSampler", "inputs": {"model": ["48", 0], "positive": ["6", 0], "negative": ["7", 0], "latent_image": ["55", 0],
              "seed": seed, "steps": 20, "cfg": 5, "sampler_name": "uni_pc", "scheduler": "simple", "denoise": 1}},
        "8": {"class_type": "VAEDecode", "inputs": {"samples": ["3", 0], "vae": ["39", 0]}},
        "57": {"class_type": "CreateVideo", "inputs": {"images": ["8", 0], "fps": 24}},
        "58": {"class_type": "SaveVideo", "inputs": {"video": ["57", 0], "filename_prefix": "atlas/clip", "format": "auto", "codec": "auto"}},
    })
}

/// The Video Production Office's director: turns the Owner's request into Wan 2.2 prompts, one per
/// 5-second piece (Owner, 8 Dec: "improve the systems that make and plan the videos").
pub fn director_system_prompt(pieces: u32) -> String {
    format!("You are the director in the Video Production Office of ATLAS. You write prompts for the Wan 2.2 image-to-video model, \
which animates one still picture. Rules: describe what is in the picture and the motion the Owner asked for; keep the same subject, \
style, colours and lighting; one continuous shot with no cuts and no new characters unless asked; say what moves, how fast, and what \
the camera does (static, slow push in, slow pan left, gentle orbit...); 40 to 70 words each, plain English, present tense. \
Nothing sexual, ever. Reply with ONLY a JSON array of exactly {pieces} string(s), one per 5-second segment in order; each segment \
continues smoothly from the end of the one before.")
}

/// The director's reply as exactly `n` prompts, or None (then the Owner's own words are used).
pub fn parse_shots(reply: &str, n: u32) -> Option<Vec<String>> {
    let (a, b) = (reply.find('[')?, reply.rfind(']')?);
    if b <= a { return None; }
    let v: Vec<String> = serde_json::from_str(&reply[a..=b]).ok()?;
    let v: Vec<String> = v.into_iter().map(|x| x.trim().to_string()).collect();
    let ok = v.len() == n as usize && v.iter().all(|x| x.len() >= 10 && x.len() <= 1200 && check_prompt(x).is_ok());
    ok.then_some(v)
}

/// Clip settings chosen in the Visual Design prompt bar (Owner, 8 Dec).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoQuality { Fast, Hd, Faithful }

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct VideoOpts {
    pub quality: VideoQuality, pub seconds: u32,
    /// NVIDIA RTX Video Super Resolution after generation (Owner approved the node, 8 Dec).
    #[serde(default)] pub sharpen: bool,
    /// NVIDIA RTX Video Frame Generation: doubles the frame rate (24 -> 48 fps).
    #[serde(default)] pub smooth: bool,
}
impl Default for VideoOpts { fn default() -> Self { VideoOpts { quality: VideoQuality::Fast, seconds: 5, sharpen: false, smooth: false } } }

/// All upscaled frames are held in RAM at once (float32 RGB), so the upscale is sized to fit this budget.
/// 8 Dec: 3x of a 5 s Fast clip (121 x 2112^2, ~6.5 GB) ran fine with 8 GB still free.
pub const SHARPEN_BUDGET_BYTES: f64 = 6.5e9;

/// Measured on the RTX 5060 Ti, 8 Dec: first 5 s piece (includes loading) and each extra chained piece.
/// Fast: 5 s = 301 s, 10 s chain = 508 s. HD: 5 s = 620 s, 10 s chain = 1241 s.
pub const FAST_MIN_PER_5S: f64 = 5.0;
pub const FAST_MIN_EXTRA_5S: f64 = 3.5;
pub const HD_MIN_PER_5S: f64 = 10.5;
pub const HD_MIN_EXTRA_5S: f64 = 10.2;
/// Faithful (A14B, 16 fps): 2 s measured at 11.2 min; longer is estimated (attention grows faster than length).
pub const FAITHFUL_MIN_2S: f64 = 11.2;
/// HD keeps the picture square (no cropping) at about the pixel count of 720p.
pub const HD_SIZE: u32 = 960;

impl VideoOpts {
    /// Checks the choice; Faithful (the big model) only does single clips of 2-5 s.
    pub fn check(&self) -> std::result::Result<(), String> {
        match self.quality {
            VideoQuality::Faithful if !(2..=5).contains(&self.seconds) => Err("Faithful clips are 2 to 5 seconds.".into()),
            // HD 10 s chain left 3.2 GB of 34 GB RAM free while joining (8 Dec); 15-20 s would hold twice the frames.
            VideoQuality::Hd if !(2..=10).contains(&self.seconds) => Err("HD clips are 2 to 10 seconds.".into()),
            _ if !(2..=20).contains(&self.seconds) => Err("Clips are 2 to 20 seconds.".into()),
            _ => Ok(()),
        }
    }
    /// 5-second pieces chained together (Fast/HD over 5 s), else 1.
    pub fn pieces(&self) -> u32 { if self.quality != VideoQuality::Faithful && self.seconds > 5 { self.seconds.div_ceil(5) } else { 1 } }
    /// Length actually made: chains are whole 5 s pieces.
    pub fn real_seconds(&self) -> u32 { if self.pieces() > 1 { self.pieces() * 5 } else { self.seconds } }
    pub fn estimate_minutes(&self) -> f64 {
        let s = self.real_seconds() as f64;
        // RTX steps measured 8 Dec: 3x upscale of 5 s = 37 s, 2x upscale + 48 fps = 16 s.
        let rtx = (if self.sharpen { 0.7 } else { 0.0 } + if self.smooth { 0.3 } else { 0.0 }) * (s / 5.0).max(1.0);
        rtx + match self.quality {
            VideoQuality::Fast if self.pieces() > 1 => FAST_MIN_PER_5S + FAST_MIN_EXTRA_5S * (self.pieces() - 1) as f64,
            VideoQuality::Hd if self.pieces() > 1 => HD_MIN_PER_5S + HD_MIN_EXTRA_5S * (self.pieces() - 1) as f64,
            VideoQuality::Fast => (FAST_MIN_PER_5S * s / 5.0).max(2.0),
            VideoQuality::Hd => (HD_MIN_PER_5S * s / 5.0).max(4.0),
            VideoQuality::Faithful => FAITHFUL_MIN_2S * (s / 2.0).powf(1.25),
        }
    }

    /// Adds the RTX steps after `images` and the video encode. Returns nothing; writes nodes "rtx_sr", "rtx_fg", "57", "58".
    fn finish(&self, w: &mut serde_json::Value, images: serde_json::Value) {
        let o = w.as_object_mut().unwrap();
        let (_, _, fps) = self.base();
        let mut img = images;
        let s = self.sharpen_scale();
        if s > 0.0 {
            o.insert("rtx_sr".into(), serde_json::json!({"class_type": "RTXVideoSuperResolution", "inputs": {"images": img,
                "resize_type": "scale by multiplier", "resize_type.scale": s, "quality": "ULTRA", "strength": 1.0, "image_encoding": "8-bit RGB"}}));
            img = serde_json::json!(["rtx_sr", 0]);
        }
        if self.smooth {
            o.insert("rtx_fg".into(), serde_json::json!({"class_type": "RTXVideoFrameGeneration", "inputs": {"images": img,
                "generation_type": "frame rate multiplier", "generation_type.multiplier": 2, "mode": "HIGH",
                "automatic_shot_change_detection": true, "shot_change": false, "image_encoding": "8-bit RGB"}}));
            img = serde_json::json!(["rtx_fg", 0]);
        }
        o.insert("57".into(), serde_json::json!({"class_type": "CreateVideo", "inputs": {"images": img, "fps": if self.smooth { fps * 2 } else { fps }}}));
        o.insert("58".into(), serde_json::json!({"class_type": "SaveVideo", "inputs": {"video": ["57", 0], "filename_prefix": "atlas/clip", "format": "auto", "codec": "auto"}}));
    }
    /// Frames, size and fps of the generated clip before any RTX step.
    pub fn base(&self) -> (u32, u32, u32) {
        match self.quality {
            VideoQuality::Faithful => (16 * self.seconds + 1, VIDEO_SIZE, 16),
            q => {
                let size = if q == VideoQuality::Hd { HD_SIZE } else { FAST_VIDEO_SIZE };
                let frames = if self.pieces() > 1 { 121 + 120 * (self.pieces() - 1) } else { 24 * self.seconds + 1 };
                (frames, size, 24)
            }
        }
    }
    /// RTX upscale factor (0 = none): up to 3x, in 0.25 steps, sized so the frames fit SHARPEN_BUDGET_BYTES.
    pub fn sharpen_scale(&self) -> f64 {
        if !self.sharpen { return 0.0; }
        let (frames, size, _) = self.base();
        let frames = frames as f64 * if self.smooth { 2.0 } else { 1.0 };
        let fit = (SHARPEN_BUDGET_BYTES / (frames * (size as f64).powi(2) * 12.0)).sqrt();
        let s = (fit.min(3.0) * 4.0).floor() / 4.0;
        if s < 1.25 { 0.0 } else { s }
    }
    /// What comes out: (width = height, fps).
    pub fn output(&self) -> (u32, u32) {
        let (_, size, fps) = self.base();
        let s = self.sharpen_scale();
        let size = if s > 0.0 { ((size as f64 * s / 8.0).round() * 8.0) as u32 } else { size };
        (size, if self.smooth { fps * 2 } else { fps })
    }
    pub fn model_label(&self) -> &'static str {
        match self.quality { VideoQuality::Fast => "Wan 2.2 5B · Fast", VideoQuality::Hd => "Wan 2.2 5B · HD", VideoQuality::Faithful => "Wan 2.2 A14B · Faithful" }
    }
}

/// Wan 2.2 5B clip of any length: one piece up to 5 s; longer clips are 5 s pieces where each piece starts
/// from the previous piece's last frame, joined into one video (the repeated first frame is dropped).
/// One ComfyUI job, so the model loads once. Settings from template video_wan2_2_5B_ti2v.
pub fn wan5b_clip_workflow(source: &str, motion: &str, seed: u64, size: u32, seconds: u32) -> serde_json::Value {
    wan5b_clip_workflow_rtx(source, &[motion.to_string()], seed, size, seconds, VideoOpts::default())
}

/// Same, with the RTX sharpen/smooth settings taken from `opts_rtx`.
pub fn wan5b_clip_workflow_rtx(source: &str, shots: &[String], seed: u64, size: u32, seconds: u32, opts_rtx: VideoOpts) -> serde_json::Value {
    let shot = |k: usize| shots.get(k).or(shots.first()).map(String::as_str).unwrap_or("").to_string();
    const NEG: &str = "色调艳丽，过曝，静态，细节模糊不清，字幕，风格，作品，画作，画面，静止，整体发灰，最差质量，低质量，JPEG压缩残留，丑陋的，残缺的，多余的手指，画得不好的手部，画得不好的脸部，畸形的，毁容的，形态畸形的肢体，手指融合，静止不动的画面，杂乱的背景，三条腿，背景人很多，倒着走";
    let opts = VideoOpts { quality: VideoQuality::Fast, seconds, ..VideoOpts::default() };
    let pieces = opts.pieces();
    let frames = if pieces > 1 { 121 } else { 24 * seconds + 1 };
    let mut w = serde_json::json!({
        "37": {"class_type": "UnetLoaderGGUF", "inputs": {"unet_name": "Wan2.2-TI2V-5B-Q8_0.gguf"}},
        "38": {"class_type": "CLIPLoader", "inputs": {"clip_name": "umt5_xxl_fp8_e4m3fn_scaled.safetensors", "type": "wan", "device": "default"}},
        "39": {"class_type": "VAELoader", "inputs": {"vae_name": "wan2.2_vae.safetensors"}},
        "56": {"class_type": "LoadImage", "inputs": {"image": format!("{source} [output]")}},
        "48": {"class_type": "ModelSamplingSD3", "inputs": {"model": ["37", 0], "shift": 8}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["38", 0], "text": shot(0)}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["38", 0], "text": NEG}},
    });
    let o = w.as_object_mut().unwrap();
    let mut start = serde_json::json!(["56", 0]);
    let mut joined = serde_json::Value::Null;
    for k in 0..pieces {
        o.insert(format!("lat{k}"), serde_json::json!({"class_type": "Wan22ImageToVideoLatent", "inputs": {"vae": ["39", 0], "start_image": start,
            "width": size, "height": size, "length": frames, "batch_size": 1}}));
        // Shot list: each piece gets its own prompt from the director.
        let pos = if k == 0 { serde_json::json!(["6", 0]) } else {
            o.insert(format!("p{k}"), serde_json::json!({"class_type": "CLIPTextEncode", "inputs": {"clip": ["38", 0], "text": shot(k as usize)}}));
            serde_json::json!([format!("p{k}"), 0])
        };
        o.insert(format!("ks{k}"), serde_json::json!({"class_type": "KSampler", "inputs": {"model": ["48", 0], "positive": pos, "negative": ["7", 0],
            "latent_image": [format!("lat{k}"), 0], "seed": seed + k as u64, "steps": 20, "cfg": 5, "sampler_name": "uni_pc", "scheduler": "simple", "denoise": 1}}));
        // HD frames decoded in one go peaked at 34 GB (PC has 34 GB): decode HD in tiles (ComfyUI defaults), 8 Dec.
        let dec = if size >= HD_SIZE {
            serde_json::json!({"class_type": "VAEDecodeTiled", "inputs": {"samples": [format!("ks{k}"), 0], "vae": ["39", 0],
                "tile_size": 512, "overlap": 64, "temporal_size": 64, "temporal_overlap": 8}})
        } else { serde_json::json!({"class_type": "VAEDecode", "inputs": {"samples": [format!("ks{k}"), 0], "vae": ["39", 0]}}) };
        o.insert(format!("dec{k}"), dec);
        if k + 1 < pieces {
            o.insert(format!("last{k}"), serde_json::json!({"class_type": "ImageFromBatch", "inputs": {"image": [format!("dec{k}"), 0], "batch_index": frames - 1, "length": 1}}));
            // Colour lock: the next piece starts from the last frame with its colours matched back to the
            // original picture, so colour drift doesn't build up piece after piece (core ColorTransfer node).
            o.insert(format!("lock{k}"), serde_json::json!({"class_type": "ColorTransfer", "inputs": {"image_target": [format!("last{k}"), 0],
                "image_ref": ["56", 0], "method": "reinhard_lab", "source_stats": "per_frame", "strength": 1.0}}));
            start = serde_json::json!([format!("lock{k}"), 0]);
        }
        joined = if k == 0 { serde_json::json!(["dec0", 0]) } else {
            o.insert(format!("tail{k}"), serde_json::json!({"class_type": "ImageFromBatch", "inputs": {"image": [format!("dec{k}"), 0], "batch_index": 1, "length": frames - 1}}));
            o.insert(format!("join{k}"), serde_json::json!({"class_type": "ImageBatch", "inputs": {"image1": joined, "image2": [format!("tail{k}"), 0]}}));
            serde_json::json!([format!("join{k}"), 0])
        };
    }
    VideoOpts { quality: if size >= HD_SIZE { VideoQuality::Hd } else { VideoQuality::Fast }, seconds, ..opts_rtx }.finish(&mut w, joined);
    w
}

#[derive(Debug, Clone)]
pub struct Image {
    /// Path inside D:\ATLAS\media\images, e.g. "atlas/visual_00003_.png".
    pub file: String,
    pub seconds: f64,
    pub seed: u64,
    /// Which model made it (Z-Image Turbo or Qwen-Image-Edit).
    pub model: &'static str,
}

/// In chat text a picture is written as [[image:<file>]] and a clip as [[video:<file>]]; the app shows them.
pub fn marker(file: &str) -> String {
    if file.to_ascii_lowercase().ends_with(".mp4") { format!("[[video:{file}]]") } else { format!("[[image:{file}]]") }
}

pub fn new_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64 % 1_000_000_000_000).unwrap_or(1)
}

/// Draws a new picture (Z-Image Turbo, up to 5 minutes).
pub fn generate(endpoint: &str, prompt: &str, seed: u64) -> Result<Image> {
    generate_with(endpoint, prompt, seed, false)
}

/// Quality "Best" (the box's setting): full-size weights, and new pictures at 1280 x 1280 instead of 1024.
pub const BEST_SIZE: u32 = 1280;

pub fn z_image_workflow_q(prompt: &str, seed: u64, best: bool) -> serde_json::Value {
    let size = if best { BEST_SIZE } else { 1024 };
    let mut w = z_image_workflow(prompt, seed, size, size);
    if best { w["28"]["inputs"]["weight_dtype"] = "default".into(); }
    w
}

pub fn generate_with(endpoint: &str, prompt: &str, seed: u64, best: bool) -> Result<Image> {
    run(endpoint, z_image_workflow_q(prompt, seed, best), seed, 300, MODEL)
}

/// A background picture for an animation scene (Motion, 9 Dec), drawn in the animation's shape.
/// The caller checks the description with `check_prompt` first, like every other picture.
pub fn generate_sized(endpoint: &str, prompt: &str, seed: u64, width: u32, height: u32) -> Result<Image> {
    check_prompt(prompt).map_err(AtlasError::Invalid)?;
    run(endpoint, z_image_workflow(prompt, seed, width, height), seed, 300, MODEL)
}

/// Edits an existing ATLAS picture (Qwen-Image-Edit, slower: up to 15 minutes).
pub fn edit(endpoint: &str, source: &str, instruction: &str, seed: u64) -> Result<Image> {
    if source.contains("..") || source.contains(':') || source.starts_with(['/', '\\']) {
        return Err(AtlasError::Invalid("not an ATLAS picture".into()));
    }
    run(endpoint, qwen_edit_workflow(source, instruction, seed), seed, 900, EDIT_MODEL)
}

/// Edits an existing ATLAS picture fast (FLUX.2 Klein 4B, usually under a minute).
pub fn quick_edit(endpoint: &str, source: &str, instruction: &str, seed: u64) -> Result<Image> {
    quick_edit_with(endpoint, source, instruction, seed, false)
}

/// `quick_edit`; with `best`, Klein uses its full-size weights.
pub fn quick_edit_with(endpoint: &str, source: &str, instruction: &str, seed: u64, best: bool) -> Result<Image> {
    if source.contains("..") || source.contains(':') || source.starts_with(['/', '\\']) {
        return Err(AtlasError::Invalid("not an ATLAS picture".into()));
    }
    let mut w = klein_edit_workflow(source, instruction, seed);
    if best { w["70"]["inputs"]["weight_dtype"] = "default".into(); }
    run(endpoint, w, seed, 300, QUICK_EDIT_MODEL)
}

/// Turns an ATLAS picture into a clip with the Owner's chosen quality and length.
pub fn animate_with(endpoint: &str, source: &str, shots: &[String], seed: u64, opts: VideoOpts) -> Result<Image> {
    if shots.is_empty() { return Err(AtlasError::Invalid("no shot to animate".into())); }
    if source.contains("..") || source.contains(':') || source.starts_with(['/', '\\']) {
        return Err(AtlasError::Invalid("not an ATLAS picture".into()));
    }
    opts.check().map_err(AtlasError::Invalid)?;
    let timeout = (opts.estimate_minutes() * 60.0 * 2.0) as u64 + 600;
    let wf = match opts.quality {
        VideoQuality::Fast => wan5b_clip_workflow_rtx(source, shots, seed, FAST_VIDEO_SIZE, opts.seconds, opts),
        VideoQuality::Hd => wan5b_clip_workflow_rtx(source, shots, seed, HD_SIZE, opts.seconds, opts),
        VideoQuality::Faithful => {
            let mut w = wan_i2v_workflow(source, &shots[0], seed, 16 * opts.seconds + 1);
            if opts.sharpen || opts.smooth {
                let o = w.as_object_mut().unwrap(); o.remove("14"); o.remove("15");
                opts.finish(&mut w, serde_json::json!(["13", 0]));
            }
            w
        }
    };
    run(endpoint, wf, seed, timeout, opts.model_label())
}

/// Turns an ATLAS picture into a 5-second clip (Wan 2.2 5B; about 5 minutes, up to 20).
pub fn animate_fast(endpoint: &str, source: &str, motion: &str, seed: u64) -> Result<Image> {
    if source.contains("..") || source.contains(':') || source.starts_with(['/', '\\']) {
        return Err(AtlasError::Invalid("not an ATLAS picture".into()));
    }
    run(endpoint, wan5b_workflow(source, motion, seed), seed, 1200, FAST_VIDEO_MODEL)
}

/// Turns an ATLAS picture into a 2-second clip (Wan 2.2 A14B; slow: about 12 minutes, up to 30).
pub fn animate(endpoint: &str, source: &str, motion: &str, seed: u64) -> Result<Image> {
    if source.contains("..") || source.contains(':') || source.starts_with(['/', '\\']) {
        return Err(AtlasError::Invalid("not an ATLAS picture".into()));
    }
    run(endpoint, wan_i2v_workflow(source, motion, seed, VIDEO_FRAMES), seed, 1800, VIDEO_MODEL)
}

/// Incognito (Owner, 8 Dec): pictures and clips go to the "incognito" folder, which is never backed
/// up and is deleted when incognito ends.
static INCOGNITO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const INCOGNITO_FOLDER: &str = "incognito";
pub fn set_incognito(on: bool) { INCOGNITO.store(on, std::sync::atomic::Ordering::SeqCst); }

/// Sends every SaveImage/SaveVideo node's output to the incognito folder while incognito is on.
fn with_output_folder(mut workflow: serde_json::Value, incognito: bool) -> serde_json::Value {
    if !incognito { return workflow; }
    if let Some(nodes) = workflow.as_object_mut() {
        for node in nodes.values_mut() {
            if let Some(p) = node["inputs"]["filename_prefix"].as_str() {
                let name = p.rsplit('/').next().unwrap_or(p).to_string();
                node["inputs"]["filename_prefix"] = format!("{INCOGNITO_FOLDER}/{name}").into();
            }
        }
    }
    workflow
}

/// Sends a workflow to ComfyUI and waits for the saved picture.
fn run(endpoint: &str, workflow: serde_json::Value, seed: u64, timeout_secs: u64, model: &'static str) -> Result<Image> {
    crate::models::validate_endpoint(endpoint)?;
    let workflow = with_output_folder(workflow, INCOGNITO.load(std::sync::atomic::Ordering::SeqCst));
    let base = endpoint.trim_end_matches('/');
    let err = |e: String| AtlasError::Invalid(format!("image server: {e}"));
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).build().into();
    let t0 = std::time::Instant::now();
    let v: serde_json::Value = agent.post(&format!("{base}/prompt"))
        .send_json(&serde_json::json!({ "prompt": workflow }))
        .map_err(|e| err(e.to_string()))?.body_mut().read_json().map_err(|e| err(e.to_string()))?;
    let id = v["prompt_id"].as_str().ok_or_else(|| err(format!("rejected: {v}")))?.to_string();
    loop {
        if t0.elapsed().as_secs() > timeout_secs { return Err(err(format!("took longer than {} minutes", timeout_secs / 60))); }
        std::thread::sleep(std::time::Duration::from_millis(700));
        let h: serde_json::Value = agent.get(&format!("{base}/history/{id}")).call().map_err(|e| err(e.to_string()))?
            .body_mut().read_json().map_err(|e| err(e.to_string()))?;
        let Some(job) = h.get(&id) else { continue };
        if job["status"]["status_str"] == "error" { return Err(err(format!("failed: {}", job["status"]["messages"]))); }
        if job["status"]["completed"] != true { continue; }
        let img = job["outputs"].as_object().into_iter().flat_map(|o| o.values())
            .flat_map(|o| o["images"].as_array().cloned().unwrap_or_default()).next()
            .ok_or_else(|| err("finished without a picture".into()))?;
        let sub = img["subfolder"].as_str().unwrap_or("");
        let name = img["filename"].as_str().ok_or_else(|| err("no file name".into()))?;
        let file = if sub.is_empty() { name.to_string() } else { format!("{sub}/{name}") };
        return Ok(Image { file, seconds: t0.elapsed().as_secs_f64(), seed, model });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_words_become_videos_and_edits() {
        use super::*;
        assert_eq!(video_request("make a video of a fox running through snow"), Some(VideoAsk::New("a fox running through snow".into())));
        assert_eq!(video_request("Can you make a clip of the Lake District at sunset"), Some(VideoAsk::New("the Lake District at sunset".into())));
        assert_eq!(video_request("turn it into a video"), Some(VideoAsk::Last));
        assert_eq!(video_request("make a video of it"), Some(VideoAsk::Last));
        assert_eq!(video_request("animate this"), Some(VideoAsk::Last));
        assert_eq!(video_request("make it move"), Some(VideoAsk::Last));
        assert_eq!(video_request("make a text animation for my game Night Signal"), None);
        assert_eq!(video_request("make a title intro video for my channel"), None);
        assert_eq!(video_request("how do I make a video on my phone"), None);
        assert_eq!(video_request("what is the formula for kinetic energy"), None);
        assert_eq!(understand("make it night time", true), Some("Edit: make it night time".into()));
        assert_eq!(understand("add a dog on the table", true), Some("Edit: add a dog on the table".into()));
        assert_eq!(understand("same but in the snow", true), Some("Edit: same but in the snow".into()));
        assert_eq!(understand("make it night time", false), None);
        assert_eq!(understand("draw a castle", true), None);
        assert_eq!(understand("why is it so dark?", true), None);
        assert_eq!(understand("Edit: add snow", true), None);
        assert_eq!(understand("now animate it", true), Some("Animate: now animate it".into()));
        assert_eq!(understand("make a video of a dragon over Bristol", false), Some("Video: a dragon over Bristol".into()));
        assert_eq!(parse("Video: a dragon"), Job::Video("a dragon".into()));
    }

    use super::*;
    #[test]
    fn incognito_pictures_go_to_their_own_folder() {
        let w = with_output_folder(z_image_workflow("a fox", 1, 1024, 1024), true);
        assert_eq!(w["9"]["inputs"]["filename_prefix"], "incognito/visual");
        assert_eq!(with_output_folder(z_image_workflow("a fox", 1, 1024, 1024), false)["9"]["inputs"]["filename_prefix"], "atlas/visual");
    }
    #[test]
    fn best_quality_uses_full_weights_and_a_bigger_picture() {
        let fast = z_image_workflow_q("a fox", 1, false);
        assert_eq!(fast["28"]["inputs"]["weight_dtype"], FAST_WEIGHTS);
        assert_eq!(fast["13"]["inputs"]["width"], 1024);
        let best = z_image_workflow_q("a fox", 1, true);
        assert_eq!(best["28"]["inputs"]["weight_dtype"], "default");
        assert_eq!((best["13"]["inputs"]["width"].as_u64(), best["13"]["inputs"]["height"].as_u64()), (Some(1280), Some(1280)));
    }
    #[test]
    fn spots_picture_requests_in_chat() {
        assert_eq!(picture_request("craete a photo of a monkey and a tenis ball").as_deref(), Some("a photo of a monkey and a tenis ball"));
        assert_eq!(picture_request("Draw a fox in the snow").as_deref(), Some("a fox in the snow"));
        assert_eq!(picture_request("make me a picture of Bristol at night").as_deref(), Some("a picture of Bristol at night"));
        assert_eq!(picture_request("Generate an image: a red car").as_deref(), Some("an image: a red car"));
        assert_eq!(picture_request("create a logo for Robotics Club").as_deref(), Some("a logo for Robotics Club"));
        for not in ["Create a project brief for Vol. 3 Storage", "make a plan for the image folder", "draw up a plan",
            "generate a report on image sizes", "create an image", "write a photo essay", "what's a good photo of you?", "??",
            "take a photo of me", "make a list"] {
            assert_eq!(picture_request(not), None, "{not}");
        }
    }
    #[test]
    fn blocks_sexual_requests_only() {
        assert!(check_prompt("A red fox in the snow").is_ok());
        assert!(check_prompt("Essex countryside at dawn").is_ok()); // "sex" inside a word is fine
        assert!(check_prompt("a NAKED person").is_err());
        assert!(check_prompt("nsfw art").is_err());
    }
    #[test]
    fn edit_prefix_and_last_picture() {
        assert_eq!(parse("Edit: make it night"), Job::QuickEdit("make it night".into()));
        assert_eq!(parse("edit:snow"), Job::QuickEdit("snow".into()));
        assert_eq!(parse("Slow edit: snow"), Job::Edit("snow".into()));
        assert_eq!(parse("Editorial office at dawn"), Job::Draw("Editorial office at dawn".into()));
        let msgs = ["hi", "[[image:atlas/visual_00001_.png]]\nZ-Image", "nice", "[[image:atlas/edit_00001_.png]]\nQwen", "thanks"];
        assert_eq!(last_marker(msgs.iter().copied()), Some("atlas/edit_00001_.png".into()));
        assert_eq!(last_marker(["no pictures"].iter().copied()), None);
        let w = qwen_edit_workflow("atlas/visual_00002_.png", "snow", 5);
        assert_eq!(w["6"]["inputs"]["image"], "atlas/visual_00002_.png [output]");
        assert_eq!(w["13"]["inputs"]["steps"], 40);
        assert!(edit("http://127.0.0.1:1", "../../system/atlas.db", "x", 1).is_err());
    }

    #[test]
    fn quick_edit_prefix_and_workflow() {
        assert_eq!(parse("Quick edit: add snow"), Job::QuickEdit("add snow".into()));
        assert_eq!(parse("quick edit:x"), Job::QuickEdit("x".into()));
        assert_eq!(parse("Edit: add snow"), Job::QuickEdit("add snow".into()));
        let w = klein_edit_workflow("atlas/edit_00001_.png", "add snow", 4);
        assert_eq!(w["76"]["inputs"]["image"], "atlas/edit_00001_.png [output]");
        assert_eq!(w["62"]["inputs"]["steps"], 4);
        assert_eq!(w["63"]["inputs"]["cfg"], 1);
        assert_eq!(w["73"]["inputs"]["noise_seed"], 4);
        assert!(quick_edit("http://127.0.0.1:1", "../x.png", "x", 1).is_err());
    }

    #[test]
    fn animate_prefix_workflow_and_marker() {
        assert_eq!(parse("Animate: mist drifting"), Job::Animate("mist drifting".into()));
        assert_eq!(parse("Slow animate: mist"), Job::SlowAnimate("mist".into()));
        let f = wan5b_workflow("atlas/a.png", "mist", 3);
        assert_eq!(f["55"]["inputs"]["length"], 121);
        assert_eq!(f["3"]["inputs"]["cfg"], 5);
        assert_eq!(f["3"]["inputs"]["seed"], 3);
        assert!(animate_fast("http://127.0.0.1:1", "..\\x.png", "x", 1).is_err());
        assert_eq!(parse("animate:"), Job::Animate("".into()));
        assert_eq!(parse("Animated fox in a box"), Job::Draw("Animated fox in a box".into()));
        let w = wan_i2v_workflow("atlas/visual_00002_.png", "push in", 9, VIDEO_FRAMES);
        assert_eq!(w["5"]["inputs"]["image"], "atlas/visual_00002_.png [output]");
        assert_eq!(w["8"]["inputs"]["length"], 33);
        assert_eq!(w["11"]["inputs"]["end_at_step"], 10);
        assert_eq!(w["12"]["inputs"]["start_at_step"], 10);
        assert_eq!(w["11"]["inputs"]["noise_seed"], 9);
        assert_eq!(marker("atlas/clip_00001_.mp4"), "[[video:atlas/clip_00001_.mp4]]");
        assert_eq!(marker("atlas/visual_00001_.png"), "[[image:atlas/visual_00001_.png]]");
        // A clip is never the "last picture" to edit or animate.
        assert_eq!(last_marker(["[[image:atlas/a.png]]", "[[video:atlas/clip_00001_.mp4]]"].iter().copied()), Some("atlas/a.png".into()));
        assert!(animate("http://127.0.0.1:1", "C:/Windows/x.png", "x", 1).is_err());
    }

    #[test]
    fn clip_options_lengths_and_chains() {
        let f = |q, s| VideoOpts { quality: q, seconds: s, ..VideoOpts::default() };
        assert!(f(VideoQuality::Fast, 20).check().is_ok() && f(VideoQuality::Hd, 10).check().is_ok() && f(VideoQuality::Hd, 15).check().is_err());
        assert!(f(VideoQuality::Faithful, 10).check().is_err() && f(VideoQuality::Fast, 30).check().is_err() && f(VideoQuality::Fast, 1).check().is_err());
        assert_eq!(f(VideoQuality::Fast, 5).pieces(), 1);
        assert_eq!(f(VideoQuality::Fast, 10).pieces(), 2);
        assert_eq!(f(VideoQuality::Hd, 12).real_seconds(), 15);
        assert!(f(VideoQuality::Hd, 5).estimate_minutes() > f(VideoQuality::Fast, 5).estimate_minutes());
        // One piece: 121 frames, no joins.
        let one = wan5b_clip_workflow("atlas/a.png", "m", 1, 704, 5);
        assert_eq!(one["lat0"]["inputs"]["length"], 121);
        assert!(one.get("join1").is_none() && one["57"]["inputs"]["images"] == serde_json::json!(["dec0", 0]));
        assert_eq!(wan5b_clip_workflow("atlas/a.png", "m", 1, 704, 2)["lat0"]["inputs"]["length"], 49);
        // Three pieces: each starts from the previous last frame; joins drop the repeated first frame.
        let three = wan5b_clip_workflow("atlas/a.png", "m", 7, 960, 15);
        assert_eq!(three["lat1"]["inputs"]["start_image"], serde_json::json!(["lock0", 0]));
        assert_eq!(three["lat2"]["inputs"]["start_image"], serde_json::json!(["lock1", 0]));
        assert_eq!(three["lock1"]["inputs"]["image_target"], serde_json::json!(["last1", 0]));
        assert_eq!(three["last0"]["inputs"]["batch_index"], 120);
        assert_eq!(three["tail2"]["inputs"]["batch_index"], 1);
        assert_eq!(three["57"]["inputs"]["images"], serde_json::json!(["join2", 0]));
        assert_eq!(three["ks2"]["inputs"]["seed"], 9);
        assert_eq!(three["lat0"]["inputs"]["width"], 960);
        assert_eq!(three["dec0"]["class_type"], "VAEDecodeTiled");
        assert_eq!(one["dec0"]["class_type"], "VAEDecode");
        assert_eq!(wan_i2v_workflow("atlas/a.png", "m", 1, 81)["8"]["inputs"]["length"], 81);
        assert!(animate_with("http://127.0.0.1:1", "..\\x.png", &["x".to_string()], 1, VideoOpts::default()).is_err());
    }

    #[test]
    fn director_shots_and_colour_lock() {
        let r = "Here you go:\n[\"The balloon lifts slowly as the camera holds steady.\", \"The balloon drifts right over snowy hills, camera pans.\"]";
        let shots = parse_shots(r, 2).unwrap();
        assert_eq!(shots.len(), 2);
        assert!(parse_shots(r, 3).is_none(), "wrong count -> use the Owner's words");
        assert!(parse_shots("no json here", 1).is_none());
        assert!(parse_shots("[\"a naked person walks slowly through the room\"]", 1).is_none(), "content rule still applies");
        assert!(director_system_prompt(3).contains("exactly 3"));
        let w = wan5b_clip_workflow_rtx("atlas/a.png", &shots, 1, 704, 10, VideoOpts::default());
        assert_eq!(w["6"]["inputs"]["text"], shots[0].as_str());
        assert_eq!(w["p1"]["inputs"]["text"], shots[1].as_str());
        assert_eq!(w["ks1"]["inputs"]["positive"], serde_json::json!(["p1", 0]));
        assert_eq!(w["lock0"]["inputs"]["image_ref"], serde_json::json!(["56", 0]));
        assert_eq!(w["lat1"]["inputs"]["start_image"], serde_json::json!(["lock0", 0]));
        // One prompt for a chain: every piece reuses it.
        let one = wan5b_clip_workflow("atlas/a.png", "m", 1, 704, 15);
        assert_eq!(one["p2"]["inputs"]["text"], "m");
    }

    #[test]
    fn rtx_sharpen_and_smooth() {
        let o = |q, s, sh, sm| VideoOpts { quality: q, seconds: s, sharpen: sh, smooth: sm };
        // Sizes chosen to fit the RAM budget: short clips 3x, longer ones less, very long ones not at all.
        assert_eq!(o(VideoQuality::Fast, 5, true, false).sharpen_scale(), 3.0);
        assert_eq!(o(VideoQuality::Fast, 5, true, false).output(), (2112, 24));
        assert_eq!(o(VideoQuality::Fast, 10, true, false).sharpen_scale(), 2.0);
        assert_eq!(o(VideoQuality::Fast, 20, true, true).sharpen_scale(), 0.0);
        assert_eq!(o(VideoQuality::Fast, 5, false, true).output(), (704, 48));
        assert_eq!(o(VideoQuality::Faithful, 2, false, true).output().1, 32);
        assert!(o(VideoQuality::Hd, 10, true, false).sharpen_scale() >= 1.25);
        // Workflow: generate -> upscale -> frame generation -> encode at doubled fps.
        let w = wan5b_clip_workflow_rtx("atlas/a.png", &["m".to_string()], 1, 704, 5, o(VideoQuality::Fast, 5, true, true));
        assert_eq!(w["rtx_sr"]["inputs"]["images"], serde_json::json!(["dec0", 0]));
        assert_eq!(w["rtx_fg"]["inputs"]["images"], serde_json::json!(["rtx_sr", 0]));
        assert_eq!(w["57"]["inputs"]["images"], serde_json::json!(["rtx_fg", 0]));
        assert_eq!(w["57"]["inputs"]["fps"], 48);
        // Off by default: nothing RTX in the graph.
        let plain = wan5b_clip_workflow("atlas/a.png", "m", 1, 704, 5);
        assert!(plain.get("rtx_sr").is_none() && plain["57"]["inputs"]["fps"] == 24);
        assert!(o(VideoQuality::Fast, 5, true, true).estimate_minutes() > o(VideoQuality::Fast, 5, false, false).estimate_minutes());
    }

    #[test]
    fn workflow_uses_official_settings() {
        let w = z_image_workflow("hi", 7, 1024, 1024);
        assert_eq!(w["3"]["inputs"]["steps"], 8);
        assert_eq!(w["3"]["inputs"]["cfg"], 1);
        assert_eq!(w["3"]["inputs"]["seed"], 7);
        assert_eq!(w["11"]["inputs"]["shift"], 3);
        assert_eq!(w["27"]["inputs"]["text"], "hi");
    }
}
