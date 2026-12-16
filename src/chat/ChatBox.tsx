import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { useZoomKeys } from "../zoom";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  api,
  errorText,
  useEvent,
  type Attachment,
  type ChatEntry,
  type ChatError,
  type ConfirmRequest,
  type OrganizePlan,
  type OutputFile,
  type PendingDelete,
  type Settings,
  type Task,
  type Timer,
} from "../api";
import { line, localeOf, t } from "../i18n";
import { DeleteCard, Markdown, PlanCard, UndoCard, hhmm, stripNotePrefix } from "./Cards";
import { ModelMenu, readyGroups } from "./ModelMenu";
import { TaskPanel } from "./TaskPanel";
import { TimerPanel } from "./TimerPanel";
import "./chat.css";

type CardBody =
  | { kind: "plan"; plan: OrganizePlan }
  | { kind: "delete"; req: PendingDelete }
  | { kind: "undo"; batch: string; text: string }
  | { kind: "confirm"; req: ConfirmRequest }
  | { kind: "file"; file: OutputFile }
  | { kind: "task"; task: Task; saved: boolean }
  | { kind: "info"; text: string };
/** `at`: when the card came, so it shows between the messages of that moment. */
type Card = CardBody & { at: string };

/** A card goes after the messages logged up to this long after it (its own message is
 * logged just after the card is sent). */
const CARD_SLACK_MS = 1500;

/** "Mon 8 Dec, 09:00 · 30 min" for a task card. */
function taskWhen(task: Task, lang: string): string {
  const [y, m, d] = task.date.split("-").map(Number);
  const date = new Date(y, m - 1, d).toLocaleDateString(localeOf(lang), { weekday: "short", day: "numeric", month: "short" });
  const parts = [task.time ? `${date}, ${task.time}` : date];
  if (task.minutes) parts.push(`${task.minutes} ${t(lang, "tasks.minutesShort")}`);
  return parts.join(" · ");
}

/** Messages loaded at first, and how many more each scroll to the top loads. */
const PAGE = 60;

/** Local calendar day of an ISO time, e.g. "2026-12-06". */
export function dayKey(iso: string): string {
  const d = new Date(iso);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** "Today", "Yesterday", or the date in the UI language. */
export function dayLabel(iso: string, lang: string, now = new Date()): string {
  const key = dayKey(iso);
  if (key === dayKey(now.toISOString())) return t(lang, "chat.today");
  const y = new Date(now);
  y.setDate(y.getDate() - 1);
  if (key === dayKey(y.toISOString())) return t(lang, "chat.yesterday");
  const d = new Date(iso);
  const sameYear = d.getFullYear() === now.getFullYear();
  return d.toLocaleDateString(localeOf(lang), { weekday: "long", day: "numeric", month: "long", ...(sameYear ? {} : { year: "numeric" }) });
}

interface Props {
  settings: Settings;
  user: string;
  avatar: string;
  open: boolean;
  onClose: () => void;
  onTyping: () => void;
  /** Hina has something to show (card / confirmation): open the box. */
  onNeedsAttention: () => void;
  /** True while a confirmation is waiting — the box must not auto-minimize. */
  onBusyChange: (busy: boolean) => void;
  /** Header pressed: move the window. */
  onDragStart: () => void;
}

/** Same limit as MAX_ATTACHMENTS in src-tauri/src/chat.rs. */
const MAX_FILES = 10;

function fileIcon(ext: string): string {
  if (["doc", "docx", "docm", "odt", "rtf", "pages"].includes(ext)) return "📝";
  if (["ppt", "pptx", "pptm", "ppsx", "odp", "key"].includes(ext)) return "📊";
  if (["xls", "xlsx", "xlsm", "xlsb", "ods", "csv", "tsv"].includes(ext)) return "📈";
  if (ext === "pdf") return "📕";
  if (ext === "epub") return "📚";
  if (["png", "jpg", "jpeg", "gif", "webp"].includes(ext)) return "🖼️";
  return "📄";
}

function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

type ResizeDir = "North" | "South" | "East" | "West" | "NorthEast" | "NorthWest" | "SouthEast" | "SouthWest";
const EDGES: ResizeDir[] = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"];

/**
 * Messenger-style chat box. Always mounted (hidden when closed) so it keeps
 * history and catches events while minimized.
 */
export function ChatBox({ settings, user, avatar, open, onClose, onTyping, onNeedsAttention, onBusyChange, onDragStart }: Props) {
  const [history, setHistory] = useState<ChatEntry[]>([]);
  /** How many messages to show; scrolling to the top raises it. */
  const [limit, setLimit] = useState(PAGE);
  const [more, setMore] = useState(false);
  /** Scroll position to keep while older messages are added above. */
  const keepScroll = useRef<{ height: number; top: number } | null>(null);
  /** Follow new messages: on while the list is at (or near) the bottom. */
  const stickRef = useRef(true);
  /** Scrolled up: show the "jump to the latest" button. */
  const [awayFromBottom, setAwayFromBottom] = useState(false);
  const [thinking, setThinking] = useState(false);
  const [tool, setTool] = useState<string | null>(null);
  const [cards, setCards] = useState<Card[]>([]);
  const [draft, setDraft] = useState("");
  const [files, setFiles] = useState<Attachment[]>([]);
  /** The calendar or the countdowns replace the conversation while open. */
  const [panel, setPanel] = useState<"chat" | "tasks" | "timers">("chat");
  const toggle = (p: "tasks" | "timers") => setPanel((cur) => (cur === p ? "chat" : p));
  // Running countdowns, for the badge on ⏱️.
  const [countdowns, setCountdowns] = useState(0);
  const countTimers = (list: Timer[]) => setCountdowns(list.filter((x) => x.started).length);
  useEffect(() => {
    void api.listTimers().then(countTimers);
  }, []);
  useEvent<Timer[]>("timers://changed", countTimers);
  /** The native file picker is open: it takes focus, which must not minimize the box. */
  const [picking, setPicking] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const lang = settings.language;
  const persona = settings.persona;
  const vars = { user };
  useZoomKeys(open ? settings.uiZoom : undefined);

  const limitRef = useRef(limit);
  limitRef.current = limit;
  const refresh = () =>
    api.chatHistory(limitRef.current).then((p) => {
      setHistory(p.entries);
      setMore(p.more);
    });
  useEffect(() => {
    void refresh();
  }, [limit]);
  // Opening the chat shows the conversation (or the panel a shortcut asked for) at its latest
  // message, wherever it was left.
  const openRef = useRef(open);
  openRef.current = open;
  const wantedPanel = useRef<"tasks" | "timers" | null>(null);
  useEvent<"tasks" | "timers">("chat://panel", (p) => {
    if (openRef.current) setPanel(p);
    else wantedPanel.current = p;
  });
  useLayoutEffect(() => {
    if (!open) return;
    setPanel(wantedPanel.current ?? "chat");
    wantedPanel.current = null;
    stickRef.current = true;
    setAwayFromBottom(false);
    // The window grows to chat size a moment later: jump (not glide) again once it has.
    const jump = () => {
      const el = listRef.current;
      if (el && stickRef.current) el.scrollTop = el.scrollHeight;
    };
    const ids = [0, 60, 200, 500].map((ms) => window.setTimeout(jump, ms));
    return () => ids.forEach((id) => window.clearTimeout(id));
  }, [open]);
  useLayoutEffect(() => {
    const el = listRef.current;
    if (!el) return;
    const kept = keepScroll.current;
    if (kept) {
      // Older messages were added above: stay where the user was reading.
      keepScroll.current = null;
      el.scrollTop = el.scrollHeight - kept.height + kept.top;
      return;
    }
    if (stickRef.current) el.scrollTo({ top: el.scrollHeight, behavior: "smooth" });
  }, [history, thinking, cards]);
  // Back from the calendar / countdowns: the list is new, show its end.
  useLayoutEffect(() => {
    const el = listRef.current;
    if (panel === "chat" && el) el.scrollTop = el.scrollHeight;
  }, [panel]);
  const toLatest = () => {
    stickRef.current = true;
    setAwayFromBottom(false);
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight, behavior: "smooth" });
  };
  const onScroll = () => {
    const el = listRef.current;
    if (!el) return;
    const away = el.scrollHeight - el.scrollTop - el.clientHeight > 120;
    stickRef.current = !away;
    setAwayFromBottom(away);
    if (!more || keepScroll.current || el.scrollTop > 40) return;
    keepScroll.current = { height: el.scrollHeight, top: el.scrollTop };
    setLimit((n) => n + PAGE);
  };
  useEffect(() => {
    if (open) window.setTimeout(() => inputRef.current?.focus(), 50);
  }, [open]);
  useEffect(() => {
    onBusyChange(picking || cards.some((c) => c.kind === "confirm" || c.kind === "delete"));
  }, [cards, picking, onBusyChange]);

  const now = () => new Date().toISOString();
  const addCard = (c: CardBody) => {
    stickRef.current = true;
    setCards((cs) => [...cs.filter((x) => x.kind !== "info"), { ...c, at: now() }]);
    onNeedsAttention();
  };
  const dropCard = (c: Card) => setCards((cs) => cs.filter((x) => x !== c));
  // A card that changes (Add pressed, Undo…) keeps its place.
  const replaceCard = (c: Card, next: CardBody) => setCards((cs) => cs.map((x) => (x === c ? { ...next, at: c.at } : x)));
  const info = (text: string) => {
    stickRef.current = true;
    setCards((cs) => [...cs.filter((x) => x.kind !== "info"), { kind: "info", text, at: now() }]);
  };

  useEvent("chat://thinking", () => {
    setThinking(true);
    setTool(null);
    void refresh();
  });
  useEvent<string>("chat://tool", setTool);
  useEvent("chat://reply", () => {
    setThinking(false);
    setTool(null);
    void refresh();
  });
  useEvent("chat://reset", () => {
    setCards([]);
    void refresh();
  });
  useEvent<OutputFile>("chat://file", (file) => addCard({ kind: "file", file }));
  // A task Hina added (with Undo), or proposed (Add / Skip) when a small local model is chatting.
  useEvent<{ task: Task; saved: boolean }>("chat://task", ({ task, saved }) => addCard({ kind: "task", task, saved }));
  // Errors are kept in the chat log, so they show at the time they happened.
  useEvent<ChatError>("chat://error", () => {
    setThinking(false);
    setTool(null);
    void refresh();
  });
  useEvent("chat://logged", () => void refresh());
  useEvent<OrganizePlan>("files://plan", (plan) => {
    setThinking(false);
    addCard({ kind: "plan", plan });
  });
  useEvent<PendingDelete>("files://delete-request", (req) => addCard({ kind: "delete", req }));
  useEvent<ConfirmRequest>("tools://confirm", (req) => addCard({ kind: "confirm", req }));
  useEvent<Attachment[]>("chat://attach", (list) => {
    addFiles(list);
    window.setTimeout(() => inputRef.current?.focus(), 50);
  });

  const addFiles = (list: Attachment[]) =>
    setFiles((fs) => [...fs, ...list.filter((a) => !fs.some((f) => f.path === a.path))].slice(0, MAX_FILES));
  const pickFiles = async () => {
    setPicking(true);
    try {
      addFiles(await api.pickAttachments());
    } catch (e) {
      info(t(lang, "common.error", { msg: errorText(e) }));
    } finally {
      setPicking(false);
      window.setTimeout(() => inputRef.current?.focus(), 50);
    }
  };

  const send = async () => {
    const text = draft.trim();
    if (files.length) {
      // Files go with the message; an empty message lets Hina decide (summarize or follow it).
      const names = files.map((f) => f.name).join(" · ");
      stickRef.current = true;
      setHistory((h) => [...h, { role: "user", text: `📎 ${names}${text ? `\n${text}` : ""}`, at: new Date().toISOString() }]);
      setThinking(true);
      setDraft("");
      setFiles([]);
      void api.chatSend(text, files.map((f) => f.path));
      return;
    }
    if (!text) return;
    setDraft("");
    const note = stripNotePrefix(text);
    if (note !== null) {
      try {
        const r = await api.quickNote(note);
        // The note and Hina's answer stay in the chat history.
        stickRef.current = true;
        await api.chatSay(r.remindAt ? line(lang, persona, "noteSavedTime", { ...vars, time: hhmm(r.remindAt) }) : line(lang, persona, "noteSaved", vars));
      } catch (e) {
        info(t(lang, "common.error", { msg: errorText(e) }));
      }
      return;
    }
    stickRef.current = true;
    setHistory((h) => [...h, { role: "user", text, at: new Date().toISOString() }]);
    setThinking(true);
    void api.chatSend(text);
  };

  const entryView = (m: ChatEntry, i: number) => {
          const time = new Date(m.at);
          const clock = time.toLocaleTimeString(localeOf(lang), { hour: "2-digit", minute: "2-digit" });
          const newDay = i === 0 || dayKey(history[i - 1].at) !== dayKey(m.at);
          return (
            <div key={`${m.at}-${i}`} className="entry">
              {newDay && (
                <div className="day-divider">
                  <span>{dayLabel(m.at, lang)}</span>
                </div>
              )}
              {m.role === "error" ? (
                <div className="row-msg assistant">
                  <img className="avatar small" src={avatar} alt="" />
                  <div className="bubble-col">
                    <div className="msg assistant error">
                      <Markdown text={errorLine(m)} />
                    </div>
                    <time dateTime={m.at} title={time.toLocaleString(localeOf(lang))}>
                      {clock}
                    </time>
                  </div>
                </div>
              ) : m.role === "divider" ? (
                <div className="convo-divider">
                  <span>
                    🧹 {t(lang, "chat.newConversation")} · {clock}
                  </span>
                </div>
              ) : (
                <div className={`row-msg ${m.role}`}>
                  {m.role === "assistant" && <img className="avatar small" src={avatar} alt="" />}
                  <div className="bubble-col">
                    <div className={`msg ${m.role}`}>{m.role === "assistant" ? <Markdown text={m.text} /> : m.text}</div>
                    <time dateTime={m.at} title={time.toLocaleString(localeOf(lang))}>
                      {clock}
                    </time>
                  </div>
                </div>
              )}
            </div>
          );
        };

  const cardView = (c: Card, i: number) => (
          <div key={`card-${i}`} className="row-msg assistant">
            <img className="avatar small" src={avatar} alt="" />
            <div className="msg assistant card">
              {c.kind === "info" && <Markdown text={c.text} />}
              {c.kind === "task" && (
                <div className="file-card task-card">
                  <div>
                    📅 {t(lang, c.saved ? "taskCard.added" : "taskCard.proposed")} <b>{c.task.title}</b>
                  </div>
                  <small>
                    {taskWhen(c.task, lang)}
                    {c.task.note ? ` · ${c.task.note}` : ""}
                  </small>
                  <div className="row">
                    {c.saved ? (
                      <button
                        className="btn"
                        onClick={() =>
                          void api
                            .taskDelete(c.task.id)
                            .then(() => replaceCard(c, { kind: "info", text: t(lang, "taskCard.undone", { title: c.task.title }) }))
                            .catch((e) => err(c, errorText(e)))
                        }
                      >
                        ↩ {t(lang, "taskCard.undo")}
                      </button>
                    ) : (
                      <>
                        <button
                          className="btn primary"
                          onClick={() =>
                            void api
                              .taskSave({ ...c.task, id: "" })
                              .then((task) => replaceCard(c, { kind: "task", task, saved: true }))
                              .catch((e) => err(c, errorText(e)))
                          }
                        >
                          {t(lang, "taskCard.add")}
                        </button>
                        <button className="btn" onClick={() => dropCard(c)}>
                          {t(lang, "taskCard.skip")}
                        </button>
                      </>
                    )}
                  </div>
                </div>
              )}
              {c.kind === "file" && (
                <div className="file-card">
                  <div>
                    {fileIcon(c.file.name.split(".").pop()?.toLowerCase() ?? "")}{" "}
                    {t(lang, c.file.action === "edited" ? "file.edited" : "file.created", { name: c.file.name })}
                  </div>
                  <small title={c.file.path}>{c.file.path}</small>
                  <div className="row">
                    <button className="btn primary" onClick={() => void api.openOutput(c.file.path, false).catch((e) => err(c, errorText(e)))}>
                      {t(lang, "file.open")}
                    </button>
                    <button className="btn" onClick={() => void api.openOutput(c.file.path, true).catch((e) => err(c, errorText(e)))}>
                      📂 {t(lang, "file.reveal")}
                    </button>
                  </div>
                </div>
              )}
              {c.kind === "plan" && (
                <PlanCard
                  plan={c.plan}
                  lang={lang}
                  intro={line(lang, persona, "planReady", vars)}
                  onDone={(r, e) =>
                    e
                      ? err(c, e)
                      : r
                        ? replaceCard(c, { kind: "undo", batch: r.batch, text: line(lang, persona, "planApplied", { ...vars, count: r.moved }) })
                        : dropCard(c)
                  }
                />
              )}
              {c.kind === "undo" && (
                <UndoCard
                  text={c.text}
                  batch={c.batch}
                  lang={lang}
                  onUndone={(n, e) => (e ? err(c, e) : replaceCard(c, { kind: "info", text: line(lang, persona, "undoDone", { ...vars, count: n ?? 0 }) }))}
                />
              )}
              {c.kind === "delete" && (
                <DeleteCard
                  req={c.req}
                  lang={lang}
                  intro={line(lang, persona, "deleteAsk", vars)}
                  onDone={(n, e) =>
                    e ? err(c, e) : n !== null ? replaceCard(c, { kind: "info", text: line(lang, persona, "deleteDone", { ...vars, count: n }) }) : dropCard(c)
                  }
                />
              )}
              {c.kind === "confirm" && (
                <div>
                  <div>{t(lang, "confirm.title", { tool: c.req.tool, plugin: c.req.plugin })}</div>
                  <pre className="args">{JSON.stringify(c.req.args, null, 1).slice(0, 600)}</pre>
                  <div className="row">
                    <button
                      className="btn primary"
                      onClick={() => {
                        void api.answerToolConfirm(c.req.token, true);
                        dropCard(c);
                      }}
                    >
                      {t(lang, "confirm.allow")}
                    </button>
                    <button
                      className="btn"
                      onClick={() => {
                        void api.setPluginAutoApprove(c.req.plugin, true);
                        void api.answerToolConfirm(c.req.token, true);
                        dropCard(c);
                      }}
                    >
                      {t(lang, "confirm.always")}
                    </button>
                    <button
                      className="btn"
                      onClick={() => {
                        void api.answerToolConfirm(c.req.token, false);
                        dropCard(c);
                      }}
                    >
                      {t(lang, "confirm.deny")}
                    </button>
                  </div>
                </div>
              )}
            </div>
          </div>
        );

  // Messages and cards in time order: each card after the message it answers.
  const timeline: ({ kind: "entry"; m: ChatEntry; i: number } | { kind: "card"; c: Card; i: number })[] = [];
  {
    let ci = 0;
    history.forEach((m, i) => {
      while (ci < cards.length && Date.parse(cards[ci].at) + CARD_SLACK_MS < Date.parse(m.at)) {
        timeline.push({ kind: "card", c: cards[ci], i: ci });
        ci++;
      }
      timeline.push({ kind: "entry", m, i });
    });
    for (; ci < cards.length; ci++) timeline.push({ kind: "card", c: cards[ci], i: ci });
  }

  // ---- Daily / Deep thinking, each with its own model ----
  const deep = settings.chatDeep;
  // Which providers have a saved key: only ready providers are offered in the model menu.
  const [keys, setKeys] = useState<Record<string, boolean>>({});
  useEffect(() => {
    if (open) void api.apiKeyStatus().then(setKeys).catch(() => {});
  }, [open, settings.providers]);
  const routeId = deep ? (settings.routeHeavy ?? settings.routeCasual) : settings.routeCasual;
  const routeProvider = settings.providers.find((p) => p.id === routeId);
  const routeModel = (deep ? settings.routeHeavyModel : settings.routeCasualModel) ?? routeProvider?.model;
  const groups = readyGroups(settings.providers, keys, routeProvider?.id, routeModel ?? undefined);
  const switchModel = (id: string, model: string) => {
    void api.updateSettings(deep ? { routeHeavy: id, routeHeavyModel: model } : { routeCasual: id, routeCasualModel: model });
  };

  /** Hina's words for a failed reply, then the technical message. */
  const errorLine = (m: ChatEntry) => {
    const key = { offline: "offline", config: "noProvider", auth: "authError", permission: "permission" }[m.kind ?? ""];
    const busy = /\b(503|429|overloaded|high demand|UNAVAILABLE|RESOURCE_EXHAUSTED)\b/i.test(m.text);
    const words = key ? line(lang, persona, key, vars) : busy ? t(lang, "chat.busy") : "";
    return words ? `${words}\n\n_${m.text}_` : m.text;
  };
  const err = (c: Card, msg: string) => replaceCard(c, { kind: "info", text: t(lang, "common.error", { msg }) });

  return (
    <div
      className={`chat-box${open ? "" : " hidden"}${deep ? " deep" : ""}`}
      data-hit={open ? "" : undefined}
      style={{ "--ui-zoom": settings.uiZoom } as CSSProperties}
    >
      {EDGES.map((dir) => (
        <div
          key={dir}
          className={`resize resize-${dir}`}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            e.stopPropagation();
            void getCurrentWindow().startResizeDragging(dir);
          }}
        />
      ))}
      <header
        onPointerDown={(e) => {
          if (e.button === 0 && !(e.target as HTMLElement).closest("button")) onDragStart();
        }}
      >
        <div className="who">
          <img className="avatar" src={avatar} alt="" />
          <div>
            <strong>Hina</strong>
            <small>{thinking ? (tool ? t(lang, "chat.tool", { name: tool }) : t(lang, "chat.typing")) : t(lang, "chat.online")}</small>
          </div>
        </div>
        <div className="tools">
          <button
            className={panel === "tasks" ? "on" : ""}
            title={t(lang, panel === "tasks" ? "tasks.close" : "tasks.open")}
            onClick={() => toggle("tasks")}
          >
            📅
          </button>
          <button
            className={`badged${panel === "timers" ? " on" : ""}`}
            title={t(lang, panel === "timers" ? "tasks.close" : "timers.open")}
            onClick={() => toggle("timers")}
          >
            ⏱️
            {countdowns > 0 && <span className="badge">{countdowns}</span>}
          </button>
          <button title={t(lang, "chat.clear")} onClick={() => void api.chatReset()}>
            🧹
          </button>
          <button
            className={settings.chatPinned ? "on" : ""}
            title={t(lang, settings.chatPinned ? "chat.unpin" : "chat.pin")}
            onClick={() => void api.updateSettings({ chatPinned: !settings.chatPinned })}
          >
            📌
          </button>
          <button title={t(lang, "chat.minimize")} onClick={onClose}>
            —
          </button>
        </div>
      </header>
      <div className="mode-bar">
        <div className="mode-toggle" role="radiogroup">
          <button
            className={deep ? "" : "on"}
            title={t(lang, "chat.dailyHint")}
            onClick={() => deep && void api.updateSettings({ chatDeep: false })}
          >
            ☕ {t(lang, "chat.daily")}
          </button>
          <button
            className={deep ? "on" : ""}
            title={t(lang, "chat.deepHint")}
            onClick={() => !deep && void api.updateSettings({ chatDeep: true })}
          >
            🧠 {t(lang, "chat.deep")}
          </button>
        </div>
        <ModelMenu
          groups={groups}
          currentId={routeProvider?.id}
          currentModel={routeModel ?? undefined}
          title={t(lang, "ai.model")}
          emptyText={t(lang, "chat.noModels")}
          onPick={switchModel}
        />
      </div>

      {panel !== "chat" ? (
        <div className="task-wrap" onKeyDown={(e) => e.key === "Escape" && setPanel("chat")}>
          {panel === "tasks" ? <TaskPanel lang={lang} /> : <TimerPanel lang={lang} />}
        </div>
      ) : (
      <>
      <div className="chat-list" ref={listRef} onScroll={onScroll}>
        {history.length > 0 && (
          <div className="history-edge">{more ? t(lang, keepScroll.current ? "chat.loadingOlder" : "chat.older") : t(lang, "chat.start")}</div>
        )}
        {history.filter((m) => m.role !== "divider").length === 0 && cards.length === 0 && (
          <div className="chat-empty">{t(lang, "chat.empty")}</div>
        )}
        {timeline.map((x) => (x.kind === "entry" ? entryView(x.m, x.i) : cardView(x.c, x.i)))}
        {awayFromBottom && (
          <button type="button" className="jump-latest" onClick={toLatest} aria-label={t(lang, "chat.toLatest")} title={t(lang, "chat.toLatest")}>
            ↓
          </button>
        )}
        {thinking && (
          <div className="row-msg assistant">
            <img className="avatar small" src={avatar} alt="" />
            <div className="msg assistant typing">
              <span />
              <span />
              <span />
            </div>
          </div>
        )}
      </div>

      {files.length > 0 && (
        <div className="attach-row">
          {files.map((f) => (
            <span key={f.path} className="attach-chip" title={f.path}>
              <span className="attach-icon">{fileIcon(f.ext)}</span>
              <span className="attach-name">{f.name}</span>
              <small>{fileSize(f.bytes)}</small>
              <button
                type="button"
                aria-label={t(lang, "chat.removeFile")}
                onClick={() => setFiles((fs) => fs.filter((x) => x.path !== f.path))}
              >
                ✕
              </button>
            </span>
          ))}
          <small className="attach-hint">{t(lang, draft.trim() ? "chat.attachWithText" : "chat.attachAuto")}</small>
        </div>
      )}
      <form
        className="chat-input"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <button
          type="button"
          className="attach"
          title={t(lang, "chat.attach")}
          disabled={files.length >= MAX_FILES}
          onClick={() => void pickFiles()}
        >
          📎
        </button>
        <textarea
          ref={inputRef}
          rows={1}
          value={draft}
          placeholder={t(lang, files.length ? "chat.placeholderFiles" : "chat.placeholder")}
          onChange={(e) => {
            setDraft(e.target.value);
            onTyping();
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void send();
            }
            if (e.key === "Escape") onClose();
          }}
        />
        <button type="submit" className="send" disabled={!draft.trim() && !files.length} title={t(lang, "chat.send")}>
          ➤
        </button>
      </form>
      </>
      )}
    </div>
  );
}
