//! Rule-based reading of dates, times and durations in a chat message (Vietnamese and English).
//!
//! Works on the normalized text (lowercase, no diacritics: see [`super::normalize`]), which has
//! one char for every char of the original, so the spans found here can be cut out of the
//! original message to leave the task's title.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use regex::{Captures, Regex};
use std::sync::OnceLock;

/// What the message says about when.
#[derive(Debug, Clone, PartialEq)]
pub struct When {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub minutes: Option<u32>,
    /// True when the message named a day, a time or a duration at all.
    pub found: bool,
    /// Char ranges (in the message) that were read as date/time/duration words.
    pub spans: Vec<(usize, usize)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Period {
    Morning,
    Noon,
    Afternoon,
    Evening,
    Night,
}

/// What was read, before it is turned into a date and time.
#[derive(Default, Debug)]
struct Parts {
    date: Option<NaiveDate>,
    /// Exact moment (from "in 30 minutes").
    at: Option<NaiveDateTime>,
    hour: Option<(u32, u32)>,
    /// am/pm given: the hour needs no guessing.
    meridiem: Option<bool>,
    period: Option<Period>,
    minutes: Option<u32>,
}

struct Rules {
    offset: Regex,
    duration: Regex,
    soft_duration: Regex,
    bare_duration: Regex,
    day_offset: Regex,
    day_word: Regex,
    weekday: Regex,
    week: Regex,
    dmy: Regex,
    day_month_vi: Regex,
    month_en: Regex,
    clock: Regex,
    hour_vi: Regex,
    ampm: Regex,
    at_en: Regex,
    luc: Regex,
    period: Regex,
    half_past: Regex,
    month_word: Regex,
    cjk_offset: Regex,
    cjk_day_offset: Regex,
    cjk_day: Regex,
    cjk_weekday_zh: Regex,
    cjk_weekday_ja: Regex,
    cjk_week: Regex,
    cjk_date: Regex,
    cjk_day_only: Regex,
    cjk_hour: Regex,
    cjk_duration: Regex,
    cjk_period: Regex,
}

/// Chinese / Japanese numerals.
const CN: &str = "[一二两兩三四五六七八九十〇零半]+";
/// Parts of the day in Chinese and Japanese.
const CJK_PERIOD: &str = "凌晨|早上|早晨|上午|中午|下午|傍晚|晚上|夜里|夜裡|夜間|夜间|午前|午後|夕方|朝|昼|夜";

const NUM: &str = r"(\d+(?:[.,]\d+)?|mot|hai|ba|bon|nam|sau|muoi|one|two|three|four|five|ten|half an?|nua|an?)";
const MIN_UNIT: &str = r"(phut|p|tieng|tieng dong ho|gio|minutes?|mins?|hours?|hrs?|h)";

fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| {
        // `\b` counts only ASCII letters and digits as word chars, so "在15:30" still matches.
        let re = |s: &str| Regex::new(&s.replace(r"\b", r"(?-u:\b)")).expect("valid regex");
        Rules {
            // "30 phút nữa", "sau 2 tiếng", "in 2 hours", "1 hour from now", "nửa tiếng nữa"
            offset: re(&format!(
                r"\b(?:(?:sau|in|trong vong)\s+{NUM}\s*{MIN_UNIT}\s*(?:nua|toi|later|from now)?|{NUM}\s*{MIN_UNIT}\s*(?:nua|later|from now))\b"
            )),
            // "trong 30 phút", "mất 2 tiếng", "for 45 minutes", "khoảng 1h"
            duration: re(&format!(r"\b(?:trong|mat|for|takes?|lasting)\s+{NUM}\s*{MIN_UNIT}\b")),
            // "khoảng 3h" / "tầm 9h" is around 3 o'clock: only minutes and "tiếng" are lengths here.
            soft_duration: re(&format!(
                r"\b(?:khoang|tam|about|around)\s+{NUM}\s*(phut|p|tieng|minutes?|mins?|hours?|hrs?)\b"
            )),
            // "45 phút", "2 tiếng", "90 minutes" (not "3 giờ": that's a clock time)
            bare_duration: re(r"\b(\d+(?:[.,]\d+)?|nua)\s*(phut|tieng|minutes?|mins?|hours?|hrs?)\b"),
            // "2 ngày nữa", "sau 3 hôm", "in 3 days"
            day_offset: re(r"\b(?:(?:sau|in)\s+(\d+)\s*(?:ngay|hom|days?)(?:\s*nua)?|(\d+)\s*(?:ngay|hom|days?)\s*(?:nua|later|from now))\b"),
            // A part of the day before "mai" / a weekday is read by `period`; "tối nay" is a
            // phrase because "nay" alone is too common.
            day_word: re(
                r"\b(hom nay|(sang|trua|chieu|toi|dem|khuya) nay|ngay mai|ngay kia|ngay mot|mai|mot|today|tonight|tomorrow|day after tomorrow|this (?:morning|afternoon|evening))\b",
            ),
            weekday: re(
                r"\b(?:(next|this|on)\s+)?(thu\s*(?:2|3|4|5|6|7|hai|ba|tu|nam|sau|bay)|t[2-7]|chu nhat|cn|monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tue|wed|thu|fri|sat|sun)(?:\s+(tuan (?:sau|toi|nay)|next week|this week))?\b",
            ),
            week: re(r"\b(cuoi tuan(?: nay| sau)?|(?:this |next )?weekend|tuan (?:sau|toi)|next week|cuoi thang|end of (?:the )?month)\b"),
            // 15/12, 15-12-2026 (day first)
            dmy: re(r"\b(\d{1,2})[/-](\d{1,2})(?:[/-](\d{2,4}))?\b"),
            // "ngày 15", "ngày 15 tháng 12"
            day_month_vi: re(r"\bngay\s+(\d{1,2})(?:\s*(?:thang|/)\s*(\d{1,2}))?\b"),
            month_en: re(
                r"\b(?:(\d{1,2})(?:st|nd|rd|th)?\s+(?:of\s+)?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*|(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\s+(\d{1,2})(?:st|nd|rd|th)?)\b",
            ),
            // 15:30, 3h30, 9h05
            clock: re(r"\b(\d{1,2})\s*[:h]\s*(\d{2})\b(?:\s*(?:phut|p)\b)?(?:\s*(am|pm))?"),
            // 3h, 3 giờ, 3 giờ rưỡi, 3 giờ 15 (phút), 3 giờ kém 15
            hour_vi: re(r"\b(\d{1,2})\s*(?:h|gio)\b(?:\s*(ruoi|kem\s*(\d{1,2})(?:\s*phut)?|(\d{1,2})\s*(?:phut)?\b))?"),
            ampm: re(r"\b(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)"),
            at_en: re(r"\b(?:at|by|before|until)\s+(\d{1,2})(?::(\d{2}))?\b|\b(noon|midday|midnight)\b"),
            luc: re(r"\b(?:luc|vao luc|truoc)\s+(\d{1,2})\b"),
            period: re(r"\b(buoi\s+)?(sang|trua|chieu|toi|dem|khuya|nua dem|morning|afternoon|evening|night)\b"),
            // "half past 3", "quarter past 4", "quarter to 5", "5 o'clock"
            half_past: re(r"\b(?:(half|quarter)\s+(past|to)\s+(\d{1,2})|(\d{1,2})\s*o'?clock)\b"),
            // "tháng sau", "next month", "đầu tháng sau"
            month_word: re(r"\b(?:dau\s+)?(thang sau|thang toi|next month|beginning of next month)\b"),
            cjk_offset: re(&format!(r"(\d+(?:\.\d+)?|{CN})\s*(?:个|個)?\s*(分钟|分鐘|分|小时|小時|钟头|鐘頭|時間)\s*(?:以后|之后|后|以後|之後|後)")),
            cjk_day_offset: re(&format!(r"(\d+|{CN})\s*(?:天|日)\s*(?:以后|之后|后|以後|之後|後)")),
            cjk_day: re(r"(大后天|大後天|明后天|明後天|明後日|后天|後天|今天|今日|今晚|今夜|今晩|今朝|今早|明天|明日|明早|明晚|明朝|あした|あす|きょう|こんや)"),
            cjk_weekday_zh: re(r"(下下|下个|下個|下|这个|這個|这|這|本)?\s*(?:周|週|星期|礼拜|禮拜)([一二三四五六日天])"),
            cjk_weekday_ja: re(r"(来週|今週|再来週)?\s*の?\s*([月火水木金土日])曜日?"),
            cjk_week: re(r"(下周末|下週末|这周末|這週末|今週末|来週末|周末|週末|下周|下週|下星期|来週|下个月|下個月|来月|月底|月末)"),
            cjk_date: re(r"(?:(\d{4})\s*年\s*)?(\d{1,2})\s*月\s*(\d{1,2})\s*(?:日|号|號)?"),
            cjk_day_only: re(r"(\d{1,2})\s*(日|号|號)"),
            cjk_hour: re(&format!(
                r"({CJK_PERIOD})?\s*(?:の)?\s*(\d{{1,2}}|{CN})\s*(?:点|點|時|时)\s*(半|一刻|三刻|(\d{{1,2}}|{CN})\s*分)?"
            )),
            cjk_duration: re(&format!(r"(?:大概|大约|大約|约|約|用|花|持续|持續|およそ|約)?\s*(\d+(?:\.\d+)?|{CN})\s*(?:个|個)?\s*(分钟|分鐘|分間|小时|小時|钟头|鐘頭|時間)")),
            cjk_period: re(r"(凌晨|早上|早晨|上午|中午|下午|傍晚|晚上|夜里|夜裡|午前|午後|夕方)"),
        }
    })
}

/// A Chinese / Japanese numeral up to 99 ("三" 3, "十二" 12, "二十" 20, "半" 0.5).
fn cn_number(s: &str) -> Option<f64> {
    if s == "半" {
        return Some(0.5);
    }
    let digit = |c: char| "〇一二三四五六七八九".chars().position(|d| d == c).map(|v| v as u32).or(match c {
        '零' => Some(0),
        '两' | '兩' => Some(2),
        _ => None,
    });
    let cs: Vec<char> = s.chars().collect();
    let v = match cs.iter().position(|&c| c == '十') {
        Some(i) => {
            let tens = if i == 0 { 1 } else { digit(cs[i - 1])? };
            let ones = if i + 1 < cs.len() { digit(cs[i + 1])? } else { 0 };
            tens * 10 + ones
        }
        None if cs.len() == 1 => digit(cs[0])?,
        None => return None,
    };
    Some(v as f64)
}

fn number(s: &str) -> Option<f64> {
    if let Some(v) = cn_number(s.trim()) {
        return Some(v);
    }
    Some(match s.trim() {
        "mot" | "one" | "a" | "an" => 1.0,
        "hai" | "two" => 2.0,
        "ba" | "three" => 3.0,
        "bon" | "four" => 4.0,
        "nam" | "five" => 5.0,
        "sau" => 6.0,
        "muoi" | "ten" => 10.0,
        "nua" | "half a" | "half an" => 0.5,
        n => n.replace(',', ".").parse().ok()?,
    })
}

fn unit_minutes(u: &str) -> f64 {
    if u.starts_with('p') || u.starts_with("min") || u.starts_with('分') {
        1.0
    } else {
        60.0
    }
}

fn period_of(w: &str) -> Option<Period> {
    Some(match w {
        "sang" | "morning" | "凌晨" | "早上" | "早晨" | "上午" | "午前" | "朝" | "今朝" | "今早" | "明早" | "明朝" => Period::Morning,
        "trua" | "midday" | "中午" | "昼" => Period::Noon,
        "chieu" | "afternoon" | "下午" | "午後" => Period::Afternoon,
        "toi" | "evening" | "tonight" | "傍晚" | "晚上" | "夕方" | "今晚" | "今夜" | "今晩" | "明晚" | "こんや" => Period::Evening,
        "dem" | "khuya" | "nua dem" | "night" | "夜里" | "夜裡" | "夜間" | "夜间" | "夜" => Period::Night,
        _ => return None,
    })
}

fn weekday_of(w: &str) -> Option<Weekday> {
    let w: String = w.split_whitespace().collect();
    Some(match w.as_str() {
        "thu2" | "thuhai" | "t2" | "monday" | "mon" => Weekday::Mon,
        "thu3" | "thuba" | "t3" | "tuesday" | "tue" => Weekday::Tue,
        "thu4" | "thutu" | "t4" | "wednesday" | "wed" => Weekday::Wed,
        "thu5" | "thunam" | "t5" | "thursday" | "thu" => Weekday::Thu,
        "thu6" | "thusau" | "t6" | "friday" | "fri" => Weekday::Fri,
        "thu7" | "thubay" | "t7" | "saturday" | "sat" => Weekday::Sat,
        "chunhat" | "cn" | "sunday" | "sun" => Weekday::Sun,
        _ => return None,
    })
}

fn month_of(m: &str) -> u32 {
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
        .iter()
        .position(|x| m.starts_with(x))
        .map_or(1, |i| i as u32 + 1)
}

/// The next `wd` after `today` (a week ahead when today is that day).
fn next_weekday(today: NaiveDate, wd: Weekday) -> NaiveDate {
    let ahead = (wd.num_days_from_monday() as i64 - today.weekday().num_days_from_monday() as i64).rem_euclid(7);
    today + Duration::days(if ahead == 0 { 7 } else { ahead })
}

fn monday_next_week(today: NaiveDate) -> NaiveDate {
    today + Duration::days(7 - today.weekday().num_days_from_monday() as i64)
}

/// A day and month with no year: this year, or next year if that day has passed.
fn upcoming(today: NaiveDate, day: u32, month: u32, year: Option<i32>) -> Option<NaiveDate> {
    if let Some(y) = year {
        let y = if y < 100 { 2000 + y } else { y };
        return NaiveDate::from_ymd_opt(y, month, day);
    }
    let d = NaiveDate::from_ymd_opt(today.year(), month, day)?;
    if d < today { NaiveDate::from_ymd_opt(today.year() + 1, month, day) } else { Some(d) }
}

/// Collects matches without letting two rules read the same words.
struct Scan<'a> {
    norm: &'a str,
    taken: Vec<(usize, usize)>,
}

impl Scan<'_> {
    /// Matches of `re` that don't overlap anything already read; each one is claimed if `f`
    /// accepts it.
    /// A match that runs into words already read is tried again from just after them
    /// ("今夜8時": "夜8時" overlaps "今夜", so "8時" is read).
    fn each(&mut self, re: &Regex, mut f: impl FnMut(&Captures) -> bool) {
        let mut at = 0;
        while at <= self.norm.len() {
            let Some(c) = re.captures_at(self.norm, at) else { break };
            let m = c.get(0).unwrap();
            let (s, e) = (m.start(), m.end());
            if let Some(&(_, b)) = self.taken.iter().find(|&&(a, b)| s < b && a < e) {
                at = if b > at { b } else { e.max(at + 1) };
                while at < self.norm.len() && !self.norm.is_char_boundary(at) {
                    at += 1;
                }
                continue;
            }
            if f(&c) {
                self.taken.push((s, e));
            }
            // An empty match must still move on.
            at = if e > s { e } else { e + self.norm[e..].chars().next().map_or(1, char::len_utf8) };
        }
    }
}

/// Read when: `norm` is the normalized message, `orig` the original (same number of chars),
/// `now` the local time.
pub fn parse(norm: &str, orig: &str, now: NaiveDateTime) -> When {
    let r = rules();
    let today = now.date();
    let mut p = Parts::default();
    let mut scan = Scan { norm, taken: Vec::new() };
    // The original text at a byte range of `norm` (they have the same chars).
    let orig_chars: Vec<char> = orig.chars().collect();
    let char_at = |byte: usize| norm[..byte].chars().count();
    let original = |s: usize, e: usize| -> String { orig_chars[char_at(s)..char_at(e)].iter().collect::<String>().to_lowercase() };

    scan.each(&r.offset, |c| {
        let g = |i| c.get(i).map(|m| m.as_str());
        let (n, u) = match (g(1), g(2)) {
            (Some(n), Some(u)) => (n, u),
            _ => (g(3).unwrap_or(""), g(4).unwrap_or("")),
        };
        // "trong vòng 2 tiếng" with no "nữa" is a duration, read below.
        let whole = c.get(0).unwrap().as_str();
        if whole.starts_with("trong vong") && !whole.ends_with("nua") {
            return false;
        }
        // "sau 5h (chiều)" is after 5 o'clock, not 5 hours from now.
        if whole.starts_with("sau") && matches!(u, "h" | "gio") && !whole.ends_with("nua") {
            return false;
        }
        match number(n) {
            Some(v) if v > 0.0 => {
                p.at = Some(now + Duration::minutes((v * unit_minutes(u)).round() as i64));
                true
            }
            _ => false,
        }
    });
    scan.each(&r.cjk_offset, |c| match number(&c[1]) {
        Some(v) if v > 0.0 => {
            p.at = Some(now + Duration::minutes((v * unit_minutes(&c[2])).round() as i64));
            true
        }
        _ => false,
    });
    let set_minutes = |c: &Captures, p: &mut Parts| match number(&c[1]) {
        Some(v) if v > 0.0 => {
            p.minutes = Some((v * unit_minutes(&c[2])).round() as u32);
            true
        }
        _ => false,
    };
    scan.each(&r.duration, |c| set_minutes(c, &mut p));
    scan.each(&r.soft_duration, |c| set_minutes(c, &mut p));
    scan.each(&r.day_offset, |c| {
        let n: i64 = c.get(1).or(c.get(2)).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        if n <= 0 || n > 366 {
            return false;
        }
        p.date = Some(today + Duration::days(n));
        true
    });
    scan.each(&r.cjk_day_offset, |c| match number(&c[1]) {
        Some(n) if (1.0..=366.0).contains(&n) => {
            p.date = Some(today + Duration::days(n as i64));
            true
        }
        _ => false,
    });
    scan.each(&r.day_word, |c| {
        let word = c.get(1).unwrap();
        // "mãi" (forever) and "một" (one) look like "mai" / "mốt" without accents.
        let o = original(word.start(), word.end());
        let w = word.as_str();
        let d = match w {
            "mai" if o != "mai" => return false,
            // "gọi cho Mai": a name, written with a capital inside the sentence.
            "mai" if char_at(word.start()) > 0 && orig_chars[char_at(word.start())] == 'M' => return false,
            "mot" if o != "mốt" => return false,
            "ngay mai" | "mai" | "tomorrow" => today + Duration::days(1),
            "ngay kia" | "ngay mot" | "mot" | "day after tomorrow" => today + Duration::days(2),
            _ => today,
        };
        p.date = Some(d);
        if w == "tonight" {
            p.period = Some(Period::Evening);
        } else if let Some(rest) = w.strip_prefix("this ") {
            p.period = period_of(rest);
        } else if let Some(pw) = c.get(2) {
            p.period = period_of(pw.as_str());
        }
        true
    });
    scan.each(&r.cjk_day, |c| {
        let w = &c[1];
        let days = match w {
            "大后天" | "大後天" => 3,
            "明后天" | "明後天" | "明後日" | "后天" | "後天" => 2,
            "明天" | "明日" | "明早" | "明晚" | "明朝" | "あした" | "あす" => 1,
            _ => 0,
        };
        p.date = Some(today + Duration::days(days));
        if let Some(pd) = period_of(w) {
            p.period = Some(pd);
        }
        true
    });
    scan.each(&r.weekday, |c| {
        let Some(wd) = weekday_of(&c[2]) else { return false };
        // Short English names ("thu", "sat"…) are also Vietnamese words ("thu tiền"): they
        // need "on" / "next" / "this" in front.
        let short = matches!(&c[2], "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun");
        if short && c.get(1).is_none() {
            return false;
        }
        let next_week = c.get(3).is_some_and(|m| !m.as_str().ends_with("nay") && m.as_str() != "this week")
            || c.get(1).is_some_and(|m| m.as_str() == "next");
        p.date = Some(if next_week {
            monday_next_week(today) + Duration::days(wd.num_days_from_monday() as i64)
        } else {
            next_weekday(today, wd)
        });
        true
    });
    let cjk_wd = |n: &str| -> Option<Weekday> {
        Some(match n {
            "一" | "月" => Weekday::Mon,
            "二" | "火" => Weekday::Tue,
            "三" | "水" => Weekday::Wed,
            "四" | "木" => Weekday::Thu,
            "五" | "金" => Weekday::Fri,
            "六" | "土" => Weekday::Sat,
            "日" | "天" => Weekday::Sun,
            _ => return None,
        })
    };
    let on_weekday = |wd: Weekday, weeks_ahead: i64, p: &mut Parts| {
        p.date = Some(match weeks_ahead {
            0 => next_weekday(today, wd),
            n => monday_next_week(today) + Duration::days(7 * (n - 1) + wd.num_days_from_monday() as i64),
        });
        true
    };
    scan.each(&r.cjk_weekday_zh, |c| {
        let Some(wd) = cjk_wd(&c[2]) else { return false };
        let ahead = match c.get(1).map(|m| m.as_str()) {
            Some("下下") => 2,
            Some("下" | "下个" | "下個") => 1,
            _ => 0,
        };
        on_weekday(wd, ahead, &mut p)
    });
    scan.each(&r.cjk_weekday_ja, |c| {
        let Some(wd) = cjk_wd(&c[2]) else { return false };
        let ahead = match c.get(1).map(|m| m.as_str()) {
            Some("再来週") => 2,
            Some("来週") => 1,
            _ => 0,
        };
        on_weekday(wd, ahead, &mut p)
    });
    scan.each(&r.week, |c| {
        let w = &c[1];
        p.date = Some(if w.contains("thang") || w.contains("month") {
            let first_next = if today.month() == 12 {
                NaiveDate::from_ymd_opt(today.year() + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(today.year(), today.month() + 1, 1)
            };
            first_next.unwrap_or(today) - Duration::days(1)
        } else if w.contains("cuoi") || w.contains("weekend") {
            let sat = if today.weekday() == Weekday::Sat { today } else { next_weekday(today, Weekday::Sat) };
            if w.ends_with("sau") || w.starts_with("next") { sat + Duration::days(7) } else { sat }
        } else {
            monday_next_week(today)
        });
        true
    });
    let next_month_first = || {
        let (y, m) = if today.month() == 12 { (today.year() + 1, 1) } else { (today.year(), today.month() + 1) };
        NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today)
    };
    let saturday = || if today.weekday() == Weekday::Sat { today } else { next_weekday(today, Weekday::Sat) };
    scan.each(&r.cjk_week, |c| {
        let w = &c[1];
        p.date = Some(match w {
            "下周末" | "下週末" | "来週末" => saturday() + Duration::days(7),
            "这周末" | "這週末" | "今週末" | "周末" | "週末" => saturday(),
            "下周" | "下週" | "下星期" | "来週" => monday_next_week(today),
            "下个月" | "下個月" | "来月" => next_month_first(),
            _ => next_month_first() - Duration::days(1), // 月底 / 月末
        });
        true
    });
    scan.each(&r.month_word, |_| {
        p.date = Some(next_month_first());
        true
    });
    scan.each(&r.dmy, |c| {
        let (d, m): (u32, u32) = (c[1].parse().unwrap_or(0), c[2].parse().unwrap_or(0));
        let y = c.get(3).and_then(|y| y.as_str().parse().ok());
        // "3-4 người" is a range: a dash date needs its year.
        if y.is_none() && c[0].contains('-') {
            return false;
        }
        match upcoming(today, d, m, y) {
            Some(date) => {
                p.date = Some(date);
                true
            }
            None => false,
        }
    });
    scan.each(&r.day_month_vi, |c| {
        let d: u32 = c[1].parse().unwrap_or(0);
        let date = match c.get(2).and_then(|m| m.as_str().parse().ok()) {
            Some(m) => upcoming(today, d, m, None),
            None => {
                // "ngày 15": this month, or next month if it has passed.
                let this = NaiveDate::from_ymd_opt(today.year(), today.month(), d);
                match this {
                    Some(x) if x >= today => Some(x),
                    _ => {
                        let (y, m) = if today.month() == 12 { (today.year() + 1, 1) } else { (today.year(), today.month() + 1) };
                        NaiveDate::from_ymd_opt(y, m, d)
                    }
                }
            }
        };
        match date {
            Some(x) => {
                p.date = Some(x);
                true
            }
            None => false,
        }
    });
    scan.each(&r.month_en, |c| {
        let (d, m) = match (c.get(1), c.get(2)) {
            (Some(d), Some(m)) => (d.as_str(), m.as_str()),
            _ => (c.get(4).map_or("", |m| m.as_str()), c.get(3).map_or("", |m| m.as_str())),
        };
        match d.parse().ok().and_then(|d| upcoming(today, d, month_of(m), None)) {
            Some(x) => {
                p.date = Some(x);
                true
            }
            None => false,
        }
    });
    scan.each(&r.cjk_date, |c| {
        let (m, d): (u32, u32) = (c[2].parse().unwrap_or(0), c[3].parse().unwrap_or(0));
        match upcoming(today, d, m, c.get(1).and_then(|y| y.as_str().parse().ok())) {
            Some(x) => {
                p.date = Some(x);
                true
            }
            None => false,
        }
    });
    scan.each(&r.cjk_day_only, |c| {
        // "3日間" / "3日後" are lengths and offsets, not the 3rd.
        let after = &norm[c.get(0).unwrap().end()..];
        if c[2] == *"日" && (after.starts_with('間') || after.starts_with('後') || after.starts_with('后')) {
            return false;
        }
        let d: u32 = c[1].parse().unwrap_or(0);
        let this = NaiveDate::from_ymd_opt(today.year(), today.month(), d);
        let date = match this {
            Some(x) if x >= today => Some(x),
            _ => NaiveDate::from_ymd_opt(next_month_first().year(), next_month_first().month(), d),
        };
        match date {
            Some(x) => {
                p.date = Some(x);
                true
            }
            None => false,
        }
    });
    let set_hour = |h: u32, m: u32, mer: Option<&str>, p: &mut Parts| -> bool {
        if p.hour.is_some() || m > 59 {
            return false;
        }
        let pm = mer.map(|x| x.starts_with('p'));
        let ok = match pm {
            Some(_) => (1..=12).contains(&h),
            None => h <= 24,
        };
        if !ok {
            return false;
        }
        p.hour = Some((h % 24, m));
        p.meridiem = pm;
        true
    };
    scan.each(&r.clock, |c| set_hour(c[1].parse().unwrap_or(99), c[2].parse().unwrap_or(99), c.get(3).map(|m| m.as_str()), &mut p));
    scan.each(&r.ampm, |c| {
        let m = c.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(99));
        set_hour(c[1].parse().unwrap_or(99), m, Some(&c[3]), &mut p)
    });
    scan.each(&r.hour_vi, |c| {
        let h: u32 = c[1].parse().unwrap_or(99);
        let (h, m) = match (c.get(2).map(|m| m.as_str()), c.get(3), c.get(4)) {
            (Some("ruoi"), _, _) => (h, 30),
            (_, Some(k), _) => {
                // "3 giờ kém 15" = 2:45
                let k: u32 = k.as_str().parse().unwrap_or(99);
                if k == 0 || k >= 60 || h == 0 {
                    return false;
                }
                (h - 1, 60 - k)
            }
            (_, _, Some(m)) => (h, m.as_str().parse().unwrap_or(99)),
            _ => (h, 0),
        };
        set_hour(h, m, None, &mut p)
    });
    scan.each(&r.half_past, |c| {
        if let Some(h) = c.get(4) {
            return set_hour(h.as_str().parse().unwrap_or(99), 0, None, &mut p);
        }
        let h: u32 = c[3].parse().unwrap_or(99);
        let quarter = &c[1] == "quarter";
        let (h, m) = match (&c[2], quarter) {
            ("past", false) => (h, 30),
            ("past", true) => (h, 15),
            (_, _) if h == 0 || h > 12 => return false,
            ("to", true) => (h - 1, 45),
            _ => (h - 1, 30),
        };
        set_hour(h, m, None, &mut p)
    });
    scan.each(&r.cjk_hour, |c| {
        // "1時間" is a length (read below), not 1 o'clock.
        if norm[c.get(0).unwrap().end()..].starts_with('間') {
            return false;
        }
        let Some(h) = number(&c[2]).filter(|h| h.fract() == 0.0 && *h <= 24.0) else { return false };
        let m = match c.get(3).map(|m| m.as_str()) {
            Some("半") => 30.0,
            Some("一刻") => 15.0,
            Some("三刻") => 45.0,
            Some(_) => c.get(4).and_then(|m| number(m.as_str())).unwrap_or(99.0),
            None => 0.0,
        };
        if !set_hour(h as u32, m as u32, None, &mut p) {
            return false;
        }
        if let Some(pw) = c.get(1) {
            p.period = period_of(pw.as_str());
        }
        true
    });
    // Plain lengths ("45 phút") after the clock times, so "3 giờ 15 phút" stays a time.
    scan.each(&r.bare_duration, |c| p.minutes.is_none() && set_minutes(c, &mut p));
    scan.each(&r.cjk_duration, |c| match number(&c[1]) {
        Some(v) if v > 0.0 && p.minutes.is_none() => {
            p.minutes = Some((v * unit_minutes(&c[2])).round() as u32);
            true
        }
        _ => false,
    });
    scan.each(&r.at_en, |c| {
        if let Some(w) = c.get(3) {
            if p.hour.is_some() {
                return false;
            }
            if w.as_str() == "midnight" {
                p.hour = Some((23, 59));
            } else {
                p.hour = Some((12, 0));
            }
            p.meridiem = Some(w.as_str() != "midnight");
            return true;
        }
        let m = c.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(99));
        set_hour(c[1].parse().unwrap_or(99), m, None, &mut p)
    });
    scan.each(&r.luc, |c| set_hour(c[1].parse().unwrap_or(99), 0, None, &mut p));
    scan.each(&r.period, |c| {
        if p.period.is_some() {
            return false;
        }
        // "tối" alone could be "tôi" typed without accents: only trust it with an hour, "buổi",
        // or the real accent.
        let w = c.get(2).unwrap();
        if w.as_str() == "toi" && c.get(1).is_none() && original(w.start(), w.end()) != "tối" && p.hour.is_none() {
            return false;
        }
        if w.as_str() == "toi" && original(w.start(), w.end()) == "tôi" {
            return false;
        }
        p.period = period_of(w.as_str());
        p.period.is_some()
    });

    scan.each(&r.cjk_period, |c| {
        if p.period.is_some() {
            return false;
        }
        p.period = period_of(&c[1]);
        p.period.is_some()
    });
    // Byte ranges -> char ranges.
    let mut spans: Vec<(usize, usize)> = scan.taken.iter().map(|&(s, e)| (char_at(s), char_at(e))).collect();
    spans.sort();
    let found = !spans.is_empty();
    let (date, time) = resolve(&p, now);
    When { date, time, minutes: p.minutes, found, spans }
}

/// Turn what was read into a date and a start time, guessing am/pm when it wasn't said.
fn resolve(p: &Parts, now: NaiveDateTime) -> (NaiveDate, Option<NaiveTime>) {
    let today = now.date();
    if let Some(at) = p.at {
        return (at.date(), Some(at.time().with_second(0)));
    }
    let Some((h, m)) = p.hour else {
        return (p.date.unwrap_or(today), None);
    };
    let mut h = h;
    match (p.meridiem, p.period) {
        (Some(true), _) if h < 12 => h += 12,
        (Some(false), _) if h == 12 => h = 0,
        (Some(_), _) => {}
        (None, Some(Period::Afternoon | Period::Evening)) if h < 12 => h += 12,
        (None, Some(Period::Night)) if (6..12).contains(&h) => h += 12,
        (None, Some(Period::Noon)) if h < 4 => h += 12,
        (None, Some(Period::Morning)) if h == 12 => h = 0,
        (None, Some(_)) => {}
        (None, None) if (1..12).contains(&h) => {
            // No am/pm: on a named day, 1–6 means the afternoon; for today, the next time
            // it comes.
            match p.date {
                Some(_) if h <= 6 => h += 12,
                Some(_) => {}
                None => {
                    let am = NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default();
                    if am <= now.time() || h <= 6 {
                        let pm = NaiveTime::from_hms_opt(h + 12, m, 0).unwrap_or_default();
                        if pm > now.time() {
                            h += 12;
                        }
                    }
                }
            }
        }
        (None, None) => {}
    }
    // "12h đêm" is midnight, the start of the next day.
    let midnight = h == 12 && p.meridiem.is_none() && p.period == Some(Period::Night);
    if midnight {
        h = 0;
    }
    let time = NaiveTime::from_hms_opt(h.min(23), m, 0);
    let date = match (p.date, time) {
        (Some(d), _) if midnight => d + Duration::days(1),
        (Some(d), _) => d,
        // A time with no day: today, or tomorrow if it has passed.
        (None, Some(t)) if t <= now.time() => today + Duration::days(1),
        _ => today,
    };
    (date, time)
}

trait WithSecond {
    fn with_second(self, s: u32) -> Self;
}
impl WithSecond for NaiveTime {
    fn with_second(self, s: u32) -> Self {
        chrono::Timelike::with_second(&self, s).unwrap_or(self)
    }
}
