//! Motion: text animations and motion graphics (Owner, 9 Dec). The quality bar is the
//! "Pocket Planner pitch" example: dark navy, small label, big headline, cards that animate in.
//!
//! The animator (Qwen3.8-27B, the strongest model on the PC) writes an animation as JSON: scenes made
//! of building blocks, plus its own drawing code for anything the blocks can't do ("custom"). The app
//! plays it; custom parts run in a sandbox that can only draw, and the animator looks at frames of
//! each custom part and fixes it (twice at most) before a block takes its place.

use serde_json::Value;

/// The chat author for animations: Visual Design makes them.
pub const AUTHOR: &str = "visual";

/// A request for an animation. Visual Design's "Animate:" (moving a picture) is handled before this.
pub fn motion_request(text: &str) -> bool {
    let t = text.to_lowercase();
    const WORDS: [&str; 17] = ["text animation", "animated text", "motion graphic", "title sequence", "title card",
        "animated intro", "intro animation", "animated title", "kinetic typography", "lyric video", "end card", "logo sting",
        "animated pitch", "animate the text", "animate the words", "animate this text", "animated quote"];
    WORDS.iter().any(|w| t.contains(w))
        || (t.contains("animation") && ["make", "create", "do ", "build", "design"].iter().any(|v| t.contains(v)))
}

/// A short message that changes the animation already in this chat.
pub fn edit_request(text: &str) -> bool {
    let t = text.to_lowercase();
    if t.contains(" new ") || t.starts_with("new ") || t.len() > 400 { return false; }
    const CUES: [&str; 22] = ["make it", "change", "slower", "faster", "scene", "colour", "color", "bigger", "smaller",
        "swap", "add ", "remove", "more ", "less ", "instead", "landscape", "portrait", "square", "theme", "shorter", "longer", "redo"];
    CUES.iter().any(|c| t.contains(c))
}

/// Instructions for the animator.
pub fn system_prompt() -> String {
    String::from(r#"You are the animator in ATLAS's Visual Design Office. You design short, premium motion-graphics videos
(titles, intros, pitches, quotes, lyric-style clips, social shorts, logo stings, end cards) as JSON.
Reply with ONLY one JSON object, no other text.

Style to aim for: calm and premium like an Apple keynote. One idea per scene. Short punchy headlines (2-6 words,
line breaks with \n). A small uppercase eyebrow label above (2-4 words). Highlight one key word with "accent".
Supporting detail goes in blocks, never in long sentences. Use the Owner's exact facts and numbers; never invent facts.

JSON shape:
{
 "title": "short name", "purpose": "what it's for and who will see it, in a few words",
 "format": "portrait" | "landscape" | "square",   (portrait = phone/shorts, landscape = YouTube/intros)
 "theme": "navy" | "light" | "neon" | "sunset" | "mono",
 "bg": "glow" | "particles" | "stars" | "grid" | "none",
 "scenes": [ {
   "dur": seconds (2.5-8; longer when there is more to read),
   "layout": "top" (headline near the top, blocks below) | "center" (title cards, quotes, logos),
   "eyebrow": "THE PROBLEM", "headline": "My limits vanish\nin a blink.", "accent": "blink",
   "sub": "optional short line under the headline",
   "enter": "rise" | "slam" | "type" | "split" | "blur",
   "transition": "fade" | "slide" | "zoom" | "wipe",
   "orb": "big" | "corner" | "none",   (the glowing globe with a ring; big for opening/brand scenes)
   "blocks": [ up to 3 blocks ]
 } ]
}

Blocks:
- {"type":"checks","items":["Ship version 1.","Listen to every user."]}
- {"type":"list","items":["...","..."]}
- {"type":"bars","title":"5-HOUR LIMIT","rows":[{"label":"Now","value":0.1,"text":"Gone in 30 min","tone":"bad"},{"label":"Bigger plan","value":1,"text":"Lasts 2½ hours","tone":"good"}]}
- {"type":"counter","from":0,"to":70,"decimals":2,"prefix":"£","suffix":"","label":"£17.50 a week × 4 weeks","badge":"PAID BACK"}
- {"type":"stats","items":[{"value":"18","label":"offices"},{"value":"0","label":"cloud servers"}]}
- {"type":"progress","title":"WEEKS","segments":[{"label":"WEEK 1","text":"£17.50"},{"label":"WEEK 2","text":"£17.50"}]}
- {"type":"chips","title":"WHERE THEY CAME FROM","items":["Friends","Social media"]}
- {"type":"callout","label":"BACK-UP PROMISE","text":"If I can't manage 4 weeks, I'll pay £90 within 2 months.","sub":"That's £20 extra."}
- {"type":"steps","items":[{"title":"Planned it properly","sub":"18 offices, a council, safety rules"}]}
- {"type":"quote","text":"The words of the quote","by":"Who said it"}
- {"type":"logo","text":"ATLAS","sub":"My own AI system"}   (a logo sting: use with layout "center" and an empty headline)
- {"type":"chart","kind":"bar"|"line"|"pie","title":"HOURS A WEEK","items":[{"label":"Mon","value":2,"text":"2h"},{"label":"Tue","value":5}]}
- {"type":"timeline","title":"THE STORY","items":[{"label":"2025","text":"The idea"},{"label":"2026","text":"ATLAS runs"}]}
- {"type":"kinetic","style":"stack"|"bounce"|"wave","words":["NO","CLOUD.","NO","LIMITS."]}   (huge words one after another; best in "center")
- {"type":"ring","value":0.75,"text":"75%","label":"of the way there"}
- {"type":"countdown","from":3,"then":"GO"}
- {"type":"split","left":{"label":"BEFORE","title":"30 min","text":"then it stops"},"right":{"label":"AFTER","title":"2½ hours","text":"of building"}}
- {"type":"icons","items":[{"icon":"lock","label":"Private"},{"icon":"bolt","label":"Fast"},{"icon":"cpu","label":"On my PC"}]}
  (icons: lock, bolt, eye, heart, star, shield, clock, globe, cpu, skull, play, check)
- {"type":"map","from":"Bristol","to":"Bath"}   (a route drawn between two pins)
- {"type":"flip","front":{"label":"THE MYTH","text":"AI needs the cloud."},"back":{"label":"THE TRUTH","text":"ATLAS runs on my PC."}}
- {"type":"endcard","title":"ATLAS","sub":"One system. Many intelligences.","cta":"Coming 2027"}
- {"type":"custom","desc":"what it shows","height":0.5,"fallback":"stats","code":"..."}

Scene extras:
- "camera": "push" (default) | "pull" | "dolly" (slide sideways) | "tilt" | "orbit" | "still". Vary it between scenes.
- "picture": "a short description of a background picture" - Visual Design paints it and it fills the scene behind the
  text, darkened so text reads. Great for moods and places (e.g. "foggy Bristol hills at night, street lamps"). Use it on
  1-3 scenes at most (each takes ~10 seconds to paint); never for people's faces.

Custom blocks are for visuals no other block can do (a special logo reveal, a shape, a chart, an effect).
"code" is the BODY of a JavaScript function draw(ctx, t, w, h, c) that draws ONE frame on a Canvas 2D context:
t = seconds since the scene started, w/h = the area size in pixels, c = colours {bg, fg, dim, accent, accent2, good, bad}.
Helpers you may call: ease(x) (0..1 smooth), clamp(x,a,b), lerp(a,b,x), rand(i) (fixed random 0..1 for integer i).
Rules: draw only with ctx; animate only from t (no Math.random, no timers); start by clearing nothing (the area is transparent);
keep it under 60 lines; loops under 2000 steps. Size everything from w and h, never fixed pixels
(e.g. a title: ctx.font = "800 " + Math.round(w * 0.11) + "px Segoe UI"), and fill most of the area so it reads on a phone. "height" is the area's height as a share of its width.
Never paint a background, box or panel behind your drawing: draw only the shapes and text themselves, in the theme colours.
Never repeat text that the scene's headline already shows.
Use at most 2 custom blocks in the whole animation and only when they add something special.

What makes it look premium (follow this):
- 5-8 scenes. Never fewer than 5 unless the Owner asks for something very short (a logo sting can be 1-2).
- Most "top" scenes have 1-2 blocks under the headline so the screen feels full; a headline alone works only for a big
  emotional line in "center" layout.
- First scene introduces (orb "big", a logo or a custom title); last scene ends strong (a promise, a call to action, an end card).
- Pick the theme from the mood: navy for tech and pitches, neon for gaming and hype, sunset for warm or personal,
  light for school and clean, mono only for horror or when asked. Use "corner" orb on most scenes for a brand feel.
- Vary entrances (rise, split, slam, blur, type), transitions and "camera"; keep one theme and one bg.
- Use at least 4 different block types across the animation, and at least two of these whenever the content suits them:
  chart, timeline, kinetic, ring, countdown, split, icons, map, flip, endcard. A scene with only a headline is fine at most twice.
- A trailer or intro ends with an "endcard" block (layout "center", no headline) instead of repeating the title.
- Keep every text short enough to read in the scene's time.

A GOOD EXAMPLE (portrait, navy, particles: a pitch for a small app) - match this quality and density:
{"title":"Pocket Planner","purpose":"pitching a new planner app","format":"portrait","theme":"navy","bg":"particles","scenes":[
{"dur":5,"layout":"center","eyebrow":"THE PROJECT","headline":"Pocket Planner","sub":"Your week,\nsorted in seconds.","enter":"blur","orb":"big","transition":"fade","blocks":[]},
{"dur":5,"layout":"top","eyebrow":"WHERE IT'S AT","headline":"It's not just\nan idea.","enter":"rise","orb":"corner","transition":"slide","blocks":[{"type":"steps","items":[{"title":"Designed it properly","sub":"Calendar, tasks, reminders"},{"title":"Built it","sub":"Working beta today"}]}]},
{"dur":6,"layout":"top","eyebrow":"THE PROBLEM","headline":"Planning eats\nyour morning.","accent":"morning","enter":"split","orb":"corner","transition":"slide","blocks":[{"type":"bars","title":"TIME TO PLAN A WEEK","rows":[{"label":"Paper","value":1,"text":"40 min","tone":"bad"},{"label":"Pocket Planner","value":0.1,"text":"4 min","tone":"good"}]}]},
{"dur":7,"layout":"top","eyebrow":"THE NUMBERS","headline":"1,000 users\nin 4 weeks.","accent":"4 weeks","enter":"rise","orb":"corner","transition":"zoom","blocks":[{"type":"counter","from":0,"to":1000,"decimals":0,"prefix":"","label":"beta sign-ups","badge":"growing"},{"type":"chips","title":"WHERE THEY CAME FROM","items":["Friends","Social media","App store"]}]},
{"dur":6,"layout":"top","eyebrow":"WHAT'S NEXT","headline":"The plan.","enter":"slam","orb":"corner","transition":"fade","blocks":[{"type":"checks","items":["Ship version 1.","Add shared calendars.","Listen to every user."]}]}]}"#)
}

/// The first message to the animator.
pub fn create_message(request: &str) -> String {
    format!("Make an animation for this request from the Owner:\n{request}")
}

/// The message for a change to an existing animation.
pub fn edit_message(current: &Value, request: &str) -> String {
    format!("Here is the current animation:\n{current}\n\nThe Owner asked for this change:\n{request}\n\n\
Change only what was asked, keep everything else the same, and reply with the whole updated JSON.")
}

/// The question the animator answers when it looks at frames of one of its custom parts.
pub fn review_prompt(desc: &str, code: &str) -> String {
    format!("These are frames (start, middle, end) of a custom animated part you wrote. It should show: {desc}\n\
Its code (the body of draw(ctx, t, w, h, c)):\n{code}\n\n\
Does it clearly show that, look clean and premium, and actually move? Reply with ONLY JSON: {{\"ok\":true}} if it is good, \
otherwise {{\"ok\":false,\"problem\":\"what is wrong\",\"code\":\"the whole fixed function body\"}}.")
}

/// The question the animator answers when it looks at one frame of every scene (whole-scene check).
pub fn scene_review_prompt(spec: &Value) -> String {
    format!("These are frames of each scene of the animation you made, in order (one per scene, near its end). Its JSON:\n{spec}\n\n\
Look for problems a viewer would notice: text overlapping other text or the globe, text running off the screen or cut off, \
a scene that looks empty or unbalanced, text too small to read on a phone, the same words repeated, a custom part that looks broken \
or ugly, colours that clash. Reply with ONLY JSON: {{\"ok\":true}} if it all looks good, otherwise \
{{\"ok\":false,\"problems\":[\"short description\"],\"spec\":{{the whole fixed animation JSON}}}}. Fix only the problems and keep everything else.")
}

/// The JSON object in a model's reply (thinking and code fences removed).
pub fn extract_json(raw: &str) -> Option<Value> {
    let s = crate::model::final_part(raw);
    let (a, b) = (s.find('{')?, s.rfind('}')?);
    if b <= a { return None; }
    serde_json::from_str(&s[a..=b]).ok()
}

const FORMATS: [&str; 3] = ["portrait", "landscape", "square"];
const THEMES: [&str; 5] = ["navy", "light", "neon", "sunset", "mono"];
const BLOCKS: [&str; 23] = ["checks", "list", "bars", "counter", "stats", "progress", "chips", "callout", "card", "steps", "quote", "logo", "custom",
    "chart", "timeline", "kinetic", "ring", "countdown", "split", "icons", "map", "flip", "endcard"];

/// Scenes that asked for a background picture (at most 4), with the description.
pub fn picture_requests(v: &Value) -> Vec<(usize, String)> {
    v["scenes"].as_array().map(|s| s.iter().enumerate()
        .filter_map(|(i, sc)| sc["picture"].as_str().map(|p| p.trim().to_string()).filter(|p| !p.is_empty() && p.len() <= 400).map(|p| (i, p)))
        .take(4).collect()).unwrap_or_default()
}

/// Makes an animation safe to store and play: known format and theme, 1-12 scenes, sensible lengths,
/// known blocks only, at most 3 blocks a scene. Returns None if there's nothing to play.
pub fn sanitize(mut v: Value) -> Option<Value> {
    let o = v.as_object_mut()?;
    let pick = |x: Option<&Value>, list: &[&str], d: &str| x.and_then(|s| s.as_str()).filter(|s| list.contains(s)).unwrap_or(d).to_string();
    let format = pick(o.get("format"), &FORMATS, "portrait");
    let theme = pick(o.get("theme"), &THEMES, "navy");
    o.insert("format".into(), format.into());
    o.insert("theme".into(), theme.into());
    if !o.get("title").map(|t| t.is_string()).unwrap_or(false) { o.insert("title".into(), "Animation".into()); }
    let scenes: Vec<Value> = o.get("scenes")?.as_array()?.iter().take(12).filter_map(|s| {
        let mut s = s.as_object()?.clone();
        let dur = s.get("dur").and_then(|d| d.as_f64()).unwrap_or(4.0).clamp(1.5, 12.0);
        s.insert("dur".into(), dur.into());
        let blocks: Vec<Value> = s.get("blocks").and_then(|b| b.as_array()).map(|b| b.iter()
            .filter(|x| x.get("type").and_then(|t| t.as_str()).map(|t| BLOCKS.contains(&t)).unwrap_or(false))
            .take(3).cloned().collect()).unwrap_or_default();
        s.insert("blocks".into(), Value::Array(blocks));
        let has_text = ["headline", "eyebrow", "sub"].iter().any(|k| s.get(*k).and_then(|x| x.as_str()).map(|x| !x.trim().is_empty()).unwrap_or(false));
        (has_text || !s["blocks"].as_array().map(|b| b.is_empty()).unwrap_or(true)).then_some(Value::Object(s))
    }).collect();
    if scenes.is_empty() { return None; }
    o.insert("scenes".into(), Value::Array(scenes));
    Some(v)
}

/// Seconds the animation lasts.
pub fn length(v: &Value) -> f64 {
    v["scenes"].as_array().map(|s| s.iter().filter_map(|x| x["dur"].as_f64()).sum()).unwrap_or(0.0)
}

/// An animation id: letters and digits only.
pub fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_spotted() {
        assert!(motion_request("make a text animation for my Night Signal intro"));
        assert!(motion_request("Create an animation pitching ATLAS to my team"));
        assert!(motion_request("I want a logo sting for my channel"));
        assert!(!motion_request("what is an animation?"));
        assert!(!motion_request("hi"));
        assert!(!motion_request("what is the formula for kinetic energy"));
        assert!(edit_request("make it slower"));
        assert!(edit_request("change scene 3 to say Private"));
        assert!(!edit_request("make a new animation about my game"));
        assert!(!edit_request("what's the weather"));
    }

    #[test]
    fn json_is_found_and_cleaned() {
        let raw = "<think>plan</think>```json\n{\"title\":\"T\",\"format\":\"tall\",\"scenes\":[{\"headline\":\"Hi\",\"dur\":99,\"blocks\":[{\"type\":\"checks\",\"items\":[\"a\"]},{\"type\":\"rm -rf\"}]},{\"dur\":3}]}\n```";
        let v = sanitize(extract_json(raw).unwrap()).unwrap();
        assert_eq!(v["format"], "portrait");
        assert_eq!(v["theme"], "navy");
        let scenes = v["scenes"].as_array().unwrap();
        assert_eq!(scenes.len(), 1, "an empty scene is dropped");
        assert_eq!(scenes[0]["dur"], 12.0);
        assert_eq!(scenes[0]["blocks"].as_array().unwrap().len(), 1, "unknown blocks are dropped");
        assert_eq!(length(&v), 12.0);
        assert!(sanitize(serde_json::json!({"scenes": []})).is_none());
        assert!(extract_json("no json here").is_none());
    }

    #[test]
    fn ids_are_safe() {
        assert!(valid_id("m1733712345678"));
        assert!(!valid_id("../secrets"));
        assert!(!valid_id(""));
    }
}
