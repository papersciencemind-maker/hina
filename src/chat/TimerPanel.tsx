import { useEffect, useState } from "react";
import { api, errorText, useEvent, type Timer } from "../api";
import { localeOf, t } from "../i18n";

/** Quick-start lengths in minutes. */
export const PRESETS = [5, 10, 15, 25, 30, 45, 60];

/** "1:05:09", "25:00", "0:42". */
export function hms(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

/** A countdown's planned length, e.g. "30 min" or "1:30". */
export function countdownLength(timer: Timer): string {
  if (!timer.started) return "";
  const secs = Math.max(0, Math.round((new Date(timer.at).getTime() - new Date(timer.started).getTime()) / 1000));
  return secs % 60 === 0 ? `${secs / 60} min` : hms(secs * 1000);
}

/** What Hina calls a countdown: its label, or its length. */
export function countdownName(timer: Timer): string {
  return timer.label.trim() || countdownLength(timer);
}

/** Parse "25", "25:30" or "1:05:00" into seconds. */
export function parseLength(text: string): number | null {
  const parts = text.trim().split(":");
  if (!parts.length || parts.length > 3 || parts.some((p) => !/^\d+$/.test(p))) return null;
  const n = parts.map(Number);
  const secs = n.length === 1 ? n[0] * 60 : n.length === 2 ? n[0] * 60 + n[1] : n[0] * 3600 + n[1] * 60 + n[2];
  return secs > 0 && secs <= 24 * 3600 ? secs : null;
}

/** Countdowns that run side by side; Hina and a system notification say when each ends. */
export function TimerPanel({ lang }: { lang: string }) {
  const [timers, setTimers] = useState<Timer[]>([]);
  const [label, setLabel] = useState("");
  const [length, setLength] = useState("10:00");
  const [now, setNow] = useState(Date.now());
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api.listTimers().then(setTimers);
    const id = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(id);
  }, []);
  useEvent<Timer[]>("timers://changed", setTimers);

  const countdowns = timers.filter((x) => x.started).sort((a, b) => a.at.localeCompare(b.at));
  const run = (p: Promise<unknown>) => {
    setError(null);
    return p.then(() => api.listTimers().then(setTimers)).catch((e) => setError(t(lang, "common.error", { msg: errorText(e) })));
  };
  // Picking a length only sets it up; nothing runs until Start.
  const typed = parseLength(length);
  const start = () => {
    if (typed) void run(api.startCountdown(typed, label.trim()).then(() => setLabel("")));
  };
  const step = (dir: 1 | -1) => {
    const mins = Math.floor((typed ?? 0) / 60);
    setLength(hms(Math.min(24 * 60, Math.max(1, mins + dir)) * 60_000));
  };

  return (
    <div className="timer-panel">
      <form
        className="timer-setup"
        onSubmit={(e) => {
          e.preventDefault();
          start();
        }}
      >
        <div className="timer-dial">
          <button type="button" className="timer-step" title={t(lang, "timers.minus")} onClick={() => step(-1)}>
            −
          </button>
          <input
            className="timer-big"
            value={length}
            onChange={(e) => setLength(e.target.value.replace(/[^\d:]/g, ""))}
            onFocus={(e) => e.target.select()}
            onBlur={() => typed && setLength(hms(typed * 1000))}
            aria-label={t(lang, "timers.lengthHint")}
            title={t(lang, "timers.lengthHint")}
            inputMode="numeric"
          />
          <button type="button" className="timer-step" title={t(lang, "timers.plus")} onClick={() => step(1)}>
            ＋
          </button>
        </div>
        <div className="timer-presets">
          {PRESETS.map((m) => (
            <button
              type="button"
              key={m}
              className={typed === m * 60 ? "on" : ""}
              aria-pressed={typed === m * 60}
              onClick={() => setLength(hms(m * 60_000))}
              title={t(lang, "timers.startPreset", { m })}
            >
              {m}′
            </button>
          ))}
        </div>
        <input className="timer-label" value={label} onChange={(e) => setLabel(e.target.value)} placeholder={t(lang, "timers.label")} />
        <button type="submit" className="timer-start" disabled={!typed}>
          ▶ {t(lang, "timers.add")}
        </button>
      </form>
      {error && <div className="task-error">{error}</div>}

      <div className="timer-list">
        {countdowns.length === 0 && <div className="task-empty">{t(lang, "timers.empty")}</div>}
        {countdowns.map((x) => {
          const end = new Date(x.at).getTime();
          const total = end - new Date(x.started!).getTime();
          const left = end - now;
          const done = total > 0 ? Math.min(1, Math.max(0, 1 - left / total)) : 1;
          return (
            <div key={x.id} className="timer">
              <div className="timer-top">
                <span className="timer-name" title={x.label}>
                  {x.label.trim() || `⏱️ ${countdownLength(x)}`}
                </span>
                <span className="timer-left">{hms(left)}</span>
                <button title={t(lang, "timers.cancel")} onClick={() => void run(api.cancelTimer(x.id))}>
                  ✕
                </button>
              </div>
              <div className="timer-bar">
                <i style={{ width: `${done * 100}%` }} />
              </div>
              <small className="timer-end">
                {t(lang, "timers.endsAt", { time: new Date(x.at).toLocaleTimeString(localeOf(lang), { hour: "2-digit", minute: "2-digit" }) })}
                {x.label.trim() ? ` · ${countdownLength(x)}` : ""}
              </small>
            </div>
          );
        })}
      </div>
      <div className="task-hint">{t(lang, "timers.hint")}</div>
    </div>
  );
}
