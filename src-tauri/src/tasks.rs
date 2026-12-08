//! Task calendar: the user's to-do list with dates, start times and planned durations.
//!
//! Runs on the computer's clock alone (no AI): the scheduler calls [`tick`] every 15 s and Hina
//! announces what is due. The AI can also add, list and complete tasks through chat tools.

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// "YYYY-MM-DD"
    pub date: String,
    /// Start time "HH:MM", if the task has one.
    pub time: Option<String>,
    /// Planned duration in minutes: Hina says when it is over.
    pub minutes: Option<u32>,
    pub note: String,
    pub done: bool,
    /// The countdown is running since then (pressed ▶, or the start time came).
    pub started_at: Option<DateTime<Local>>,
    pub announced_start: bool,
    pub announced_due: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskBook {
    pub tasks: Vec<Task>,
    /// Day the morning agenda was last given.
    pub agenda_date: Option<String>,
    /// Day the evening review was last given.
    pub review_date: Option<String>,
    /// Day the morning greeting (with the fun fact) was last given.
    pub morning_date: Option<String>,
    /// Day the good-night message was last given.
    pub night_date: Option<String>,
}

/// What Hina should say.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TaskEvent {
    /// A task's start time has come.
    Start { title: String, minutes: Option<u32> },
    /// A task's planned time is over.
    Due { title: String },
    /// Morning summary: today's open tasks, and older ones not done yet.
    Agenda { titles: Vec<String>, overdue: usize },
    /// Evening review: today's tasks not done yet, how many were done, older ones still open.
    Review { open: Vec<String>, done: usize, overdue: usize },
    /// Good morning, a word of encouragement and the day's fun fact (worded by the pet window).
    Morning,
    /// Good night: time to rest, look after yourself, you did well today.
    Night,
}

/// The evening review is skipped when Hina wasn't running within this long after its time.
const REVIEW_WINDOW_MIN: i64 = 180;

/// A start time missed by more than this (the app was closed) is not announced any more.
const START_GRACE_MIN: i64 = 30;

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("tasks.json")
}

pub fn load(data_dir: &Path) -> TaskBook {
    std::fs::read_to_string(path(data_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(data_dir: &Path, book: &TaskBook) {
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(path(data_dir), serde_json::to_vec_pretty(book).unwrap_or_default());
}

pub fn parse_date(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| format!("bad date \"{s}\", expected YYYY-MM-DD"))
}

pub fn parse_time(s: &str) -> Result<NaiveTime, String> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").map_err(|_| format!("bad time \"{s}\", expected HH:MM"))
}

/// Check and normalize a task coming from the UI or the AI.
pub fn validate(mut t: Task) -> Result<Task, String> {
    t.title = t.title.trim().to_string();
    if t.title.is_empty() {
        return Err("a task needs a title".into());
    }
    t.date = parse_date(&t.date)?.format("%Y-%m-%d").to_string();
    t.time = match t.time.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(s) => Some(parse_time(s)?.format("%H:%M").to_string()),
    };
    t.minutes = t.minutes.filter(|m| *m > 0).map(|m| m.min(24 * 60));
    Ok(t)
}

impl TaskBook {
    /// Add (empty id) or replace a task. Changing the time or duration re-arms its announcements.
    pub fn upsert(&mut self, t: Task) -> Result<Task, String> {
        let mut t = validate(t)?;
        if t.id.is_empty() {
            t.id = crate::files::new_id("task");
            self.tasks.push(t.clone());
        } else {
            let old = self.tasks.iter_mut().find(|x| x.id == t.id).ok_or("no such task")?;
            if old.date != t.date || old.time != t.time {
                t.announced_start = false;
                t.started_at = None;
            }
            if old.minutes != t.minutes || t.started_at.is_none() {
                t.announced_due = false;
            }
            *old = t.clone();
        }
        // By day; timed tasks in order of their start, then the ones without a time.
        self.tasks.sort_by(|a, b| (&a.date, a.time.is_none(), &a.time).cmp(&(&b.date, b.time.is_none(), &b.time)));
        Ok(t)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let n = self.tasks.len();
        self.tasks.retain(|t| t.id != id);
        self.tasks.len() != n
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut Task, String> {
        self.tasks.iter_mut().find(|t| t.id == id).ok_or_else(|| "no such task".to_string())
    }

    /// Start (or restart) a task's countdown now.
    pub fn start(&mut self, id: &str, now: DateTime<Local>) -> Result<Task, String> {
        let t = self.get_mut(id)?;
        t.started_at = Some(now);
        t.announced_start = true;
        t.announced_due = false;
        Ok(t.clone())
    }

    pub fn stop(&mut self, id: &str) -> Result<Task, String> {
        let t = self.get_mut(id)?;
        t.started_at = None;
        t.announced_due = false;
        Ok(t.clone())
    }

    /// Today's open tasks and how many older ones are not done ("HH:MM title" when timed).
    pub fn agenda(&self, today: NaiveDate) -> TaskEvent {
        let today_s = today.format("%Y-%m-%d").to_string();
        let open = self.tasks.iter().filter(|t| !t.done);
        let titles = open
            .clone()
            .filter(|t| t.date == today_s)
            .map(|t| match &t.time {
                Some(time) => format!("{time} {}", t.title),
                None => t.title.clone(),
            })
            .collect();
        let overdue = open.filter(|t| t.date < today_s).count();
        TaskEvent::Agenda { titles, overdue }
    }

    /// The evening review, once a day at `review_at` (held back while `quiet`). Nothing when the
    /// day had no tasks and nothing older is open.
    pub fn review(&mut self, now: DateTime<Local>, quiet: bool, review_at: Option<NaiveTime>) -> Option<TaskEvent> {
        let at = review_at?;
        let today_s = now.date_naive().format("%Y-%m-%d").to_string();
        if quiet || now.time() < at || self.review_date.as_deref() == Some(&today_s) {
            return None;
        }
        self.review_date = Some(today_s.clone());
        if now.time() - at > Duration::minutes(REVIEW_WINDOW_MIN) {
            return None;
        }
        let todays = self.tasks.iter().filter(|t| t.date == today_s);
        let open: Vec<String> = todays.clone().filter(|t| !t.done).map(|t| t.title.clone()).collect();
        let done = todays.filter(|t| t.done).count();
        let overdue = self.tasks.iter().filter(|t| !t.done && t.date < today_s).count();
        (open.len() + done + overdue > 0).then_some(TaskEvent::Review { open, done, overdue })
    }

    /// The morning greeting, once a day: when Hina was opened today (`opened`) or once
    /// `morning_at` has passed, whichever is first. Held back while `quiet`.
    pub fn morning(&mut self, now: DateTime<Local>, quiet: bool, morning_at: Option<NaiveTime>, opened: bool) -> Option<TaskEvent> {
        let today_s = now.date_naive().format("%Y-%m-%d").to_string();
        let time_reached = morning_at.is_some_and(|t| now.time() >= t);
        if quiet || !(opened || time_reached) || self.morning_date.as_deref() == Some(&today_s) {
            return None;
        }
        self.morning_date = Some(today_s);
        Some(TaskEvent::Morning)
    }

    /// The good-night message, once a day at `night_at` (held back while `quiet`; skipped when
    /// Hina wasn't running within a few hours of it).
    pub fn night(&mut self, now: DateTime<Local>, quiet: bool, night_at: Option<NaiveTime>) -> Option<TaskEvent> {
        let at = night_at?;
        let today_s = now.date_naive().format("%Y-%m-%d").to_string();
        if quiet || now.time() < at || self.night_date.as_deref() == Some(&today_s) {
            return None;
        }
        self.night_date = Some(today_s);
        (now.time() - at <= Duration::minutes(REVIEW_WINDOW_MIN)).then_some(TaskEvent::Night)
    }

    /// Advance the clock: returns what Hina should announce. `quiet` (Do Not Disturb, quiet hours)
    /// holds back the day's plan; start and end announcements were asked for, so they still come.
    /// The day's plan comes once a day: when Hina was opened today (`opened`) or once
    /// `agenda_at` has passed, whichever is first. It is given even when the day is empty.
    pub fn tick(&mut self, now: DateTime<Local>, quiet: bool, agenda_at: Option<NaiveTime>, opened: bool) -> Vec<TaskEvent> {
        let today = now.date_naive();
        let mut out = Vec::new();
        for t in self.tasks.iter_mut().filter(|t| !t.done) {
            // Start time reached: announce it once and start the countdown.
            if !t.announced_start
                && let (Ok(date), Some(Ok(time))) = (parse_date(&t.date), t.time.as_deref().map(parse_time))
                && let Some(start) = date.and_time(time).and_local_timezone(Local).single()
                && now >= start
            {
                t.announced_start = true;
                if now - start <= Duration::minutes(START_GRACE_MIN) {
                    out.push(TaskEvent::Start { title: t.title.clone(), minutes: t.minutes });
                }
                if t.started_at.is_none() {
                    t.started_at = Some(start);
                }
            }
            // Planned time over.
            if !t.announced_due
                && let (Some(started), Some(m)) = (t.started_at, t.minutes)
                && now >= started + Duration::minutes(m as i64)
            {
                t.announced_due = true;
                out.push(TaskEvent::Due { title: t.title.clone() });
            }
        }
        let today_s = today.format("%Y-%m-%d").to_string();
        let time_reached = agenda_at.is_some_and(|t| now.time() >= t);
        if !quiet && (opened || time_reached) && self.agenda_date.as_deref() != Some(&today_s) {
            self.agenda_date = Some(today_s);
            out.push(self.agenda(today));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EIGHT: Option<NaiveTime> = NaiveTime::from_hms_opt(8, 0, 0);
    use chrono::TimeZone;

    #[test]
    fn morning_and_night_once_a_day() {
        let mut b = TaskBook::default();
        let seven = NaiveTime::from_hms_opt(7, 0, 0);
        assert_eq!(b.morning(at(8, 6, 0), false, seven, false), None);
        assert_eq!(b.morning(at(8, 6, 0), true, seven, true), None, "held back in quiet hours");
        assert_eq!(b.morning(at(8, 6, 30), false, seven, true), Some(TaskEvent::Morning), "first open");
        assert_eq!(b.morning(at(8, 7, 0), false, seven, false), None, "once a day");
        assert_eq!(b.morning(at(9, 7, 0), false, seven, false), Some(TaskEvent::Morning), "at the time");
        let ten = NaiveTime::from_hms_opt(22, 0, 0);
        assert_eq!(b.night(at(8, 21, 59), false, ten), None);
        assert_eq!(b.night(at(8, 22, 0), false, ten), Some(TaskEvent::Night));
        assert_eq!(b.night(at(8, 22, 30), false, ten), None);
        assert_eq!(b.night(at(9, 23, 59), false, ten), Some(TaskEvent::Night));
        assert_eq!(b.night(at(10, 23, 59), false, None), None, "off");
    }

    fn at(d: u32, h: u32, m: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap()
    }

    fn task(title: &str, date: &str, time: Option<&str>, minutes: Option<u32>) -> Task {
        Task { title: title.into(), date: date.into(), time: time.map(String::from), minutes, ..Default::default() }
    }

    #[test]
    fn validates_input() {
        assert!(validate(task("  ", "2026-12-06", None, None)).is_err());
        assert!(validate(task("a", "06/12/2026", None, None)).is_err());
        assert!(validate(task("a", "2026-12-06", Some("25:00"), None)).is_err());
        let t = validate(task(" Write report ", "2026-12-06", Some("9:05"), Some(0))).unwrap();
        assert_eq!((t.title.as_str(), t.time.as_deref(), t.minutes), ("Write report", Some("09:05"), None));
    }

    #[test]
    fn start_time_then_time_is_up() {
        let mut b = TaskBook { agenda_date: Some("2026-12-06".into()), ..Default::default() };
        b.upsert(task("Report", "2026-12-06", Some("09:00"), Some(30))).unwrap();
        assert!(b.tick(at(6, 8, 59), false, EIGHT, false).is_empty());
        assert_eq!(b.tick(at(6, 9, 0), false, EIGHT, false), vec![TaskEvent::Start { title: "Report".into(), minutes: Some(30) }]);
        assert!(b.tick(at(6, 9, 10), false, EIGHT, false).is_empty());
        assert_eq!(b.tick(at(6, 9, 30), false, EIGHT, false), vec![TaskEvent::Due { title: "Report".into() }]);
        assert!(b.tick(at(6, 9, 45), false, EIGHT, false).is_empty());
    }

    #[test]
    fn countdown_started_by_hand() {
        let mut b = TaskBook { agenda_date: Some("2026-12-06".into()), ..Default::default() };
        let id = b.upsert(task("Read", "2026-12-06", None, Some(25))).unwrap().id;
        assert!(b.tick(at(6, 10, 0), false, EIGHT, false).is_empty());
        b.start(&id, at(6, 10, 0)).unwrap();
        assert!(b.tick(at(6, 10, 24), false, EIGHT, false).is_empty());
        assert_eq!(b.tick(at(6, 10, 25), false, EIGHT, false), vec![TaskEvent::Due { title: "Read".into() }]);
        // Restarting arms it again; stopping cancels it.
        b.start(&id, at(6, 11, 0)).unwrap();
        b.stop(&id).unwrap();
        assert!(b.tick(at(6, 12, 0), false, EIGHT, false).is_empty());
    }

    #[test]
    fn missed_start_is_not_announced_late() {
        let mut b = TaskBook { agenda_date: Some("2026-12-06".into()), ..Default::default() };
        b.upsert(task("Call", "2026-12-06", Some("09:00"), None)).unwrap();
        assert!(b.tick(at(6, 11, 0), false, EIGHT, false).is_empty());
        assert!(b.tasks[0].announced_start);
    }

    #[test]
    fn done_tasks_stay_quiet() {
        let mut b = TaskBook { agenda_date: Some("2026-12-06".into()), ..Default::default() };
        let mut t = b.upsert(task("Gym", "2026-12-06", Some("09:00"), Some(10))).unwrap();
        t.done = true;
        b.upsert(t).unwrap();
        assert!(b.tick(at(6, 9, 30), false, EIGHT, false).is_empty());
    }

    #[test]
    fn morning_agenda_once_a_day() {
        let mut b = TaskBook::default();
        b.upsert(task("Old", "2026-12-05", None, None)).unwrap();
        b.upsert(task("Meeting", "2026-12-06", Some("14:00"), None)).unwrap();
        b.upsert(task("Later", "2026-12-07", None, None)).unwrap();
        assert!(b.tick(at(6, 7, 59), false, EIGHT, false).is_empty());
        // Held back while quiet.
        assert!(b.tick(at(6, 8, 0), true, EIGHT, false).is_empty());
        assert_eq!(
            b.tick(at(6, 8, 1), false, EIGHT, false),
            vec![TaskEvent::Agenda { titles: vec!["14:00 Meeting".into()], overdue: 1 }]
        );
        assert!(b.tick(at(6, 8, 2), false, EIGHT, false).is_empty());
    }

    #[test]
    fn day_plan_on_opening_even_when_empty() {
        let mut b = TaskBook::default();
        // Opened at 7:10, before the plan time: the plan comes now, once.
        assert_eq!(b.tick(at(6, 7, 10), false, EIGHT, true), vec![TaskEvent::Agenda { titles: vec![], overdue: 0 }]);
        assert!(b.tick(at(6, 8, 0), false, EIGHT, true).is_empty());
        // Next day, still running: at the plan time. No time set and not opened: never.
        assert!(b.tick(at(7, 7, 59), false, EIGHT, false).is_empty());
        assert_eq!(b.tick(at(7, 8, 0), false, EIGHT, false).len(), 1);
        assert!(b.tick(at(8, 23, 0), false, None, false).is_empty());
    }

    #[test]
    fn moving_a_task_re_arms_it() {
        let mut b = TaskBook { agenda_date: Some("2026-12-06".into()), ..Default::default() };
        let mut t = b.upsert(task("Call", "2026-12-06", Some("09:00"), None)).unwrap();
        b.tick(at(6, 9, 0), false, EIGHT, false);
        t.time = Some("10:00".into());
        let t = b.upsert(t).unwrap();
        assert!(!t.announced_start);
        assert_eq!(b.tick(at(6, 10, 0), false, EIGHT, false).len(), 1);
    }

    #[test]
    fn evening_review_once_and_only_with_something_to_say() {
        let six = NaiveTime::from_hms_opt(18, 0, 0);
        let mut b = TaskBook::default();
        assert_eq!(b.review(at(6, 18, 5), false, six), None, "an empty day stays quiet");
        let mut b = TaskBook::default();
        b.upsert(task("Report", "2026-12-06", None, None)).unwrap();
        let mut done = task("Mail", "2026-12-06", None, None);
        done.done = true;
        b.upsert(done).unwrap();
        b.upsert(task("Old", "2026-12-04", None, None)).unwrap();
        assert_eq!(b.review(at(6, 17, 59), false, six), None);
        assert_eq!(b.review(at(6, 18, 0), true, six), None, "held back in quiet hours");
        assert_eq!(b.review(at(6, 18, 1), false, six), Some(TaskEvent::Review { open: vec!["Report".into()], done: 1, overdue: 1 }));
        assert_eq!(b.review(at(6, 18, 30), false, six), None, "once a day");
        assert_eq!(b.review(at(7, 23, 0), false, six), None, "too late after the time");
        assert_eq!(b.review(at(8, 18, 0), false, None), None, "turned off");
    }
}
