//! Hina's built-in task detector: notices tasks in chat messages without any AI model.
//!
//! Two parts:
//! - a small classifier (logistic regression over hashed word and letter n-grams) that says
//!   whether a message adds a task, asks what is planned, says a task is done, or is something
//!   else. It is trained when first used, in a few milliseconds, on the sentences in
//!   `intents.tsv` (made by `scripts/gen_intents.py`);
//! - rule-based reading of dates, times and durations ([`when`]).
//!
//! Vietnamese and English; accents are optional ("nhac toi mai 3h hop" works).

pub mod local;
pub mod when;

use crate::tasks::Task;
use chrono::{DateTime, Local};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Add,
    List,
    Done,
    Other,
}

const INTENTS: [Intent; 4] = [Intent::Add, Intent::List, Intent::Done, Intent::Other];

/// The classifier must be at least this sure before Hina proposes a task.
pub const ADD_THRESHOLD: f32 = 0.6;

#[derive(Debug, Clone)]
pub struct Detection {
    pub intent: Intent,
    /// How sure the classifier is of `intent` (0–1).
    pub confidence: f32,
    /// For [`Intent::Add`]: the task read from the message (not saved).
    pub task: Option<Task>,
    pub when: when::When,
}

/// Lowercase and drop Vietnamese diacritics, keeping exactly one char per original char so
/// positions match.
pub fn normalize(text: &str) -> String {
    const FROM: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    const TO: &str = "aaaaaaaaaaaaaaaaaeeeeeeeeeeeiiiiiooooooooooooooooouuuuuuuuuuuyyyyyd";
    text.chars()
        .map(|c| {
            let c = c.to_lowercase().next().unwrap_or(c);
            // Full-width digits and colon (Chinese / Japanese input) read as ASCII.
            let c = match c {
                '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
                '：' => ':',
                _ => c,
            };
            FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c)
        })
        .collect()
}

// ---------- classifier ----------

const DIM: usize = 1 << 18;

fn fnv(s: &str) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % DIM as u64) as usize
}

/// Hashed features of a normalized message: words, word pairs, the opening words, and letter
/// 3–4-grams (these catch typos and word forms). Digits all read as 0.
fn features(norm: &str) -> Vec<usize> {
    let cleaned: String = norm
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut f = vec![fnv("bias")];
    for (i, w) in words.iter().enumerate() {
        f.push(fnv(&format!("w:{w}")));
        if let Some(n) = words.get(i + 1) {
            f.push(fnv(&format!("b:{w}_{n}")));
        }
    }
    if let Some(w) = words.first() {
        f.push(fnv(&format!("f:{w}")));
        if let Some(n) = words.get(1) {
            f.push(fnv(&format!("fb:{w}_{n}")));
        }
    }
    if let Some(w) = words.last() {
        f.push(fnv(&format!("l:{w}")));
    }
    let padded: Vec<char> = format!(" {} ", words.join(" ")).chars().collect();
    // Bigrams help Chinese and Japanese, which have no spaces between words.
    for n in 2..=4 {
        for win in padded.windows(n) {
            f.push(fnv(&format!("c{n}:{}", win.iter().collect::<String>())));
        }
    }
    f
}

struct Model {
    w: Vec<[f32; 4]>,
}

impl Model {
    fn scores(&self, f: &[usize]) -> [f32; 4] {
        let mut z = [0f32; 4];
        for &i in f {
            for (k, v) in z.iter_mut().enumerate() {
                *v += self.w[i][k];
            }
        }
        let m = z.iter().cloned().fold(f32::MIN, f32::max);
        let mut e = z.map(|v| (v - m).exp());
        let s: f32 = e.iter().sum();
        e.iter_mut().for_each(|v| *v /= s);
        e
    }

    fn train(data: &[(usize, Vec<usize>)]) -> Model {
        let mut m = Model { w: vec![[0f32; 4]; DIM] };
        // Classes have different sizes: weigh each so they count the same.
        let mut count = [0usize; 4];
        data.iter().for_each(|(y, _)| count[*y] += 1);
        let weight = count.map(|c| if c == 0 { 0.0 } else { data.len() as f32 / (4.0 * c as f32) });
        let mut order: Vec<usize> = (0..data.len()).collect();
        let mut seed: u64 = 42;
        let epochs = 12;
        for epoch in 0..epochs {
            // Same shuffle every time: the model doesn't change between launches.
            for i in (1..order.len()).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                order.swap(i, (seed >> 33) as usize % (i + 1));
            }
            let lr = 0.3 / (1.0 + epoch as f32 * 0.5);
            for &i in &order {
                let (y, f) = &data[i];
                let p = m.scores(f);
                for (k, pk) in p.iter().enumerate() {
                    let g = (if k == *y { 1.0 } else { 0.0 } - pk) * lr * weight[*y];
                    for &j in f {
                        m.w[j][k] += g;
                    }
                }
            }
        }
        m
    }
}

fn model() -> &'static Model {
    static M: OnceLock<Model> = OnceLock::new();
    M.get_or_init(|| {
        let data: Vec<(usize, Vec<usize>)> = include_str!("intents.tsv")
            .lines()
            .filter_map(|l| {
                let (label, text) = l.split_once('\t')?;
                let y = ["add", "list", "done", "other"].iter().position(|x| *x == label)?;
                Some((y, features(&normalize(text))))
            })
            .collect();
        Model::train(&data)
    })
}

/// Which intent a message has, and how sure the classifier is.
pub fn classify(text: &str) -> (Intent, f32) {
    let p = model().scores(&features(&normalize(text)));
    let (k, v) = p.iter().enumerate().fold((3, 0f32), |b, (k, &v)| if v > b.1 { (k, v) } else { b });
    (INTENTS[k], v)
}

// ---------- title ----------

/// Words that only ask Hina to remember (cut from the start of the title).
const LEAD: &[&str] = &[
    "hina oi", "hina", "oi", "e", "a", "um", "nay", "ok", "hey", "please", "pls", "lam on", "giup toi", "giup minh", "giup em",
    "nho nhac toi", "nho nhac minh", "nho nhac", "nho la", "nho", "nhac toi", "nhac minh", "nhac em", "nhac anh", "nhac",
    "dung de toi quen", "dung de minh quen", "dung quen", "them task", "them viec", "them vao danh sach viec", "them",
    "tao task", "tao viec", "ghi lai giup toi", "ghi lai", "ghi chu", "ghi nho", "len lich", "dat lich", "lich", "todo",
    "to do", "viec can lam", "task", "toi can", "toi phai", "toi se", "toi co", "minh can", "minh phai", "minh se", "minh co",
    "em can", "em phai", "em co", "anh can", "anh phai", "anh co hen", "anh co", "co lich", "co hen", "co", "can phai",
    "can", "phai", "remind me to", "remind me", "set a reminder to", "add a task", "add task", "add", "schedule",
    "i need to", "i have to", "i must", "i'll", "i will", "i've got", "i should", "need to", "have to", "don't forget to",
    "dont forget to", "don't let me forget to", "put", "deadline", "to",
    // more ways to ask
    "hay nhac toi", "hay nhac minh", "hay nhac", "hay", "lam on nhac toi", "nhac nho toi", "nhac nho minh", "nhac nho",
    "dat nhac nho", "tao nhac nho", "nho giup toi", "nho giup minh", "nho gium toi", "nho gium", "ghi giup toi", "ghi giup",
    "note lai", "note", "len ke hoach", "sap xep lich", "xep lich", "hen", "co cuoc", "co buoi",
    "toi muon", "minh muon", "toi dinh", "minh dinh", "toi sap", "minh sap", "nho la phai", "phai nho",
    "can you remind me to", "could you remind me to", "can you remind me", "pls remind me to", "please remind me to",
    "make sure i", "make sure to", "remember to", "need to remember to", "i gotta", "gotta", "i'm going to", "i am going to",
    "going to", "i plan to", "plan to", "reminder to", "reminder", "set reminder", "set a reminder", "i've got to",
    "i got to", "there's a", "there is a", "i have a", "i have an", "we have a", "we have", "i've got a",
];
/// Words cut from the end of the title.
const TRAIL: &[&str] = &[
    "nhe hina", "nha hina", "nhe", "nha", "nhe ban", "voi", "giup minh", "giup toi", "di", "please", "thanks", "hina",
    "nhac toi nhe", "nhac toi", "to my list", "to my tasks", "on my calendar", "is due", "han chot", "la", "vao", "luc",
    "at", "on", "by", "before", "until", "truoc", "den", "trong", "for", "va", "and", "ok",
    "nha ban", "nhen", "nghen", "nha em", "nhe em", "giup em", "gium toi", "gium minh", "gium", "dum toi", "dum", "ho toi",
    "ho minh", "nhe nhe", "cam on", "thank you", "thx", "for me", "pls", "okay", "dau",
];
/// Linking words just before a date/time ("họp lúc 3h"): cut with it.
const LINK: &[&str] = &["sau", "after", "khoang", "tam", "around", "about", "dau", "ngay", "luc", "vao luc", "vao", "at", "on", "by", "before", "until", "truoc", "den", "trong", "for", "la", "han chot", "is due"];

/// The task title: the message without the date/time words, the asking words and the
/// trailing particles; first letter capitalized.
pub fn title(orig: &str, norm: &str, spans: &[(usize, usize)]) -> String {
    if orig.chars().any(is_cjk) {
        return title_cjk(orig, spans);
    }
    let oc: Vec<char> = orig.chars().collect();
    let nc: Vec<char> = norm.chars().collect();
    // Words as char ranges, with their normalized, punctuation-free form.
    let mut words: Vec<(usize, usize, String, bool)> = Vec::new(); // (start, end, norm, cut)
    let mut i = 0;
    while i < nc.len() {
        if nc[i].is_whitespace() {
            i += 1;
            continue;
        }
        let s = i;
        while i < nc.len() && !nc[i].is_whitespace() {
            i += 1;
        }
        let mut key: String = nc[s..i].iter().filter(|c| c.is_alphanumeric() || **c == '\'').collect();
        // Words that only look like a particle without accents ("nhà" house, not "nha") keep
        // their accents, so they never match the lists below.
        let accented: String = oc[s..i].iter().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect();
        if matches!(accented.as_str(), "nhà" | "lá" | "lả" | "đì") {
            key = accented;
        }
        let cut = key.is_empty() || spans.iter().any(|&(a, b)| s >= a && i <= b);
        words.push((s, i, key, cut));
    }
    // A word partly inside a span (like "3h," with the comma) goes with it.
    for w in words.iter_mut() {
        if spans.iter().any(|&(a, b)| w.0 < b && a < w.1) {
            w.3 = true;
        }
    }
    // Linking words right before a cut date/time.
    let n = words.len();
    for k in 0..n {
        if !words[k].3 {
            continue;
        }
        for len in [2usize, 1] {
            if k >= len && (k - len..k).all(|j| !words[j].3) {
                let phrase: Vec<&str> = (k - len..k).map(|j| words[j].2.as_str()).collect();
                if LINK.contains(&phrase.join(" ").as_str()) {
                    (k - len..k).for_each(|j| words[j].3 = true);
                    break;
                }
            }
        }
    }
    let mut kept: Vec<(usize, usize, String)> = words.into_iter().filter(|w| !w.3).map(|w| (w.0, w.1, w.2)).collect();
    let strip = |kept: &mut Vec<(usize, usize, String)>, list: &[&str], front: bool| {
        // Longer phrases first ("nhac toi" before "nhac").
        let mut list = list.to_vec();
        list.sort_by_key(|p| std::cmp::Reverse(p.split(' ').count()));
        loop {
            let mut hit = false;
            for p in &list {
                let len = p.split(' ').count();
                if kept.len() < len {
                    continue;
                }
                let range = if front { 0..len } else { kept.len() - len..kept.len() };
                let got: Vec<&str> = kept[range.clone()].iter().map(|w| w.2.as_str()).collect();
                if got.join(" ") == *p {
                    kept.drain(range);
                    hit = true;
                    break;
                }
            }
            if !hit || kept.is_empty() {
                break;
            }
        }
    };
    strip(&mut kept, LEAD, true);
    strip(&mut kept, TRAIL, false);
    // The original words (accents, inner punctuation), one space apart.
    let out = kept.iter().map(|w| oc[w.0..w.1].iter().collect::<String>()).collect::<Vec<_>>().join(" ");
    let out = out.trim_matches(|c: char| !c.is_alphanumeric() && c != ')' && c != '"').to_string();
    let mut cs = out.chars();
    match cs.next() {
        Some(c) => c.to_uppercase().chain(cs).collect(),
        None => String::new(),
    }
}

/// Chinese characters, hiragana, katakana.
fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
}

/// Asking words at the start of a Chinese / Japanese message (longest first is not needed:
/// each is tried at every round).
const LEAD_CJK: &[&str] = &[
    "请提醒我", "請提醒我", "记得提醒我", "記得提醒我", "提醒我", "提醒一下", "帮我记一下", "幫我記一下", "帮我记", "幫我記",
    "帮我", "幫我", "记得", "記得", "别忘了", "別忘了", "不要忘记", "不要忘記", "我需要", "我必须", "我必須", "我得", "我要",
    "我想", "需要", "添加任务", "添加任務", "加个任务", "安排", "待办", "待辦", "ヒナちゃん", "ヒナ", "ひな", "ねえ", "やること",
    "忘れずに", "私は", "私", "我", "要", "有",
];
/// Asking words and particles at the end.
const TRAIL_CJK: &[&str] = &[
    "をリマインドしてください", "をリマインドして", "リマインドしてください", "リマインドして", "を思い出させて", "を教えてください",
    "を教えて", "って教えて", "を忘れないように", "を忘れないで", "忘れないで", "を予定に入れて", "予定に入れて", "を入れて",
    "を追加して", "追加して", "の予定", "予定", "があります", "がある", "をします", "をする", "します", "です", "ます", "してね",
    "ください", "提醒我", "提醒一下", "一下", "吧", "哦", "喔", "呢", "啊", "哈", "了", "ね", "よ",
];
/// Particles left at the edges once the date and time are cut ("明日の15時に会議" -> "のに会議").
const EDGE_CJK: &[char] = &['の', 'に', 'を', 'は', 'で', 'と', 'へ', '在', '于', '於', '、', '，', '。', '：', ':', '！', '？', '!', '?', ',', '.', ' '];

fn title_cjk(orig: &str, spans: &[(usize, usize)]) -> String {
    let mut out: String = orig.chars().enumerate().filter(|(i, _)| !spans.iter().any(|&(a, b)| *i >= a && *i < b)).map(|(_, c)| c).collect();
    loop {
        let before = out.clone();
        out = out.trim_matches(|c: char| c.is_whitespace() || EDGE_CJK.contains(&c)).to_string();
        // Latin asking words in a mixed message ("Hina, 明天…").
        for w in ["hina", "Hina", "HINA"] {
            out = out.trim_start_matches(w).to_string();
        }
        if let Some(rest) = LEAD_CJK.iter().find_map(|p| out.strip_prefix(p)) {
            out = rest.to_string();
        }
        if let Some(rest) = TRAIL_CJK.iter().find_map(|p| out.strip_suffix(p)) {
            out = rest.to_string();
        }
        if out == before || out.is_empty() {
            break;
        }
    }
    // A date or time cut from the middle leaves the two halves joined: fine for CJK text.
    out
}

/// Read a chat message: its intent and, for a new task, the task itself (not saved).
pub fn detect(text: &str, now: DateTime<Local>) -> Detection {
    let norm = normalize(text);
    let (intent, confidence) = classify(text);
    let when = when::parse(&norm, text, now.naive_local());
    let task = (intent == Intent::Add).then(|| title(text, &norm, &when.spans)).filter(|t| t.chars().count() >= 2).map(|t| Task {
        title: t.chars().take(120).collect(),
        date: when.date.format("%Y-%m-%d").to_string(),
        // "tối nay" / "tối mai" with no hour: eight in the evening. Only with the accent:
        // "toi" alone also reads as "tôi".
        time: when
            .time
            .map(|t| t.format("%H:%M").to_string())
            .or_else(|| ["tối nay", "tối mai"].iter().any(|w| text.to_lowercase().contains(w)).then(|| "20:00".to_string())),
        minutes: when.minutes,
        ..Default::default()
    });
    Detection { intent, confidence, task, when }
}

#[cfg(test)]
mod tests;
