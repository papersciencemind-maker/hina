import { useEffect, useMemo, useState } from "react";
import { api, errorText, useEvent, type Task } from "../api";
import { localeOf, t } from "../i18n";

/** Local date as YYYY-MM-DD. */
export function ymd(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** The 6×7 grid of days shown for a month, starting on Monday. */
export function monthGrid(year: number, month: number): Date[] {
  const first = new Date(year, month, 1);
  const offset = (first.getDay() + 6) % 7; // Monday = 0
  return Array.from({ length: 42 }, (_, i) => new Date(year, month, 1 - offset + i));
}

/** Milliseconds left on a running countdown, or null. */
export function msLeft(task: Task, now: number): number | null {
  if (!task.startedAt || !task.minutes || task.done) return null;
  return new Date(task.startedAt).getTime() + task.minutes * 60_000 - now;
}

function clock(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  const m = Math.floor(s / 60);
  return `${m}:${String(s % 60).padStart(2, "0")}`;
}

/** Calendar and to-do list. Works on the computer's clock alone: no AI needed. */
export function TaskPanel({ lang }: { lang: string }) {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [day, setDay] = useState(() => ymd(new Date()));
  const [month, setMonth] = useState(() => {
    const d = new Date();
    return { y: d.getFullYear(), m: d.getMonth() };
  });
  const [title, setTitle] = useState("");
  const [time, setTime] = useState("");
  const [minutes, setMinutes] = useState("");
  const [now, setNow] = useState(Date.now());
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api.tasksList().then(setTasks);
  }, []);
  useEvent<Task[]>("tasks://changed", setTasks);
  // Tick the countdowns while one is running.
  const running = tasks.some((x) => msLeft(x, now) !== null);
  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [running]);

  const today = ymd(new Date());
  const byDay = useMemo(() => {
    const m = new Map<string, Task[]>();
    for (const x of tasks) m.set(x.date, [...(m.get(x.date) ?? []), x]);
    return m;
  }, [tasks]);
  // Timed tasks in order of their start, then the ones without a time.
  const list = [...(byDay.get(day) ?? [])].sort((a, b) => (a.time ?? "99").localeCompare(b.time ?? "99"));
  const locale = localeOf(lang);
  const monthName = new Date(month.y, month.m, 1).toLocaleDateString(locale, { month: "long", year: "numeric" });
  const weekdays = monthGrid(2024, 0)
    .slice(0, 7)
    .map((d) => d.toLocaleDateString(locale, { weekday: "narrow" }));
  const dayName = new Date(`${day}T00:00`).toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long" });

  const run = (p: Promise<unknown>) => {
    setError(null);
    return p
      .then(() => api.tasksList().then(setTasks))
      .catch((e) => setError(t(lang, "common.error", { msg: errorText(e) })));
  };
  const shiftMonth = (n: number) => setMonth(({ y, m }) => ({ y: m + n < 0 ? y - 1 : m + n > 11 ? y + 1 : y, m: (m + n + 12) % 12 }));
  const goToday = () => {
    const d = new Date();
    setDay(ymd(d));
    setMonth({ y: d.getFullYear(), m: d.getMonth() });
  };
  const add = () => {
    if (!title.trim()) return;
    const m = parseInt(minutes, 10);
    const task: Task = {
      id: "",
      title: title.trim(),
      date: day,
      time: time || null,
      minutes: Number.isFinite(m) && m > 0 ? m : null,
      note: "",
      done: false,
      startedAt: null,
      announcedStart: false,
      announcedDue: false,
    };
    void run(api.taskSave(task).then(() => {
      setTitle("");
      setTime("");
      setMinutes("");
    }));
  };

  return (
    <div className="task-panel">
      <div className="cal-head">
        <button onClick={() => shiftMonth(-1)} title={t(lang, "tasks.prevMonth")}>
          ‹
        </button>
        <strong>{monthName}</strong>
        <button onClick={() => shiftMonth(1)} title={t(lang, "tasks.nextMonth")}>
          ›
        </button>
        <span className="spacer" />
        <button className="text" onClick={goToday}>
          {t(lang, "tasks.today")}
        </button>
      </div>
      <div className="cal-grid">
        {weekdays.map((w, i) => (
          <span key={`w${i}`} className="wd">
            {w}
          </span>
        ))}
        {monthGrid(month.y, month.m).map((d) => {
          const key = ymd(d);
          const items = byDay.get(key) ?? [];
          const open = items.filter((x) => !x.done).length;
          const cls = [
            "day",
            d.getMonth() !== month.m ? "other" : "",
            key === today ? "today" : "",
            key === day ? "sel" : "",
          ].join(" ");
          return (
            <button key={key} className={cls} onClick={() => setDay(key)}>
              {d.getDate()}
              {items.length > 0 && <i className={open ? "dot" : "dot done"} />}
            </button>
          );
        })}
      </div>

      <div className="day-head">
        {dayName}
        {list.length > 0 && <small> · {t(lang, "tasks.count", { done: list.filter((x) => x.done).length, all: list.length })}</small>}
      </div>
      <div className="task-list">
        {list.length === 0 && <div className="task-empty">{t(lang, "tasks.empty")}</div>}
        {list.map((x) => {
          const left = msLeft(x, now);
          return (
            <div key={x.id} className={`task${x.done ? " done" : ""}`}>
              <input
                type="checkbox"
                checked={x.done}
                title={t(lang, "tasks.done")}
                onChange={(e) => void run(api.taskSave({ ...x, done: e.target.checked }))}
              />
              {x.time && <span className="when">{x.time}</span>}
              <span className="title" title={x.note || x.title}>
                {x.title}
              </span>
              {left !== null ? (
                <>
                  <span className={`left${left <= 0 ? " over" : ""}`}>{left > 0 ? clock(left) : t(lang, "tasks.over")}</span>
                  <button title={t(lang, "tasks.stop")} onClick={() => void run(api.taskStop(x.id))}>
                    ⏹
                  </button>
                </>
              ) : (
                x.minutes &&
                !x.done && (
                  <>
                    <span className="mins">{x.minutes}′</span>
                    <button title={t(lang, "tasks.start")} onClick={() => void run(api.taskStart(x.id))}>
                      ▶
                    </button>
                  </>
                )
              )}
              <button title={t(lang, "tasks.delete")} onClick={() => void run(api.taskDelete(x.id))}>
                ✕
              </button>
            </div>
          );
        })}
      </div>

      <form
        className="task-add"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input className="t-title" value={title} onChange={(e) => setTitle(e.target.value)} placeholder={t(lang, "tasks.placeholder")} />
        <input className="t-time" value={time} onChange={(e) => setTime(e.target.value)} placeholder="HH:MM" title={t(lang, "tasks.time")} pattern="([01]?\d|2[0-3]):[0-5]\d" />
        <input
          className="t-min"
          value={minutes}
          onChange={(e) => setMinutes(e.target.value.replace(/\D/g, ""))}
          placeholder={t(lang, "tasks.minutesShort")}
          title={t(lang, "tasks.minutes")}
          inputMode="numeric"
        />
        <button type="submit" disabled={!title.trim()} title={t(lang, "tasks.add")}>
          ＋
        </button>
      </form>
      {error && <div className="task-error">{error}</div>}
      <div className="task-hint">{t(lang, "tasks.hint")}</div>
    </div>
  );
}
