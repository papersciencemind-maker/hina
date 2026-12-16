//! Things Hina does in chat without any AI, beyond tasks: countdowns, marking a task done,
//! small talk, the time and date, simple sums. Written for Vietnamese first (with or without
//! accents), with the common English forms. Pure parsing: `chat` acts on the result.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Start a countdown.
    Timer { seconds: i64, label: String },
    /// Mark the task these words name as done.
    Done { words: Vec<String> },
    /// The tasks of a whole week; `next` = next week.
    Week { next: bool },
    Greeting,
    Thanks,
    GoodNight,
    Time,
    Date,
    Help,
    Sum { value: f64 },
    /// Cancelling or moving something: not possible from the chat yet.
    CantEdit,
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("local command pattern")
}

struct Patterns {
    cant_edit: Regex,
    timer: Regex,
    span: Regex,
    week: Regex,
    greeting: Regex,
    thanks: Regex,
    night: Regex,
    time: Regex,
    date: Regex,
    help: Regex,
    sum: Regex,
    done: Regex,
}

static P: LazyLock<Patterns> = LazyLock::new(|| Patterns {
    // The thing comes right after the verb ("hủy lịch…"), so "chuyển tiền rồi nhắc tôi" is not one.
    cant_edit: re(r"^(?:huy bo|huy|xoa|bo|doi|hoan|chuyen|lui|cancel|delete|remove|move|reschedule|postpone) (?:(?:cai|the|my|a) )?(?:lich|hop|viec|hen|nhac|task|cuoc|timer|dem|meeting|reminder|appointment|countdown)\b"),
    timer: re(r"\b(?:hen gio|dem nguoc|bam gio|dat dong ho|set (?:a )?timer(?: for)?|start (?:a )?timer(?: for)?|timer|countdown)\b"),
    span: re(r"\b(\d+(?:[.,]\d+)?|nua)\s*(giay|seconds?|secs?|s|phut|minutes?|mins?|p|tieng(?: dong ho)?|gio|hours?|hrs?|h)\b(\s*ruoi)?"),
    week: re(r"\b(?:tuan (?:nay|sau|toi)|ca tuan|trong tuan|this week|next week)\b"),
    greeting: re(r"^(?:xin chao|chao|hello|hi|hey|alo)(?: (?:hina|em|ban|be|nha|nhe|oi|buoi (?:sang|trua|chieu|toi)))*$"),
    thanks: re(r"^(?:cam on|thank you|thanks|thank)(?: (?:hina|em|ban|nha|nhe|nhieu|you|so much))*$"),
    night: re(r"^(?:(?:chuc )?(?:(?:hina|em|ban) )?ngu ngon|good ?night)(?: (?:hina|em|ban|nha|nhe))*$"),
    time: re(r"^(?:(?:bay gio|hien gio|gio) (?:la )?may gio|may gio(?: roi)?|what time is it)(?: (?:roi|vay|the|hina|em|a))*$"),
    date: re(r"^(?:(?:hom nay|nay) (?:la )?(?:thu may|thu gi|ngay (?:may|bao nhieu|gi))(?: (?:roi|vay|the|hina|em|a))*|what (?:day|date) is (?:it|today))$"),
    help: re(r"^(?:(?:hina|em|ban) )?(?:(?:lam|giup)(?: (?:toi|minh))? duoc (?:gi|nhung gi|viec gi)|co the (?:lam|giup)(?: duoc)? (?:gi|nhung gi)|huong dan|tro giup|help|what can you do)(?: (?:vay|the|khong|hina|em|a))*$"),
    sum: re(r"^(?:tinh |calculate )?([\d\s.,()+\-*/x]+?)\s*(?:=|bang (?:may|bao nhieu))?$"),
    done: re(r"^(?:(?:toi|minh|em|anh|chi) )?(?:da )?(?:xong|hoan thanh|lam xong|danh dau xong|done)\b|\b(?:xong roi|xong nhe|xong nha|da xong|is done)$"),
});

/// Words that say "it's finished" rather than which task.
const DONE_FILLER: &[&str] = &[
    "toi", "minh", "em", "anh", "chi", "da", "xong", "hoan", "thanh", "lam", "danh", "dau", "done", "roi", "nhe", "nha",
    "viec", "task", "cai", "la", "hina", "oi", "hom", "nay", "is", "i", "ve", "the",
];

/// What the message asks Hina to do herself; `None` leaves it to the task detector or the AI.
pub fn command(text: &str) -> Option<Command> {
    let p = &*P;
    let norm = super::normalize(text);
    let clean = norm.trim().trim_end_matches(['.', '!', '?', '~', ' ']).to_string();
    let clean = clean.strip_prefix("hina oi ").map(str::to_string).unwrap_or(clean);
    let s = clean.as_str();
    // With accents the verb must be the real one: "bổ sung lịch" is not "bỏ lịch".
    const VERBS: &[&str] = &[
        "huỷ", "hủy", "xóa", "xoá", "bỏ", "dời", "đổi", "hoãn", "chuyển", "lùi", "huy", "xoa", "bo", "doi", "hoan", "chuyen", "lui",
        "cancel", "delete", "remove", "move", "reschedule", "postpone",
    ];
    let lower = text.to_lowercase();
    let mut said = lower.split_whitespace().skip_while(|w| ["hina", "ơi", "oi"].contains(w));
    if p.cant_edit.is_match(s) && said.next().is_some_and(|w| VERBS.contains(&w)) {
        return Some(Command::CantEdit);
    }
    if p.greeting.is_match(s) {
        return Some(Command::Greeting);
    }
    if p.thanks.is_match(s) {
        return Some(Command::Thanks);
    }
    if p.night.is_match(s) {
        return Some(Command::GoodNight);
    }
    if p.time.is_match(s) {
        return Some(Command::Time);
    }
    if p.date.is_match(s) {
        return Some(Command::Date);
    }
    if p.help.is_match(s) {
        return Some(Command::Help);
    }
    // A sum needs "tính" / "=" or a × sign, so a date like 15/12 is not one.
    let asked = s.starts_with("tinh ") || s.starts_with("calculate ") || s.ends_with('=') || s.contains(" bang ") || s.contains('*');
    if asked
        && let Some(c) = p.sum.captures(s)
        && let Some(value) = sum(&c[1])
    {
        return Some(Command::Sum { value });
    }
    if let Some(t) = timer(text, s) {
        return Some(t);
    }
    if p.week.is_match(s) && (s.contains("viec") || s.contains("lich") || s.contains("task") || s.contains("what")) && s.split(' ').count() <= 10 {
        let asks = ["gi", "nao", "khong", "what", "xem", "check", "kiem tra", "liet ke"];
        if s.split(' ').any(|w| asks.contains(&w)) || asks.iter().any(|a| a.contains(' ') && s.contains(a)) {
            return Some(Command::Week { next: s.contains("tuan sau") || s.contains("tuan toi") || s.contains("next week") });
        }
    }
    // "xong thì nhắc tôi…" asks for a reminder.
    if p.done.is_match(s) && !s.split(' ').any(|w| ["nhac", "thi", "remind"].contains(&w)) {
        let words = s
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty() && !DONE_FILLER.contains(w))
            .map(str::to_string)
            .collect();
        return Some(Command::Done { words });
    }
    None
}

/// "hẹn giờ 1 tiếng 30 phút nấu cơm" → 5400 s, "nấu cơm".
fn timer(orig: &str, norm: &str) -> Option<Command> {
    let p = &*P;
    let trigger = p.timer.find(norm)?;
    // "tắt hẹn giờ", "đừng đếm ngược" ask for the opposite.
    if norm[..trigger.start()].split_whitespace().any(|w| ["tat", "dung", "ngung", "khong", "huy", "bo", "stop", "cancel", "dont", "don't"].contains(&w)) {
        return None;
    }
    // "hẹn giờ 3h chiều" is a time of day, not a length.
    if ["sang", "chieu", "toi nay", "toi mai", " mai", "luc "].iter().any(|w| norm.contains(w)) {
        return None;
    }
    let mut seconds = 0f64;
    let mut used = vec![(trigger.start(), trigger.end())];
    for c in p.span.captures_iter(norm) {
        let mut n: f64 = if &c[1] == "nua" { 0.5 } else { c[1].replace(',', ".").parse().ok()? };
        if c.get(3).is_some() {
            n += 0.5;
        }
        let unit = match &c[2] {
            u if u.starts_with("giay") || u.starts_with('s') => 1.0,
            u if u.starts_with('t') || u.starts_with('h') || u == "gio" => 3600.0,
            _ => 60.0,
        };
        seconds += n * unit;
        let m = c.get(0)?;
        used.push((m.start(), m.end()));
    }
    let seconds = seconds.round() as i64;
    if !(1..=24 * 3600).contains(&seconds) {
        return None;
    }
    // The rest of the message names the countdown (with its accents: one char per char).
    let chars: Vec<char> = orig.trim().chars().collect();
    let trimmed = super::normalize(orig.trim());
    let cut: Vec<(usize, usize)> = [&p.timer, &p.span]
        .iter()
        .flat_map(|r| r.find_iter(&trimmed))
        .map(|m| (trimmed[..m.start()].chars().count(), trimmed[..m.end()].chars().count()))
        .collect();
    let rest: String = chars.iter().enumerate().filter(|(i, _)| !cut.iter().any(|&(a, b)| *i >= a && *i < b)).map(|(_, c)| c).collect();
    const FILLER: &[&str] = &["hina", "oi", "giup", "tôi", "toi", "mình", "minh", "cho", "đặt", "dat", "để", "de", "trong", "nhé", "nhe", "nha", "đi", "di", "for", "a", "set", "please", "start"];
    let words: Vec<&str> = rest.split_whitespace().collect();
    let filler = |w: &&str| FILLER.contains(&w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str());
    let start = words.iter().position(|w| !filler(w)).unwrap_or(words.len());
    let end = words.iter().rposition(|w| !filler(w)).map_or(start, |i| i + 1);
    let label = words[start..end.max(start)].join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    Some(Command::Timer { seconds, label })
}

/// + − × ÷ and brackets.
fn sum(expr: &str) -> Option<f64> {
    let c: Vec<char> = expr.replace('x', "*").replace(',', ".").chars().filter(|c| !c.is_whitespace()).collect();
    fn add(c: &[char], i: &mut usize, depth: u8) -> Option<f64> {
        let mut v = mul(c, i, depth)?;
        while let Some(&op @ ('+' | '-')) = c.get(*i) {
            *i += 1;
            let r = mul(c, i, depth)?;
            v = if op == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn mul(c: &[char], i: &mut usize, depth: u8) -> Option<f64> {
        let mut v = atom(c, i, depth)?;
        while let Some(&op @ ('*' | '/')) = c.get(*i) {
            *i += 1;
            let r = atom(c, i, depth)?;
            v = if op == '*' { v * r } else { v / r };
        }
        Some(v)
    }
    fn atom(c: &[char], i: &mut usize, depth: u8) -> Option<f64> {
        match c.get(*i)? {
            '-' if depth < 20 => {
                *i += 1;
                atom(c, i, depth + 1).map(|v| -v)
            }
            '(' if depth < 20 => {
                *i += 1;
                let v = add(c, i, depth + 1)?;
                (c.get(*i) == Some(&')')).then(|| {
                    *i += 1;
                    v
                })
            }
            _ => {
                let from = *i;
                while c.get(*i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                    *i += 1;
                }
                c[from..*i].iter().collect::<String>().parse().ok()
            }
        }
    }
    let mut i = 0;
    let v = add(&c, &mut i, 0)?;
    (i == c.len() && v.is_finite() && c.iter().any(|c| "+-*/".contains(*c))).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(seconds: i64, label: &str) -> Option<Command> {
        Some(Command::Timer { seconds, label: label.into() })
    }

    #[test]
    fn countdowns() {
        assert_eq!(command("hẹn giờ 10 phút"), timer(600, ""));
        assert_eq!(command("Đếm ngược 25 phút học bài"), timer(1500, "học bài"));
        assert_eq!(command("hen gio 1 tieng 30 phut"), timer(5400, ""));
        assert_eq!(command("đặt hẹn giờ nửa tiếng để luộc trứng nhé"), timer(1800, "luộc trứng"));
        assert_eq!(command("set a timer for 5 minutes"), timer(300, ""));
        assert_eq!(command("hẹn giờ 3h chiều mai"), None);
        assert_eq!(command("20 phút nữa nhắc tôi tắt bếp"), None);
    }

    #[test]
    fn done_and_edits() {
        assert_eq!(command("xong việc nộp báo cáo rồi"), Some(Command::Done { words: ["nop", "bao", "cao"].map(String::from).to_vec() }));
        assert_eq!(command("đã xong họp nhóm"), Some(Command::Done { words: ["hop", "nhom"].map(String::from).to_vec() }));
        assert_eq!(command("hủy lịch họp mai"), Some(Command::CantEdit));
        assert_eq!(command("dời họp sang 4h"), Some(Command::CantEdit));
        assert_eq!(command("nhắc tôi họp 3h chiều mai"), None);
        assert_eq!(command("mai nộp bài cho xong"), None);
        assert_eq!(command("bổ sung lịch họp mai"), None);
        assert_eq!(command("chuyển tiền cho Nam rồi nhắc tôi"), None);
        assert_eq!(command("xong việc thì nhắc tôi gọi mẹ lúc 5h"), None);
        assert_eq!(command("tắt hẹn giờ 10 phút"), None);
    }

    #[test]
    fn small_talk_time_and_sums() {
        assert_eq!(command("Xin chào Hina!"), Some(Command::Greeting));
        assert_eq!(command("cảm ơn em nhé"), Some(Command::Thanks));
        assert_eq!(command("chúc ngủ ngon"), Some(Command::GoodNight));
        assert_eq!(command("mấy giờ rồi?"), Some(Command::Time));
        assert_eq!(command("hôm nay thứ mấy"), Some(Command::Date));
        assert_eq!(command("bạn làm được gì"), Some(Command::Help));
        assert_eq!(command("tính 25*4"), Some(Command::Sum { value: 100.0 }));
        assert_eq!(command("(2+3)*4 = "), Some(Command::Sum { value: 20.0 }));
        assert_eq!(command("15/12"), None);
        assert_eq!(command("mấy giờ họp"), None);
        assert_eq!(command("tuần này có việc gì"), Some(Command::Week { next: false }));
        assert_eq!(command("tuần sau có lịch gì không"), Some(Command::Week { next: true }));
    }
}
