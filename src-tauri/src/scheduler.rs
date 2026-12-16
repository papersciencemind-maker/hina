//! Background rhythm (spec §4): note timers, health reminders, time-of-day
//! periods, birthday/holiday events, Do Not Disturb.

use crate::memory;
use crate::state::{AppState, state};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    pub id: String,
    pub at: DateTime<Local>,
    pub label: String,
    /// When the underlying event happens (for "meeting at 15:00" reminders at 14:45).
    pub event_at: Option<DateTime<Local>>,
    /// Countdowns (the ⏱️ panel, "remind me in 20 minutes"): when it was started.
    #[serde(default)]
    pub started: Option<DateTime<Local>>,
}

fn timers_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("timers.json")
}

pub fn load_timers(data_dir: &Path) -> Vec<Timer> {
    std::fs::read_to_string(timers_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_timers(data_dir: &Path, timers: &[Timer]) {
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(timers_path(data_dir), serde_json::to_vec_pretty(timers).unwrap_or_default());
}

pub fn add_timer(app: &AppHandle, at: DateTime<Local>, label: &str, event_at: Option<DateTime<Local>>) -> Timer {
    push_timer(app, Timer { id: crate::files::new_id("timer"), at, label: label.to_string(), event_at, started: None })
}

/// A countdown of `seconds` from now. Several can run side by side.
pub fn start_countdown(app: &AppHandle, seconds: i64, label: &str) -> Timer {
    let now = Local::now();
    let at = now + Duration::seconds(seconds);
    push_timer(app, Timer { id: crate::files::new_id("timer"), at, label: label.trim().to_string(), event_at: None, started: Some(now) })
}

fn push_timer(app: &AppHandle, t: Timer) -> Timer {
    let st = state(app);
    let mut timers = st.timers.lock().unwrap();
    timers.push(t.clone());
    timers.sort_by_key(|t| t.at);
    save_timers(&st.data_dir, &timers);
    let _ = app.emit("timers://changed", &*timers);
    t
}

// ---------- natural-language time in notes ----------

static TIME_RE: LazyLock<Regex> = LazyLock::new(|| {
    // 15:30 | 3h | 3h30 | 3 giờ | 3 pm | 3:30pm | 15時 | 3点 | 3點
    Regex::new(r"(?i)(\d{1,2})\s*(?:(?:[:h]|giờ|gio|時|点|點)\s*(\d{2})?|\s*(am|pm))(?:\s*(am|pm|chiều|chieu|tối|toi|sáng|sang|trưa|trua))?").unwrap()
});

/// Find a time-of-day in a note and turn it into the next matching instant.
/// Handles VI/EN/JA/ZH hints: chiều/tối/pm/午後/下午 (+12), ngày mai/tomorrow/明日/明天 (+1 day).
pub fn parse_note_time(text: &str, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let lower = text.to_lowercase();
    let caps = TIME_RE.captures(&lower)?;
    let mut hour: u32 = caps.get(1)?.as_str().parse().ok()?;
    let minute: u32 = caps.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
    let suffix = caps.get(3).or(caps.get(4)).map(|m| m.as_str()).unwrap_or("");
    let afternoon_words = ["chiều", "tối", " pm", "午後", "下午", "晚上"];
    let pm = matches!(suffix, "pm" | "chiều" | "chieu" | "tối" | "toi")
        || afternoon_words.iter().any(|w| lower.contains(w));
    let am = matches!(suffix, "am" | "sáng" | "sang");
    if hour > 23 || minute > 59 {
        return None;
    }
    if pm && hour < 12 {
        hour += 12;
    } else if am && hour == 12 {
        hour = 0;
    }
    let tomorrow = ["ngày mai", "ngay mai", "mai ", "tomorrow", "明日", "明天"].iter().any(|w| lower.contains(w));
    let mut date = now.date_naive();
    if tomorrow {
        date += Duration::days(1);
    }
    let naive = date.and_time(NaiveTime::from_hms_opt(hour, minute, 0)?);
    let mut at = Local.from_local_datetime(&naive).single()?;
    if at <= now && !tomorrow {
        at += Duration::days(1);
    }
    Some(at)
}

// ---------- periods & events ----------

pub fn period(hour: u32) -> &'static str {
    match hour {
        6 => "wake",
        7..=17 => "active",
        18..=20 => "relax",
        _ => "bedtime",
    }
}

/// Gregorian dates of Tết Nguyên Đán (Lunar New Year's Day).
const TET: [(i32, u32, u32); 12] = [
    (2025, 1, 29), (2026, 2, 17), (2027, 2, 6), (2028, 1, 26), (2029, 2, 13), (2030, 2, 3),
    (2031, 1, 23), (2032, 2, 11), (2033, 1, 31), (2034, 2, 19), (2035, 2, 8), (2036, 1, 28),
];

pub fn event_for(date: NaiveDate, birthday: Option<(u32, u32)>) -> Option<&'static str> {
    let (m, d) = (date.month(), date.day());
    if birthday == Some((m, d)) {
        return Some("birthday");
    }
    for (y, tm, td) in TET {
        if let Some(t) = NaiveDate::from_ymd_opt(y, tm, td) {
            let diff = (date - t).num_days();
            if (-1..=3).contains(&diff) {
                return Some("tet");
            }
        }
    }
    match (m, d) {
        (12, 24) | (12, 25) => Some("christmas"),
        (10, 31) => Some("halloween"),
        (1, 1) => Some("newyear"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rhythm {
    pub period: &'static str,
    pub hour: u32,
    pub event: Option<&'static str>,
    pub dnd: bool,
}

pub fn rhythm_now(st: &AppState) -> Rhythm {
    let now = Local::now();
    let s = st.settings();
    let profile = memory::read_profile(&st.memory_dir());
    Rhythm {
        period: period(now.hour()),
        hour: now.hour(),
        event: event_for(now.date_naive(), profile.birthday_md()),
        dnd: s.dnd || s.in_quiet_hours(now.hour()),
    }
}

/// Notification text for a timer: its label, the event time for note reminders, the length of a countdown.
pub fn alarm_text(t: &Timer) -> String {
    let mut text = t.label.clone();
    if let Some(e) = t.event_at {
        text.push_str(&format!(" ({})", e.format("%H:%M")));
    }
    if let Some(start) = t.started {
        let secs = (t.at - start).num_seconds().max(0);
        let length = if secs % 60 == 0 { format!("{} min", secs / 60) } else { format!("{}:{:02}", secs / 60, secs % 60) };
        text = if text.is_empty() { format!("⏱️ {length}") } else { format!("⏱️ {text} · {length}") };
    }
    text
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// A timer or task time: bring Hina out, unless she is hiding and the user asked for
/// notifications only.
fn alert_pet(app: &AppHandle) {
    let st = state(app);
    if st.peeking.load(std::sync::atomic::Ordering::SeqCst) && st.settings().hidden_alerts == "notify" {
        return;
    }
    crate::window::show_pet(app);
}

/// Advance one health-reminder slot (`(next time, interval it was planned with)`).
/// Returns `None` when the reminder is off, else whether it is due now. A due reminder,
/// or a changed interval, plans the next one `minutes` from now.
fn reminder_due(
    slot: &mut Option<(DateTime<Local>, u32)>,
    on: bool,
    minutes: u32,
    now: DateTime<Local>,
) -> Option<bool> {
    if !on {
        *slot = None;
        return None;
    }
    let next = now + Duration::minutes(minutes as i64);
    match *slot {
        Some((at, planned)) if planned == minutes => {
            let due = now >= at;
            if due {
                *slot = Some((next, minutes));
            }
            Some(due)
        }
        _ => {
            *slot = Some((next, minutes));
            Some(false)
        }
    }
}

/// Percent of the storage limit in use, when it is 90% or more.
pub fn storage_warning(bytes: u64, limit_mb: u32) -> Option<u64> {
    let limit = limit_mb as u64 * 1024 * 1024;
    let percent = (bytes * 100).checked_div(limit).unwrap_or(100);
    (percent >= 90).then_some(percent)
}

/// Timers are checked every second (countdowns should end on time); everything else every 15 s.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_period = "";
        let mut last_date: Option<NaiveDate> = None;
        let mut next_water: Option<(DateTime<Local>, u32)> = None;
        let mut next_stretch: Option<(DateTime<Local>, u32)> = None;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
        let mut ticks: u64 = 0;
        let mut storage_day: Option<NaiveDate> = None;
        // "When Hina is first opened today" means the day she was started.
        let launch_day = Local::now().date_naive();
        loop {
            interval.tick().await;
            let st = app.state::<AppState>();
            let now = Local::now();

            // Timers and countdowns: fire even in DND (the user asked for them).
            let due: Vec<Timer> = {
                let mut timers = st.timers.lock().unwrap();
                let (due, keep): (Vec<_>, Vec<_>) = timers.drain(..).partition(|t| t.at <= now);
                *timers = keep;
                if !due.is_empty() {
                    save_timers(&st.data_dir, &timers);
                    let _ = app.emit("timers://changed", &*timers);
                }
                due
            };
            for t in due {
                alert_pet(&app);
                let _ = app.emit("pet://alarm", &t);
                notify(&app, "⏰ Hina", &alarm_text(&t));
            }

            ticks += 1;
            if ticks % 15 != 1 {
                continue;
            }
            st.flush_settings();
            let rhythm = rhythm_now(&st);
            let s = st.settings();

            // Once a day (and at start): delete chat history past its age, check the storage limit.
            if storage_day != Some(now.date_naive()) {
                storage_day = Some(now.date_naive());
                let gone = crate::history::prune(&st.data_dir, s.history_days, now.date_naive());
                if gone > 0 {
                    eprintln!("[history] deleted {gone} day(s) older than {} days", s.history_days);
                }
                let (chat, memory) = st.storage_used();
                if let Some(percent) = storage_warning(chat + memory, s.storage_limit_mb) {
                    let _ = app.emit("pet://storage", percent);
                    notify(&app, "💾 Hina", &format!("Chat history and memory: {percent}% of the {} MB limit", s.storage_limit_mb));
                }
            }

            if rhythm.period != last_period {
                last_period = rhythm.period;
                let _ = app.emit("pet://rhythm", &rhythm);
            }
            if last_date != Some(now.date_naive()) {
                last_date = Some(now.date_naive());
                let _ = app.emit("pet://rhythm", &rhythm);
            }

            // Task calendar: start times, planned durations, the day's plan. Starts 15 s after launch,
            // so the pet window is listening.
            let events = if ticks < 16 {
                Vec::new()
            } else {
                let mut book = st.tasks.lock().unwrap();
                let before = book.clone();
                let agenda_at = s.agenda_time.as_deref().and_then(|t| crate::tasks::parse_time(t).ok());
                let opened = s.agenda_at_start && now.date_naive() == launch_day;
                // Good morning (and the fun fact) comes before the day's plan.
                let morning_at = s.morning_time.as_deref().and_then(|t| crate::tasks::parse_time(t).ok());
                let mut events: Vec<_> =
                    book.morning(now, rhythm.dnd, morning_at, s.morning_at_start && now.date_naive() == launch_day).into_iter().collect();
                events.extend(book.tick(now, rhythm.dnd, agenda_at, opened));
                let night_at = s.night_time.as_deref().and_then(|t| crate::tasks::parse_time(t).ok());
                events.extend(book.night(now, rhythm.dnd, night_at));
                let review_at = s.review_time.as_deref().and_then(|t| crate::tasks::parse_time(t).ok());
                events.extend(book.review(now, rhythm.dnd, review_at));
                if *book != before {
                    crate::tasks::save(&st.data_dir, &book);
                }
                if !events.is_empty() {
                    let _ = app.emit("tasks://changed", &book.tasks);
                }
                events
            };
            for e in events {
                alert_pet(&app);
                let body = match &e {
                    crate::tasks::TaskEvent::Start { title, .. } => format!("▶ {title}"),
                    crate::tasks::TaskEvent::Due { title } => format!("⏰ {title}"),
                    // The pet window words the day's plan and sends it on (see `log_said`).
                    crate::tasks::TaskEvent::Agenda { .. }
                    | crate::tasks::TaskEvent::Review { .. }
                    | crate::tasks::TaskEvent::Morning
                    | crate::tasks::TaskEvent::Night => String::new(),
                };
                let _ = app.emit("pet://task", &e);
                if !body.is_empty() {
                    notify(&app, "📅 Hina", &body);
                }
            }

            // Health reminders: fixed intervals (e.g. what a doctor recommends). Skipped in DND,
            // then the next one is counted from now. While she hides, the pet window sends them
            // as system notifications.
            let mut fired = false;
            let pause = rhythm.dnd;
            for (kind, on, minutes, slot) in [
                ("water", s.reminders && s.water_reminder, s.water_minutes, &mut next_water),
                ("stretch", s.reminders && s.stretch_reminder, s.stretch_minutes, &mut next_stretch),
            ] {
                if reminder_due(slot, on, minutes, now) != Some(true) || pause {
                    continue;
                }
                if fired {
                    // Both due together: let the second one wait a little instead of talking over the first.
                    *slot = Some((now + Duration::minutes(2), minutes));
                    continue;
                }
                fired = true;
                let _ = app.emit("pet://reminder", kind);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 3, h, m, 0).unwrap()
    }

    #[test]
    fn alarm_text_names_the_countdown() {
        let t = |label: &str, secs: i64| Timer {
            id: "x".into(),
            at: at(9, 0) + Duration::seconds(secs),
            label: label.into(),
            event_at: None,
            started: Some(at(9, 0)),
        };
        assert_eq!(alarm_text(&t("", 1800)), "⏱️ 30 min");
        assert_eq!(alarm_text(&t("Tea", 90)), "⏱️ Tea · 1:30");
        let note = Timer { started: None, event_at: Some(at(15, 0)), ..t("Meeting", 0) };
        assert_eq!(alarm_text(&note), "Meeting (15:00)");
    }

    #[test]
    fn health_reminders_follow_their_interval() {
        let mut slot = None;
        assert_eq!(reminder_due(&mut slot, true, 30, at(9, 0)), Some(false));
        assert_eq!(reminder_due(&mut slot, true, 30, at(9, 29)), Some(false));
        assert_eq!(reminder_due(&mut slot, true, 30, at(9, 30)), Some(true));
        assert_eq!(slot, Some((at(10, 0), 30)));
        // Changing the interval re-plans from now.
        assert_eq!(reminder_due(&mut slot, true, 20, at(9, 40)), Some(false));
        assert_eq!(slot, Some((at(10, 0), 20)));
        // Off clears it.
        assert_eq!(reminder_due(&mut slot, false, 20, at(9, 50)), None);
        assert_eq!(slot, None);
    }

    #[test]
    fn parses_vietnamese_and_english_times() {
        let now = at(10, 0);
        assert_eq!(parse_note_time("Chiều nay họp lúc 3h", now), Some(at(15, 0)));
        assert_eq!(parse_note_time("Meeting at 3 PM today", now), Some(at(15, 0)));
        assert_eq!(parse_note_time("gọi mẹ lúc 14:30", now), Some(at(14, 30)));
        assert_eq!(parse_note_time("15時に会議", now), Some(at(15, 0)));
        assert_eq!(parse_note_time("下午3点开会", now), Some(at(15, 0)));
        assert_eq!(parse_note_time("buy milk", now), None);
    }

    #[test]
    fn past_time_rolls_to_tomorrow_and_tomorrow_word() {
        let now = at(16, 0);
        let t = parse_note_time("call at 9:00", now).unwrap();
        assert_eq!((t.day(), t.hour()), (4, 9));
        let t = parse_note_time("tomorrow 8h", at(7, 0)).unwrap();
        assert_eq!((t.day(), t.hour()), (4, 8));
    }

    #[test]
    fn periods_and_events() {
        assert_eq!(period(6), "wake");
        assert_eq!(period(12), "active");
        assert_eq!(period(19), "relax");
        assert_eq!(period(2), "bedtime");
        let d = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        assert_eq!(event_for(d(12, 25), None), Some("christmas"));
        assert_eq!(event_for(d(2, 17), None), Some("tet"));
        assert_eq!(event_for(d(5, 17), Some((5, 17))), Some("birthday"));
        assert_eq!(event_for(d(6, 1), None), None);
    }

    #[test]
    fn storage_warns_from_ninety_percent() {
        assert_eq!(storage_warning(89 * 1024 * 1024, 100), None);
        assert_eq!(storage_warning(90 * 1024 * 1024, 100), Some(90));
        assert_eq!(storage_warning(250 * 1024 * 1024, 100), Some(250));
    }
}
