//! Making text sayable for Kokoro. Since sherpa-onnx 2.0 Kokoro only knows words in its lexicon
//! and silently skips the rest (8 Dec test: "gigabytes" and "verified" vanished). So:
//! 1. numbers and units become words,  2. missing -s/-ed/-ing forms are derived from the base
//! word's phonemes,  3. unknown capitals are spelled out,  4. anything still unknown is reported.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;

const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// British style: 2026 -> "two thousand and twenty six".
pub fn number_words(n: u64) -> String {
    fn under_1000(n: u64, out: &mut Vec<String>) {
        let (h, r) = (n / 100, n % 100);
        if h > 0 { out.push(ONES[h as usize].into()); out.push("hundred".into()); if r > 0 { out.push("and".into()); } }
        if r >= 20 { out.push(TENS[(r / 10) as usize].into()); if r % 10 > 0 { out.push(ONES[(r % 10) as usize].into()); } }
        else if r > 0 || h == 0 { out.push(ONES[r as usize].into()); }
    }
    if n == 0 { return "zero".into(); }
    let mut out = Vec::new();
    let groups = [(1_000_000_000_000, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1_000, "thousand")];
    let mut rest = n;
    for (size, name) in groups {
        if rest >= size { under_1000(rest / size, &mut out); out.push(name.into()); rest %= size; }
    }
    if rest > 0 {
        if n >= 1000 && rest < 100 { out.push("and".into()); }
        under_1000(rest, &mut out);
    }
    out.join(" ")
}

fn unit(u: &str) -> Option<&'static str> {
    Some(match u {
        "GB" => "gigabytes", "MB" => "megabytes", "TB" => "terabytes", "KB" => "kilobytes",
        "GHz" => "gigahertz", "MHz" => "megahertz", "kHz" => "kilohertz", "Hz" => "hertz",
        "ms" => "milliseconds", "s" => "seconds", "min" => "minutes", "%" => "percent",
        "tok/s" => "tokens per second", "W" => "watts", "°C" => "degrees", "x" => "times",
        _ => return None,
    })
}

/// Digits, decimals, units and symbols to words. Everything else is left alone.
pub fn normalise(text: &str) -> String {
    let t = text.replace('&', " and ").replace(['–', '—'], ", ").replace('/', " / ").replace(" / s", "/s").replace("tok / s", "tok/s");
    let mut out: Vec<String> = Vec::new();
    for raw in t.split_whitespace() {
        // Peel trailing punctuation so "50GB." keeps its full stop.
        let end = raw.trim_end_matches(['.', ',', '!', '?', ';', ':', ')']);
        let tail = &raw[end.len()..];
        let start = end.trim_start_matches(['(', '£', '$']);
        let lead = &end[..end.len() - start.len()];
        let digits_end = start.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(start.len());
        let num = start[..digits_end].trim_end_matches(['.', ',']);
        if num.is_empty() || !num.starts_with(|c: char| c.is_ascii_digit()) {
            out.push(raw.to_string());
            continue;
        }
        let rest = &start[num.len()..];
        let clean = num.replace(',', "");
        let mut spoken = match clean.split_once('.') {
            Some((a, b)) => format!("{} point {}", number_words(a.parse().unwrap_or(0)),
                b.chars().filter_map(|c| c.to_digit(10)).map(|d| ONES[d as usize]).collect::<Vec<_>>().join(" ")),
            None => clean.parse::<u64>().map(number_words).unwrap_or(clean.clone()),
        };
        if lead.contains('£') { spoken.push_str(" pounds"); }
        if lead.contains('$') { spoken.push_str(" dollars"); }
        let rest_words = match unit(rest) { Some(u) => u.to_string(), None => rest.trim_start_matches(':').to_string() };
        let mut piece = spoken;
        if !rest_words.is_empty() { piece.push(' '); piece.push_str(&rest_words); }
        piece.push_str(tail);
        out.push(piece);
    }
    // A unit on its own after a number ("50 GB", "120 tok/s").
    let mut fixed: Vec<String> = Vec::with_capacity(out.len());
    for w in out {
        let core = w.trim_end_matches(['.', ',', '!', '?', ';', ':', ')']);
        let after_number = fixed.last().map(|p: &String| p.split_whitespace().last().map(|l| ONES.contains(&l) || TENS.contains(&l) || ["hundred", "thousand", "million", "billion"].contains(&l)).unwrap_or(false)).unwrap_or(false);
        match unit(core) {
            Some(u) if after_number && core != "s" && core != "x" => fixed.push(format!("{u}{}", &w[core.len()..])),
            _ => fixed.push(w),
        }
    }
    fixed.join(" ")
}

pub type Lexicon = HashMap<String, Vec<String>>;

pub fn load_lexicon(path: &Path) -> std::io::Result<Lexicon> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.lines().filter_map(|l| {
        let mut it = l.split(' ');
        let w = it.next()?.to_string();
        let ph: Vec<String> = it.filter(|p| !p.is_empty()).map(String::from).collect();
        (!w.is_empty() && !ph.is_empty()).then_some((w, ph))
    }).collect())
}

fn last_sound(ph: &[String]) -> &str {
    ph.iter().rev().map(|s| s.as_str()).find(|s| !matches!(*s, "'" | "ˈ" | "ˌ" | ",")).unwrap_or("")
}
const VOICELESS: &[&str] = &["p", "t", "k", "f", "θ", "s", "ʃ", "ʧ"];
const SIBILANT: &[&str] = &["s", "z", "ʃ", "ʒ", "ʧ", "ʤ"];

fn is_vowel(c: char) -> bool { "aeiou".contains(c) }

/// Spelling + phonemes of the -s, -ed and -ing forms of `base`.
pub fn inflections(base: &str, ph: &[String]) -> Vec<(String, Vec<String>)> {
    if base.len() < 3 || !base.chars().all(|c| c.is_ascii_lowercase()) { return vec![]; }
    let last = last_sound(ph);
    let add = |extra: &[&str]| { let mut v = ph.to_vec(); v.extend(extra.iter().map(|s| s.to_string())); v };
    let s_sound: Vec<String> = if SIBILANT.contains(&last) { add(&["ɪ", "z"]) } else if VOICELESS.contains(&last) { add(&["s"]) } else { add(&["z"]) };
    let ed_sound: Vec<String> = if last == "t" || last == "d" { add(&["ɪ", "d"]) } else if VOICELESS.contains(&last) { add(&["t"]) } else { add(&["d"]) };
    let ing_sound: Vec<String> = add(&["ɪ", "ŋ"]);
    let chars: Vec<char> = base.chars().collect();
    let n = chars.len();
    let (s_sp, ed_sp, ing_sp) = if base.ends_with('y') && !is_vowel(chars[n - 2]) {
        let stem = &base[..n - 1];
        (format!("{stem}ies"), format!("{stem}ied"), format!("{base}ing"))
    } else if base.ends_with('e') {
        (format!("{base}s"), format!("{base}d"), format!("{}ing", &base[..n - 1]))
    } else if ["s", "x", "z", "ch", "sh"].iter().any(|e| base.ends_with(e)) {
        (format!("{base}es"), format!("{base}ed"), format!("{base}ing"))
    } else {
        (format!("{base}s"), format!("{base}ed"), format!("{base}ing"))
    };
    vec![(s_sp, s_sound), (ed_sp, ed_sound), (ing_sp, ing_sound)]
}

/// Writes every derived form that the lexicon lacks to `out` (built once, then reused).
pub fn build_extra_lexicon(lex: &Lexicon, out: &Path) -> std::io::Result<usize> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut lines = Vec::new();
    let mut bases: Vec<&String> = lex.keys().collect();
    bases.sort();
    for base in bases {
        for (word, ph) in inflections(base, &lex[base]) {
            if !lex.contains_key(&word) && seen.insert(word.clone()) { lines.push(format!("{word} {}", ph.join(" "))); }
        }
    }
    if let Some(d) = out.parent() { std::fs::create_dir_all(d)?; }
    let tmp = out.with_extension("tmp");
    let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
    for l in &lines { writeln!(f, "{l}")?; }
    f.flush()?;
    drop(f);
    std::fs::rename(&tmp, out)?;
    Ok(lines.len())
}

/// Spells unknown ALL-CAPS words ("NVME" -> "N V M E") and lists words Kokoro still can't say.
pub fn prepare(text: &str, known: &dyn Fn(&str) -> bool) -> (String, Vec<String>) {
    let mut unknown = Vec::new();
    let mut out = Vec::new();
    for w in normalise(text).split_whitespace() {
        let core: String = w.chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect();
        let lower = core.to_lowercase();
        if core.is_empty() || known(&lower) { out.push(w.to_string()); continue; }
        let caps = core.chars().filter(|c| c.is_ascii_uppercase()).count();
        if core.len() <= 6 && caps * 2 >= core.len() && core.chars().all(|c| c.is_ascii_alphanumeric()) {
            let tail: String = w.chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
            out.push(format!("{}{tail}", core.chars().map(|c| c.to_ascii_uppercase().to_string()).collect::<Vec<_>>().join(" ")));
            continue;
        }
        unknown.push(core);
        out.push(w.to_string());
    }
    (out.join(" "), unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_and_units() {
        assert_eq!(number_words(2026), "two thousand and twenty six");
        assert_eq!(number_words(115), "one hundred and fifteen");
        assert_eq!(normalise("Keep 50 GB free."), "Keep fifty gigabytes free.");
        assert_eq!(normalise("It ran at 118.5 tok/s"), "It ran at one hundred and eighteen point five tokens per second");
        assert_eq!(normalise("Used 12GB, 75%!"), "Used twelve gigabytes, seventy five percent!");
        assert_eq!(normalise("£24.99"), "twenty four point nine nine pounds");
    }
    #[test]
    fn inflections_follow_english_sound_rules() {
        let p = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let f = inflections("verify", &p("v ' ɛ ɹ ɪ f I"));
        assert_eq!(f[1], ("verified".to_string(), p("v ' ɛ ɹ ɪ f I d")));
        let f = inflections("gigabyte", &p("g ' ɪ g ə b I t"));
        assert_eq!(f[0], ("gigabytes".to_string(), p("g ' ɪ g ə b I t s")));
        assert_eq!(f[1].1.last().unwrap(), "d"); // gigabyted: t -> ɪd
        assert_eq!(f[2].0, "gigabyting");
        assert_eq!(inflections("watch", &p("w ' ɒ ʧ"))[0], ("watches".to_string(), p("w ' ɒ ʧ ɪ z")));
    }
    #[test]
    fn capitals_are_spelled_and_unknowns_reported() {
        let known = |w: &str| ["the", "is", "fast"].contains(&w);
        let (t, u) = prepare("The NVME is fast, Zorbleflax.", &known);
        assert_eq!(t, "The N V M E is fast, Zorbleflax.");
        assert_eq!(u, vec!["Zorbleflax".to_string()]);
    }
}
