import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import {
  api,
  errorText,
  useEvent,
  useSettings,
  type PluginInfo,
  type Profile,
  type ProviderConfig,
  type Settings,
  type StorageInfo,
  type Timer,
  type UpdateInfo,
  type UpdateProgress,
} from "../api";
import { LANGS, t } from "../i18n";
import { Calibrator } from "./Calibrator";
import { PluginFinder } from "./PluginFinder";
import { hotkeyOf } from "./hotkey";
import { ZOOM_MAX, ZOOM_MIN, stepZoom, useZoomKeys } from "../zoom";
import "./settings.css";

type ResizeDir = "North" | "South" | "East" | "West" | "NorthEast" | "NorthWest" | "SouthEast" | "SouthWest";
const EDGES: ResizeDir[] = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"];

/** The window's own frame: resize edges and a blue title bar (it has no system frame). */
function Frame({ lang, children }: { lang: string; children?: ReactNode }) {
  const win = getCurrentWindow();
  const L = (k: string) => t(lang, k);
  return (
    <div className="settings-win">
      {EDGES.map((dir) => (
        <div
          key={dir}
          className={`resize resize-${dir}`}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            void win.startResizeDragging(dir);
          }}
        />
      ))}
      <header className="titlebar" data-tauri-drag-region>
        <span className="titlebar-title" data-tauri-drag-region>
          {L("settings.title")}
        </span>
        <button type="button" aria-label={L("settings.minimize")} title={L("settings.minimize")} onClick={() => void win.minimize()}>
          –
        </button>
        <button type="button" aria-label={L("settings.maximize")} title={L("settings.maximize")} onClick={() => void win.toggleMaximize()}>
          ▢
        </button>
        <button type="button" className="close" aria-label={L("settings.close")} title={L("settings.close")} onClick={() => void win.close()}>
          ✕
        </button>
      </header>
      {children}
    </div>
  );
}

const TABS = ["general", "routine", "ai", "plugins", "permissions", "profile", "skins", ...(import.meta.env.DEV ? ["calibrate"] : [])];

export default function SettingsApp() {
  const settings = useSettings();
  const [tab, setTab] = useState(() => {
    const h = window.location.hash.replace("#", "");
    return TABS.includes(h) ? h : "general";
  });
  useEvent<string>("settings://tab", (t) => TABS.includes(t) && setTab(t));
  const [flash, setFlash] = useState<string | null>(null);
  useZoomKeys(settings?.uiZoom);

  const flashTimer = useRef<number | undefined>(undefined);

  // The frame (title bar, close button) shows while the settings load: the window has no
  // system frame of its own.
  if (!settings) return <Frame lang="en" />;
  const lang = settings.language;
  const L = (k: string, v?: Record<string, string | number>) => t(lang, k, v);
  const update = async (patch: Partial<Settings>) => {
    try {
      await api.updateSettings(patch);
    } catch (e) {
      setFlash(L("common.error", { msg: errorText(e) }));
    }
  };
  const report = (msg: string) => {
    setFlash(msg);
    // Errors stay longer and go to the app log too.
    const isError = msg.startsWith(L("common.error", { msg: "" }).trim());
    if (isError) void api.frontendLog("settings", msg);
    window.clearTimeout(flashTimer.current);
    flashTimer.current = window.setTimeout(() => setFlash(null), isError ? 12000 : 4000);
  };

  return (
    <Frame lang={lang}>
      <div className="settings" style={{ "--ui-zoom": settings.uiZoom } as CSSProperties}>
        <nav>
          <h1>💙 Hina</h1>
          {TABS.map((id) => (
            <button key={id} className={tab === id ? "active" : ""} onClick={() => setTab(id)}>
              {L(`tab.${id}`)}
            </button>
          ))}
        </nav>
        <main>
          {flash && <div className="flash">{flash}</div>}
          {tab === "general" && <General s={settings} L={L} update={update} />}
          {tab === "routine" && <RoutineTab s={settings} L={L} update={update} />}
          {tab === "ai" && <AiTab s={settings} L={L} update={update} report={report} />}
          {tab === "plugins" && <PluginsTab L={L} report={report} />}
          {tab === "permissions" && <Permissions s={settings} L={L} report={report} />}
          {tab === "profile" && <ProfileTab s={settings} L={L} report={report} update={update} />}
          {tab === "skins" && <Skins s={settings} L={L} update={update} />}
          {tab === "calibrate" && <Calibrator skinId={settings.skin} L={L} report={report} />}
        </main>
      </div>
    </Frame>
  );
}

type L = (k: string, v?: Record<string, string | number>) => string;

function General({ s, L, update }: { s: Settings; L: L; update: (p: Partial<Settings>) => void }) {
  return (
    <section>
      <label>
        {L("general.language")}
        <select value={s.language} onChange={(e) => update({ language: e.target.value })}>
          {LANGS.map((l) => (
            <option key={l.id} value={l.id}>
              {l.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {L("general.persona")}
        <select value={s.persona} onChange={(e) => update({ persona: e.target.value })}>
          {["friendly", "tsundere", "sloth"].map((p) => (
            <option key={p} value={p}>
              {L(`persona.${p}`)}
            </option>
          ))}
        </select>
      </label>
      <label>
        {L("general.size")}: {s.size}px
        <input
          type="range"
          min={100}
          max={1000}
          step={10}
          value={s.size}
          onChange={(e) => void api.setPetSize(Number(e.target.value))}
        />
        <small>{L("general.sizeHint")}</small>
      </label>
      <label>
        {L("general.zoom")}: {Math.round(s.uiZoom * 100)}%
        <div className="zoom-row">
          <button type="button" className="btn" onClick={() => update({ uiZoom: stepZoom(s.uiZoom, -1) })}>
            A−
          </button>
          <input
            type="range"
            min={ZOOM_MIN}
            max={ZOOM_MAX}
            step={0.1}
            value={s.uiZoom}
            onChange={(e) => update({ uiZoom: Number(e.target.value) })}
          />
          <button type="button" className="btn" onClick={() => update({ uiZoom: stepZoom(s.uiZoom, 1) })}>
            A+
          </button>
          <button type="button" className="btn" disabled={s.uiZoom === 1} onClick={() => update({ uiZoom: 1 })}>
            {L("general.zoomReset")}
          </button>
        </div>
        <small>{L("general.zoomHint")}</small>
      </label>
      <h2>{L("general.hideMode")}</h2>
      <small>{L("general.hideHint")}</small>
      <label>
        {L("general.hideSize")}: {s.hideIconSize}px
        <input
          type="range"
          min={32}
          max={160}
          step={4}
          value={s.hideIconSize}
          onChange={(e) => update({ hideIconSize: Number(e.target.value) })}
        />
      </label>
      <label>
        {L("general.hideCorner")}
        <select value={s.hideCorner} onChange={(e) => update({ hideCorner: e.target.value as Settings["hideCorner"] })}>
          {(["top-left", "top-right", "bottom-left", "bottom-right"] as const).map((c) => (
            <option key={c} value={c}>
              {L(`general.corner.${c}`)}
            </option>
          ))}
        </select>
      </label>
      <label>
        {L("general.hiddenAlerts")}
        <select value={s.hiddenAlerts} onChange={(e) => update({ hiddenAlerts: e.target.value as Settings["hiddenAlerts"] })}>
          <option value="popup">{L("general.hiddenPopup")}</option>
          <option value="notify">{L("general.hiddenNotify")}</option>
        </select>
      </label>
      <small>{L("general.hiddenAlertsHint")}</small>
      <label>
        {L("general.hideOpacity")}: {Math.round(s.hideOpacity * 100)}%
        <input
          type="range"
          min={0.2}
          max={1}
          step={0.05}
          value={s.hideOpacity}
          onChange={(e) => update({ hideOpacity: Number(e.target.value) })}
        />
      </label>
      <label className="check">
        <input type="checkbox" checked={s.startAtLogin} onChange={(e) => update({ startAtLogin: e.target.checked })} />
        {L("general.startAtLogin")}
      </label>
      <h2>{L("general.hotkeys")}</h2>
      {HOTKEYS.map(([key, label, fallback]) => (
        <HotkeyInput key={key} label={L(label)} value={s[key]} fallback={fallback} L={L} onChange={(keys) => void update({ [key]: keys })} />
      ))}
      <small>{L("general.hotkeyHint")}</small>
      <label className="check">
        <input type="checkbox" checked={s.chatPinned} onChange={(e) => update({ chatPinned: e.target.checked })} />
        {L("general.chatPinned")}
      </label>
      <label className="check">
        <input type="checkbox" checked={s.dnd} onChange={(e) => update({ dnd: e.target.checked })} />
        {L("general.dnd")}
      </label>
      <div className="check">
        <label className="check">
          <input
            type="checkbox"
            checked={s.quietHoursEnabled}
            onChange={(e) => update({ quietHoursEnabled: e.target.checked })}
          />
          {L("general.quiet")}
        </label>
        {L("general.from")}
        <HourInput value={s.quietStart} onChange={(v) => update({ quietStart: v })} />
        {L("general.to")}
        <HourInput value={s.quietEnd} onChange={(v) => update({ quietEnd: v })} />
      </div>
      <UpdateSection s={s} L={L} update={update} />
    </section>
  );
}

type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "latest" }
  | { kind: "available"; info: UpdateInfo }
  | { kind: "installing"; info: UpdateInfo; percent: number | null }
  | { kind: "error"; msg: string; info?: UpdateInfo };

/** Settings → General → Updates: current version, check now, install + restart. */
function UpdateSection({ s, L, update }: { s: Settings; L: L; update: (p: Partial<Settings>) => void }) {
  const [version, setVersion] = useState("");
  const [st, setSt] = useState<UpdateState>({ kind: "idle" });
  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);
  useEvent<UpdateProgress>("update://progress", (p) =>
    setSt((cur) =>
      cur.kind === "installing" ? { ...cur, percent: p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null } : cur,
    ),
  );
  const check = async () => {
    setSt({ kind: "checking" });
    try {
      const info = await api.updateCheck();
      setSt(info ? { kind: "available", info } : { kind: "latest" });
    } catch (e) {
      setSt({ kind: "error", msg: errorText(e) });
    }
  };
  // Opened from Hina's "new version" bubble: show it right away.
  useEffect(() => {
    if (s.updateNotified && s.updateNotified !== version && version) void check();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [version]);
  const install = async (info: UpdateInfo) => {
    setSt({ kind: "installing", info, percent: 0 });
    try {
      await api.updateInstall(); // restarts Hina when it works
    } catch (e) {
      setSt({ kind: "error", msg: errorText(e), info });
    }
  };
  const info = st.kind === "available" || st.kind === "installing" || st.kind === "error" ? st.info : undefined;
  return (
    <>
      <h2>{L("update.title")}</h2>
      <small>{L("update.current", { version })}</small>
      <label className="check">
        <input type="checkbox" checked={s.autoUpdate} onChange={(e) => update({ autoUpdate: e.target.checked })} />
        {L("update.auto")}
      </label>
      <div className="row">
        <button className="btn" disabled={st.kind === "checking" || st.kind === "installing"} onClick={() => void check()}>
          {st.kind === "checking" ? L("update.checking") : L("update.check")}
        </button>
        {st.kind === "latest" && <span>{L("update.latest")}</span>}
      </div>
      {info && (
        <div className="update-box">
          <strong>{L("update.available", { version: info.version })}</strong>
          {info.notes && <pre className="update-notes">{info.notes}</pre>}
          <div className="row">
            <button className="btn primary" disabled={st.kind === "installing"} onClick={() => void install(info)}>
              {st.kind === "installing"
                ? st.percent === null
                  ? L("update.downloading")
                  : L("update.progress", { percent: st.percent })
                : L("update.install")}
            </button>
          </div>
          <small>{L("update.installHint")}</small>
        </div>
      )}
      {st.kind === "error" && <small className="error">{L("update.error", { msg: st.msg })}</small>}
    </>
  );
}

/** Global shortcuts: settings field, label, default. */
const HOTKEYS = [
  ["chatHotkey", "general.chatHotkey", "Ctrl+Alt+H"],
  ["hideHotkey", "general.hideHotkey", "Ctrl+Alt+J"],
  ["noteHotkey", "general.noteHotkey", "Ctrl+Alt+N"],
  ["timerHotkey", "general.timerHotkey", "Ctrl+Alt+G"],
  ["taskHotkey", "general.taskHotkey", "Ctrl+Alt+K"],
] as const;

/** Click the box and press new keys; Backspace turns the shortcut off. */
function HotkeyInput({ label, value, fallback, L, onChange }: { label: string; value: string; fallback: string; L: L; onChange: (keys: string) => void }) {
  const [recording, setRecording] = useState(false);
  return (
    <label>
      {label}
      <div className="zoom-row">
        <input
          className="hotkey-input"
          readOnly
          value={recording ? "" : value || L("general.hotkeyNone")}
          placeholder={L("general.hotkeyPress")}
          onFocus={() => setRecording(true)}
          onBlur={() => setRecording(false)}
          onKeyDown={(e) => {
            e.preventDefault();
            if (e.key === "Escape") return void e.currentTarget.blur();
            if (e.key === "Backspace" || e.key === "Delete") {
              onChange("");
              return void e.currentTarget.blur();
            }
            const keys = hotkeyOf(e);
            if (keys) {
              onChange(keys);
              e.currentTarget.blur();
            }
          }}
        />
        <button type="button" className="btn" disabled={value === fallback} onClick={() => onChange(fallback)}>
          {L("general.zoomReset")}
        </button>
      </div>
    </label>
  );
}

const REMINDER_MIN = 5;
const REMINDER_MAX = 240;

function RoutineTab({ s, L, update }: { s: Settings; L: L; update: (p: Partial<Settings>) => void }) {
  return (
    <section>
      <h2>{L("routine.health")}</h2>
      <label className="check">
        <input type="checkbox" checked={s.reminders} onChange={(e) => update({ reminders: e.target.checked })} />
        {L("general.reminders")}
      </label>
      <table className={`timing reminder-rows${s.reminders ? "" : " off"}`}>
        <tbody>
        <ReminderRow
          label={L("routine.water")}
          on={s.waterReminder}
          minutes={s.waterMinutes}
          L={L}
          onToggle={(v) => update({ waterReminder: v })}
          onMinutes={(v) => update({ waterMinutes: v })}
        />
        <ReminderRow
          label={L("routine.stretch")}
          on={s.stretchReminder}
          minutes={s.stretchMinutes}
          L={L}
          onToggle={(v) => update({ stretchReminder: v })}
          onMinutes={(v) => update({ stretchMinutes: v })}
        />
        </tbody>
      </table>
      <small>{L("routine.healthHint")}</small>

      <h2>{L("routine.daily")}</h2>
      <label className="check">
        <input type="checkbox" checked={s.morningAtStart} onChange={(e) => update({ morningAtStart: e.target.checked })} />
        {L("routine.morningAtStart")}
      </label>
      <div className="check">
        <input
          type="checkbox"
          checked={s.morningTime !== null}
          onChange={(e) => update({ morningTime: e.target.checked ? "07:00" : null })}
          aria-label={L("routine.morningAt")}
        />
        {L("routine.morningAt")}
        <input
          type="time"
          value={s.morningTime ?? "07:00"}
          disabled={s.morningTime === null}
          onChange={(e) => e.target.value && update({ morningTime: e.target.value })}
        />
      </div>
      <small>{L("routine.morningHint")}</small>
      <div className="check">
        <input
          type="checkbox"
          checked={s.nightTime !== null}
          onChange={(e) => update({ nightTime: e.target.checked ? "22:00" : null })}
          aria-label={L("routine.nightAt")}
        />
        {L("routine.nightAt")}
        <input
          type="time"
          value={s.nightTime ?? "22:00"}
          disabled={s.nightTime === null}
          onChange={(e) => e.target.value && update({ nightTime: e.target.value })}
        />
      </div>
      <small>{L("routine.nightHint")}</small>
      <div className="check">
        {L("routine.sleep")}
        <input type="time" value={s.sleepStart} onChange={(e) => e.target.value && update({ sleepStart: e.target.value })} aria-label={L("routine.sleepFrom")} />
        {L("general.to")}
        <input type="time" value={s.sleepEnd} onChange={(e) => e.target.value && update({ sleepEnd: e.target.value })} aria-label={L("routine.sleepTo")} />
      </div>
      <small>{L("routine.sleepHint")}</small>

      <h2>{L("routine.dayPlan")}</h2>
      <label className="check">
        <input type="checkbox" checked={s.agendaAtStart} onChange={(e) => update({ agendaAtStart: e.target.checked })} />
        {L("routine.planAtStart")}
      </label>
      <div className="check">
        <input
          type="checkbox"
          checked={s.agendaTime !== null}
          onChange={(e) => update({ agendaTime: e.target.checked ? "08:00" : null })}
          aria-label={L("routine.planAt")}
        />
        {L("routine.planAt")}
        <input
          type="time"
          value={s.agendaTime ?? "08:00"}
          disabled={s.agendaTime === null}
          onChange={(e) => e.target.value && update({ agendaTime: e.target.value })}
        />
      </div>
      <small>{L("routine.planHint")}</small>
      <div className="check">
        <input
          type="checkbox"
          checked={s.reviewTime !== null}
          onChange={(e) => update({ reviewTime: e.target.checked ? "17:30" : null })}
          aria-label={L("routine.reviewAt")}
        />
        {L("routine.reviewAt")}
        <input
          type="time"
          value={s.reviewTime ?? "17:30"}
          disabled={s.reviewTime === null}
          onChange={(e) => e.target.value && update({ reviewTime: e.target.value })}
        />
      </div>
      <small>{L("routine.reviewHint")}</small>
      <label>
        {L("routine.taskDetect")}
        <select value={s.taskDetect} onChange={(e) => update({ taskDetect: e.target.value as Settings["taskDetect"] })}>
          <option value="auto">{L("routine.taskDetectAuto")}</option>
          <option value="always">{L("routine.taskDetectAlways")}</option>
          <option value="off">{L("routine.taskDetectOff")}</option>
        </select>
      </label>
      <small>{L("routine.taskDetectHint")}</small>

    </section>
  );
}

function ReminderRow(props: {
  label: string;
  on: boolean;
  minutes: number;
  L: L;
  onToggle: (v: boolean) => void;
  onMinutes: (v: number) => void;
}) {
  const { label, on, minutes, L } = props;
  return (
    <tr>
      <td>
        <label className="check">
          <input type="checkbox" checked={on} onChange={(e) => props.onToggle(e.target.checked)} />
          {label}
        </label>
      </td>
      <td>
        {L("routine.every")}{" "}
        <NumberField value={minutes} min={REMINDER_MIN} max={REMINDER_MAX} disabled={!on} onCommit={props.onMinutes} />{" "}
        {L("routine.minutes")}
      </td>
    </tr>
  );
}

/** Number input that only saves on blur / Enter, so typing "15" doesn't save "1" on the way. */
function NumberField(props: {
  value: number;
  min: number;
  max: number;
  step?: number;
  disabled?: boolean;
  onCommit: (v: number) => void;
}) {
  const { value, min, max, step = 1 } = props;
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const n = Number(text);
    if (!text.trim() || !Number.isFinite(n)) return setText(String(value));
    const v = Math.min(max, Math.max(min, Math.round(n / step) * step));
    setText(String(v));
    if (v !== value) props.onCommit(v);
  };
  return (
    <input
      type="number"
      className="num"
      value={text}
      min={min}
      max={max}
      step={step}
      disabled={props.disabled}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
    />
  );
}

function HourInput({ value, onChange }: { value: number; onChange: (v: number) => void }) {
  return (
    <select value={value} onChange={(e) => onChange(Number(e.target.value))} style={{ width: 70 }}>
      {Array.from({ length: 24 }, (_, h) => (
        <option key={h} value={h}>
          {String(h).padStart(2, "0")}:00
        </option>
      ))}
    </select>
  );
}

/** Web search on/off and the optional Brave Search key (kept in the keyring). */
function InternetSection({ s, L, update, report }: { s: Settings; L: L; update: (p: Partial<Settings>) => void; report: (m: string) => void }) {
  const [hasKey, setHasKey] = useState(false);
  const [key, setKey] = useState("");
  useEffect(() => {
    api.webKeyStatus().then(setHasKey).catch(() => setHasKey(false));
  }, []);
  const save = async (value: string) => {
    try {
      const has = await api.setApiKey("web:brave", value);
      setHasKey(has);
      setKey("");
      if (value && !has) throw new Error(L("ai.keyNotStored"));
      report(L("common.saved"));
    } catch (e) {
      report(L("common.error", { msg: errorText(e) }));
    }
  };
  return (
    <>
      <h2>{L("web.title")}</h2>
      <label className="check">
        <input type="checkbox" checked={s.webAccess} onChange={(e) => update({ webAccess: e.target.checked })} />
        {L("web.allow")}
      </label>
      <small>{L("web.hint")}</small>
      <label>
        {L("web.braveKey")} {hasKey ? `✅ ${L("web.keySaved")}` : ""}
        <div className="row">
          <input
            type="password"
            placeholder={L(hasKey ? "web.keyReplace" : "web.keyPlaceholder")}
            value={key}
            autoComplete="off"
            onChange={(e) => setKey(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && key.trim() && void save(key.trim())}
          />
          <button type="button" className="btn" disabled={!key.trim()} onClick={() => void save(key.trim())}>
            {L("ai.saveKey")}
          </button>
          {hasKey && (
            <button type="button" className="btn" onClick={() => void save("")}>
              {L("web.keyRemove")}
            </button>
          )}
        </div>
        <small>{L("web.braveHint")}</small>
      </label>
    </>
  );
}

function AiTab({
  s,
  L,
  update,
  report,
}: {
  s: Settings;
  L: L;
  update: (p: Partial<Settings>) => void;
  report: (m: string) => void;
}) {
  const [keys, setKeys] = useState<Record<string, boolean>>({});
  useEffect(() => {
    api.apiKeyStatus().then(setKeys);
  }, [s.providers]);

  const setProvider = (i: number, patch: Partial<ProviderConfig>) => {
    const providers = s.providers.map((p, j) => (j === i ? { ...p, ...patch } : p));
    update({ providers });
  };
  const addCustom = () => {
    const id = `custom-${Date.now().toString(36)}`;
    update({
      providers: [
        ...s.providers,
        { id, kind: "openai", name: "Custom (OpenAI-compatible)", baseUrl: "http://localhost:8080/v1", model: "", needsKey: false, models: [] },
      ],
    });
  };

  return (
    <section>
      <h2>{L("ai.routes")}</h2>
      <div className="grid2">
        <label>
          {L("ai.casual")}
          <select value={s.routeCasual ?? ""} onChange={(e) => update({ routeCasual: e.target.value || null, routeCasualModel: null })}>
            <option value="">—</option>
            {s.providers.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <RouteModel s={s} route="routeCasual" update={update} />
        </label>
        <label>
          {L("ai.heavy")}
          <select value={s.routeHeavy ?? ""} onChange={(e) => update({ routeHeavy: e.target.value || null, routeHeavyModel: null })}>
            <option value="">—</option>
            {s.providers.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <RouteModel s={s} route="routeHeavy" update={update} />
        </label>
      </div>
      <small>{L("ai.local")}</small>
      <InternetSection s={s} L={L} update={update} report={report} />
      <h2>{L("ai.providers")}</h2>
      {s.providers.map((p, i) => (
        <ProviderCard
          key={p.id}
          p={p}
          hasKey={!!keys[p.id]}
          L={L}
          onChange={(patch) => setProvider(i, patch)}
          onRemove={p.id.startsWith("custom-") ? () => update({ providers: s.providers.filter((x) => x.id !== p.id) }) : undefined}
          onKeySaved={(has) => setKeys((k) => ({ ...k, [p.id]: has }))}
          report={report}
        />
      ))}
      <button className="btn" onClick={addCustom}>
        + OpenAI-compatible
      </button>
    </section>
  );
}

function RouteModel({
  s,
  route,
  update,
}: {
  s: Settings;
  route: "routeCasual" | "routeHeavy";
  update: (p: Partial<Settings>) => void;
}) {
  const p = s.providers.find((x) => x.id === s[route]);
  if (!p) return null;
  const key = route === "routeCasual" ? "routeCasualModel" : "routeHeavyModel";
  const value = s[key] ?? p.model;
  const models = p.models.includes(value) ? p.models : [value, ...p.models];
  return (
    <select value={value} onChange={(e) => update({ [key]: e.target.value })}>
      {models.map((m) => (
        <option key={m} value={m}>
          {m}
        </option>
      ))}
    </select>
  );
}

function ProviderCard({
  p,
  hasKey,
  L,
  onChange,
  onRemove,
  onKeySaved,
  report,
}: {
  p: ProviderConfig;
  hasKey: boolean;
  L: L;
  onChange: (patch: Partial<ProviderConfig>) => void;
  onRemove?: () => void;
  onKeySaved: (has: boolean) => void;
  report: (m: string) => void;
}) {
  const [baseUrl, setBaseUrl] = useState(p.baseUrl);
  const [model, setModel] = useState(p.model);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const models = p.models;
  // The backend may pick a model after a refresh: follow it.
  useEffect(() => setModel(p.model), [p.model]);
  useEffect(() => setBaseUrl(p.baseUrl), [p.baseUrl]);
  const refresh = (quiet: boolean) =>
    api.refreshModels(p.id).then(
      (s) => void (!quiet && report(L("ai.modelsFound", { n: s.providers.find((x) => x.id === p.id)?.models.length ?? 0 }))),
      (e) => {
        if (!quiet) throw e;
      },
    );
  // Load the model list automatically for local servers and providers with a key.
  useEffect(() => {
    if (p.models.length === 0 && (!p.needsKey || hasKey)) void refresh(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasKey]);
  const draft = { ...p, baseUrl, model };
  const commit = () => {
    if (baseUrl !== p.baseUrl) {
      onChange({ baseUrl, model, models: [] });
      window.setTimeout(() => void refresh(true), 300);
    } else if (model !== p.model) onChange({ model });
  };
  /** Save a typed key (also done automatically before Test / Fetch models). */
  const saveKey = async (quiet: boolean) => {
    if (!key.trim()) return;
    const has = await api.setApiKey(p.id, key.trim());
    setKey("");
    onKeySaved(has);
    if (!has) throw new Error(L("ai.keyNotStored"));
    if (!p.needsKey) onChange({ needsKey: true, baseUrl, model });
    if (!quiet) report(L("common.saved"));
  };
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      report(L("common.error", { msg: errorText(e) }));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="card">
      <div className="card-head">
        <strong>{p.name}</strong>
        <span className="tag">{p.kind === "anthropic" ? "Anthropic API" : "OpenAI-compatible"}</span>
        {p.needsKey && <span className={`tag ${hasKey ? "ok" : ""}`}>{hasKey ? L("ai.keySaved") : L("ai.noKey")}</span>}
        {onRemove && (
          <button className="link" onClick={onRemove}>
            {L("perm.remove")}
          </button>
        )}
      </div>
      <div className="grid2">
        <label>
          {L("ai.baseUrl")}
          <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} onBlur={commit} />
        </label>
        <label>
          {L("ai.model")}
          {models.length > 0 ? (
            <select
              value={models.includes(model) ? model : "__custom"}
              onChange={(e) => {
                if (e.target.value === "__custom") return setModel("");
                setModel(e.target.value);
                onChange({ model: e.target.value });
              }}
            >
              {models.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
              <option value="__custom">{L("ai.customModel")}</option>
            </select>
          ) : null}
          {(models.length === 0 || !models.includes(model)) && (
            <input value={model} placeholder="model-id" onChange={(e) => setModel(e.target.value)} onBlur={commit} />
          )}
        </label>
      </div>
      <div className="row">
        <input
          type="password"
          placeholder={L("ai.apiKey")}
          value={key}
          onChange={(e) => setKey(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void run(async () => {
            await saveKey(false);
            await refresh(false);
          })}
          autoComplete="off"
        />
        <button
          className="btn"
          disabled={busy}
          onClick={() =>
            run(async () => {
              await saveKey(false);
              // Key added: load the provider's models straight away.
              await refresh(false);
            })
          }
        >
          {L("ai.saveKey")}
        </button>
        <button className="btn" disabled={busy} onClick={() => run(async () => {
          await saveKey(true);
          await refresh(false);
        })}>
          {L("ai.fetchModels")}
        </button>
        <button
          className="btn primary"
          disabled={busy}
          onClick={() =>
            run(async () => {
              await saveKey(true);
              let test = draft;
              if (!test.model.trim()) {
                // No model chosen yet: load the list and let Hina pick one.
                const s = await api.refreshModels(p.id);
                test = { ...test, model: s.providers.find((x) => x.id === p.id)?.model ?? "" };
              }
              commit();
              report(L("ai.testOk", { text: (await api.testProvider(test)).slice(0, 80) }));
            })
          }
        >
          {L("ai.test")}
        </button>
      </div>
    </div>
  );
}

function Permissions({ s, L, report }: { s: Settings; L: L; report: (m: string) => void }) {
  const [info, setInfo] = useState<{ blacklist: string[]; appData: string } | null>(null);
  useEffect(() => {
    api.permissionInfo().then(setInfo);
  }, []);
  const choose = async (tier: number) => {
    let ack = false;
    if (tier === 3) {
      ack = window.confirm(L("perm.tier3Warn"));
      if (!ack) return;
    }
    try {
      await api.setTier(tier, ack);
    } catch (e) {
      report(L("common.error", { msg: errorText(e) }));
    }
  };
  const safe = (f: () => Promise<unknown>) => f().catch((e) => report(L("common.error", { msg: errorText(e) })));
  return (
    <section>
      {[1, 2, 3].map((tier) => (
        <label key={tier} className={`tier ${s.tier === tier ? "active" : ""} ${tier === 3 ? "risk" : ""}`}>
          <input type="radio" name="tier" checked={s.tier === tier} onChange={() => void choose(tier)} />
          <div>
            <strong>{L(`perm.tier${tier}`)}</strong>
            <small>{L(`perm.tier${tier}Desc`)}</small>
            {tier === 1 && info && <code>{info.appData}</code>}
          </div>
        </label>
      ))}
      <h2>{L("perm.folders")}</h2>
      {s.workspaceFolders.map((f) => (
        <div key={f} className="row">
          <code style={{ flex: 1 }}>{f}</code>
          <button className="link" onClick={() => safe(() => api.removeWorkspaceFolder(f))}>
            {L("perm.remove")}
          </button>
        </div>
      ))}
      <button className="btn" onClick={() => safe(() => api.addWorkspaceFolder())}>
        {L("perm.addFolder")}
      </button>
      <h2>{L("perm.blocked")}</h2>
      <div className="chips">
        {info?.blacklist.map((b) => (
          <code key={b}>{b}</code>
        ))}
      </div>
      <p className="note">🛡️ {L("perm.deleteRule")}</p>
      <button
        className="btn"
        onClick={() => safe(async () => report(`↶ ${await api.undoBatch()}`))}
      >
        ↶ {L("perm.undoLast")}
      </button>
    </section>
  );
}

/** "12.3 MB" */
export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

const KEEP_DAYS = [0, 7, 30, 90, 180, 365];
const LIMITS_MB = [50, 100, 200, 500, 1000, 5000];

function StorageSection({ s, L, report, update }: { s: Settings; L: L; report: (m: string) => void; update: (p: Partial<Settings>) => void }) {
  const [info, setInfo] = useState<StorageInfo | null>(null);
  const [confirming, setConfirming] = useState(false);
  const load = () => void api.storageInfo().then(setInfo);
  useEffect(load, [s.storageLimitMb]);
  useEvent("chat://reply", load);
  useEvent("chat://reset", load);
  if (!info) return null;
  const used = info.chatBytes + info.memoryBytes;
  const percent = Math.min(100, (used / info.limitBytes) * 100);
  return (
    <>
      <h2>{L("storage.title")}</h2>
      <div className="usage">
        <div className={`usage-bar${percent >= 90 ? " warn" : ""}`}>
          <i style={{ width: `${Math.max(percent, 1)}%` }} />
        </div>
        <small>
          {L("storage.used", { used: bytes(used), limit: bytes(info.limitBytes) })} · {L("storage.chat", { size: bytes(info.chatBytes), days: info.chatDays })} ·{" "}
          {L("storage.memory", { size: bytes(info.memoryBytes) })}
        </small>
      </div>
      <div className="grid2">
        <label>
          {L("storage.keep")}
          <select value={s.historyDays} onChange={(e) => update({ historyDays: Number(e.target.value) })}>
            {[...new Set([...KEEP_DAYS, s.historyDays])].sort((a, b) => (a || 1e9) - (b || 1e9)).map((d) => (
              <option key={d} value={d}>
                {d === 0 ? L("storage.forever") : L("storage.days", { n: d })}
              </option>
            ))}
          </select>
        </label>
        <label>
          {L("storage.limit")}
          <select value={s.storageLimitMb} onChange={(e) => update({ storageLimitMb: Number(e.target.value) })}>
            {[...new Set([...LIMITS_MB, s.storageLimitMb])].sort((a, b) => a - b).map((mb) => (
              <option key={mb} value={mb}>
                {bytes(mb * 1024 * 1024)}
              </option>
            ))}
          </select>
        </label>
      </div>
      <small>{L("storage.keepHint")}</small>
      <small>{L("storage.limitHint")}</small>
      <small>{L("storage.memoryHint")}</small>
      <div className="row">
        <button className="btn" onClick={() => void api.openDocumentsFolder().catch((e) => report(L("common.error", { msg: errorText(e) })))}>
          📂 {L("storage.openDocs")}
        </button>
        <button
          className={`btn${confirming ? " danger" : ""}`}
          disabled={info.chatDays === 0}
          onBlur={() => setConfirming(false)}
          onClick={() => {
            if (!confirming) return setConfirming(true);
            setConfirming(false);
            api.clearChatHistory().then(
              (n) => {
                report(L("storage.cleared", { n }));
                load();
              },
              (e) => report(L("common.error", { msg: errorText(e) })),
            );
          }}
        >
          🗑️ {L(confirming ? "storage.clearConfirm" : "storage.clear")}
        </button>
      </div>
    </>
  );
}

function ProfileTab({ s, L, report, update }: { s: Settings; L: L; report: (m: string) => void; update: (p: Partial<Settings>) => void }) {
  const [p, setP] = useState<Profile | null>(null);
  const [timers, setTimers] = useState<Timer[]>([]);
  useEffect(() => {
    api.getProfile().then(setP);
    api.listTimers().then(setTimers);
  }, []);
  useEvent<Timer[]>("timers://changed", setTimers);
  if (!p) return null;
  const field = (k: keyof Profile, type = "text") => (
    <label>
      {L(`profile.${k}`)}
      <input type={type} value={p[k]} onChange={(e) => setP({ ...p, [k]: e.target.value })} />
    </label>
  );
  return (
    <section>
      <div className="grid2">
        {field("name")}
        {field("gender")}
        {field("birthday", "date")}
        {field("address")}
      </div>
      <div className="row">
        <button
          className="btn primary"
          onClick={() =>
            api.saveProfile(p).then(
              () => report(L("profile.saved")),
              (e) => report(L("common.error", { msg: errorText(e) })),
            )
          }
        >
          {L("profile.save")}
        </button>
        <button className="btn" onClick={() => void api.openMemoryFolder()}>
          📂 {L("profile.openMemory")}
        </button>
      </div>
      <small>{L("profile.memoryHint")}</small>
      <StorageSection s={s} L={L} report={report} update={update} />
      <h2>{L("timers.title")}</h2>
      {timers.length === 0 && <small>{L("timers.none")}</small>}
      {timers.map((tm) => (
        <div key={tm.id} className="row">
          <span style={{ flex: 1 }}>
            ⏰ {new Date(tm.at).toLocaleString()} — {tm.label}
          </span>
          <button className="link" onClick={() => void api.cancelTimer(tm.id)}>
            {L("timers.cancel")}
          </button>
        </div>
      ))}
    </section>
  );
}

function Skins({ s, L, update }: { s: Settings; L: L; update: (p: Partial<Settings>) => void }) {
  const [skins, setSkins] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => {
    api.listSkins().then(setSkins);
  }, []);
  return (
    <section>
      {skins.map((sk) => (
        <label key={sk.id} className={`tier ${s.skin === sk.id ? "active" : ""}`}>
          <input type="radio" checked={s.skin === sk.id} onChange={() => update({ skin: sk.id })} />
          <div>
            <strong>{sk.name}</strong>
            <small>{sk.id}</small>
          </div>
        </label>
      ))}
      <button className="btn" onClick={() => void api.openSkinsFolder()}>
        📂 {L("skins.openFolder")}
      </button>
      <p className="note">{L("skins.hint")}</p>
    </section>
  );
}

function PluginsTab({ L, report }: { L: L; report: (m: string) => void }) {
  const [list, setList] = useState<PluginInfo[]>([]);
  const load = () => api.listPlugins().then(setList);
  useEffect(() => {
    void load();
  }, []);
  useEvent("plugins://changed", () => void load());
  useEvent("settings://changed", () => void load());
  const act = (f: () => Promise<unknown>) => f().then(load, (e) => report(L("common.error", { msg: errorText(e) })));

  return (
    <section>
      <h2>{L("plugins.title")}</h2>
      <small>{L("plugins.hint")}</small>
      {list.length === 0 && <p className="muted">{L("plugins.none")}</p>}
      {list.map((p) => (
        <div className="card" key={p.manifest.id}>
          <div className="card-head">
            <strong>{p.manifest.name}</strong>
            <span className="tag">{p.manifest.mcp ? "MCP" : "Skill"}</span>
            <span className={`tag ${p.status === "running" || p.status === "skill" ? "ok" : ""}`}>{p.status}</span>
          </div>
          {p.manifest.description && <div className="muted">{p.manifest.description}</div>}
          {p.tools.length > 0 && <small>{L("plugins.tools", { list: p.tools.join(", ") })}</small>}
          <div className="row">
            <label className="check">
              <input
                type="checkbox"
                checked={p.enabled}
                onChange={(e) => {
                  if (e.target.checked && p.manifest.mcp && !window.confirm(L("plugins.enableWarn", { cmd: `${p.manifest.mcp.command} ${p.manifest.mcp.args.join(" ")}` })))
                    return;
                  void act(() => api.setPluginEnabled(p.manifest.id, e.target.checked));
                }}
              />
              {L("plugins.enabled")}
            </label>
            {p.manifest.mcp && (
              <label className="check">
                <input type="checkbox" checked={p.autoApprove} onChange={(e) => void act(() => api.setPluginAutoApprove(p.manifest.id, e.target.checked))} />
                {L("plugins.autoApprove")}
              </label>
            )}
            {p.enabled && p.manifest.mcp && (
              <button className="btn" onClick={() => void act(() => api.restartPlugin(p.manifest.id))}>
                {L("plugins.restart")}
              </button>
            )}
          </div>
        </div>
      ))}
      <PluginFinder L={L} report={report} onAdded={() => void load()} />
    </section>
  );
}
