import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getVersion } from "@tauri-apps/api/app";
import { Menu } from "@tauri-apps/api/menu";
import {
  api,
  errorText,
  useEvent,
  useSettings,
  type ChatError,
  type Profile,
  type Rhythm,
  type Settings,
  type TaskEvent,
  type Timer,
  type UpdateInfo,
} from "../api";
import { line, t } from "../i18n";
import { funFact } from "../funfacts";
import { loadSkin } from "../skin/skin";
import type { LoadedSkin } from "../skin/types";
import { Markdown, hhmm, stripNotePrefix } from "../chat/Cards";
import { ChatBox } from "../chat/ChatBox";
import { countdownName } from "../chat/TimerPanel";
import { PetSprite, type Zone } from "./PetSprite";
import { Onboarding } from "./Onboarding";
import hideIcon from "../assets/hide_icon.png";
import {
  AFTER_WAKE,
  activeLayer,
  clearLayer,
  current,
  idleDelay,
  idleDuration,
  dayPeriod,
  nightAwakeMs,
  sleepHours,
  NIGHT_ALERT_MS,
  followUp,
  idleWeights,
  isAsleep,
  pickIdle,
  pickWeighted,
  prune,
  restingState,
  sleepAfterMs,
  setLayer,
  speakingMs,
  type Layer,
  type Model,
  type Persona,
} from "./machine";

type Bubble =
  | { kind: "say"; text: string; markdown?: boolean; until?: number; reply?: boolean }
  | { kind: "onboard" }
  | { kind: "update"; text: string };

/** Sprite height while Hina perches on the chat box. */
const PERCH = 200;
/** How far her feet overlap the box's top edge. */
const PERCH_OVERLAP = 34;
/** States that still show while she perches on the chat box. */
const CHAT_REACTIONS = new Set(["petting", "tickled", "alarm", "reminder_water", "reminder_stretch", "event"]);
/** Grace period before an unfocused, unpinned chat box minimizes. */
const BLUR_CLOSE_MS = 350;

const DOUBLE_CLICK_MS = 280;
/** The quick menu and an empty quick note close after this long. */
const AUTO_CLOSE_MS = 3000;
/** What Hina calls the user until a name or form of address is set (same as chat.rs default_address). */
const DEFAULT_USER: Record<string, string> = { vi: "boss", en: "boss", ja: "ご主人様", zh: "老板" };
const SPEED: Record<string, number> = { friendly: 1, tsundere: 0.9, sloth: 1.6 };

function rectsOf(selector: string): number[][] {
  const W = window.innerWidth;
  const H = window.innerHeight;
  const out: number[][] = [];
  document.querySelectorAll(selector).forEach((el) => {
    const r = el.getBoundingClientRect();
    const x0 = Math.max(0, r.left);
    const y0 = Math.max(0, r.top);
    const x1 = Math.min(W, r.right);
    const y1 = Math.min(H, r.bottom);
    if (x1 > x0 && y1 > y0) out.push([x0, y0, x1 - x0, y1 - y0].map((v) => Math.round(v)));
  });
  return out;
}

export default function PetApp() {
  const settings = useSettings();
  const [skin, setSkin] = useState<LoadedSkin | null>(null);
  const [skinError, setSkinError] = useState<string | null>(null);
  const [model, setModel] = useState<Model>({});
  const [now, setNow] = useState(() => Date.now());
  const [rhythm, setRhythm] = useState<Rhythm | null>(null);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [peeking, setPeeking] = useState(false);
  /** Cursor over the hide-mode icon (from the cursor poller; CSS :hover sticks on WebKitGTK). */
  const [iconHover, setIconHover] = useState(false);
  const [bubble, setBubble] = useState<Bubble | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [input, setInput] = useState<null | "chat" | "note">(null);
  const [draft, setDraft] = useState("");
  const [showHit, setShowHit] = useState(false);
  const [toolName, setToolName] = useState<string | null>(null);
  const [chatOpen, setChatOpenState] = useState(false);
  const chatOpenRef = useRef(false);
  chatOpenRef.current = chatOpen;
  const chatBusy = useRef(false);

  const lastInteraction = useRef(Date.now());
  const sleepAfter = useRef(sleepAfterMs(Math.random()));
  const nightAwake = useRef(nightAwakeMs(Math.random()));
  /** Idle action to start as soon as the current one ends (a nap after the beanbag, or what she
   * does after a reminder woke her). */
  const queuedIdle = useRef<string | undefined>(undefined);
  const lastIdle = useRef<string | undefined>(undefined);
  const nextIdleAt = useRef(Date.now() + idleDelay(Math.random()));
  const clickTimer = useRef<number | undefined>(undefined);
  const down = useRef<{ x: number; y: number; zone: Zone | null } | null>(null);
  // Mouse-wheel resizing: the size shown while the wheel turns, saved once it stops.
  const [liveSize, setLiveSize] = useState<number | null>(null);
  const liveSizeRef = useRef<number | null>(null);
  const wheelTarget = useRef<number | null>(null);
  const wheelBusy = useRef(false);
  const wheelTimer = useRef<number | undefined>(undefined);
  const prevPeriod = useRef<string | null>(null);
  const settingsRef = useRef<Settings | null>(null);
  settingsRef.current = settings;

  const lang = settings?.language ?? "en";
  const persona = (settings?.persona ?? "friendly") as Persona;
  const user = profile?.address || profile?.name || DEFAULT_USER[lang] || "";

  const say = useCallback(
    (key: string, vars: Record<string, string | number> = {}, ms = 6000) => {
      const s = settingsRef.current;
      const text = line(s?.language ?? "en", s?.persona ?? "friendly", key, { user, ...vars });
      setBubble({ kind: "say", text, until: ms > 0 ? Date.now() + ms : undefined });
      return text;
    },
    [user],
  );

  const layer = useCallback((l: Layer, state: string, ms?: number) => {
    setModel((m) => setLayer(m, l, state, Date.now(), ms));
  }, []);
  const unlayer = useCallback((l: Layer) => setModel((m) => clearLayer(m, l)), []);

  /** Any interaction: back to idle, and the countdown to her next nap starts again. */
  const touch = () => {
    lastInteraction.current = Date.now();
    sleepAfter.current = sleepAfterMs(Math.random());
    nightAwake.current = nightAwakeMs(Math.random());
    queuedIdle.current = undefined;
    nextIdleAt.current = Date.now() + idleDelay(Math.random(), settingsRef.current?.idleTiming);
    setModel((m) => clearLayer(m, "idleAction"));
  };

  // The saved size has arrived: stop overriding it.
  useEffect(() => {
    if (wheelTarget.current === null && !wheelBusy.current && liveSizeRef.current === settings?.size) {
      liveSizeRef.current = null;
      setLiveSize(null);
    }
  }, [settings?.size]);

  // ---------- boot ----------
  useEffect(() => {
    api.getRhythm().then((r) => {
      setRhythm(r);
      prevPeriod.current = r.period;
    });
    api.isPeeking().then(setPeeking);
    api.getProfile().then(setProfile);
    api.isChatOpen().then(setChatOpenState);
  }, []);

  // ---------- chat box mode ----------
  const openChat = useCallback(() => {
    setMenuOpen(false);
    setInput(null);
    setBubble((b) => (b?.kind === "onboard" ? b : null));
    if (!chatOpenRef.current) void api.setChatOpen(true);
  }, []);
  const closeChat = useCallback(() => void api.setChatOpen(false), []);
  useEvent<boolean>("pet://chat-open", (open) => {
    setChatOpenState(open);
    touch();
    if (open) {
      setMenuOpen(false);
      setInput(null);
    }
  });
  // Auto-minimize back to the pet when another window takes focus, unless pinned
  // or Hina is waiting for an answer (permission / delete confirmation).
  useEffect(() => {
    let timer: number | undefined;
    const un = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      window.clearTimeout(timer);
      if (focused) return;
      timer = window.setTimeout(() => {
        if (chatOpenRef.current && !settingsRef.current?.chatPinned && !chatBusy.current) void api.setChatOpen(false);
      }, BLUR_CLOSE_MS);
    });
    return () => {
      window.clearTimeout(timer);
      void un.then((f) => f());
    };
  }, []);
  const onBusyChange = useCallback((busy: boolean) => {
    chatBusy.current = busy;
  }, []);

  const skinId = settings?.skin;
  useEffect(() => {
    if (!skinId) return;
    loadSkin(skinId).then(
      (s) => {
        setSkin(s);
        setSkinError(null);
      },
      (e) => (skinId !== "maid" ? loadSkin("maid").then(setSkin) : setSkinError(errorText(e))),
    );
  }, [skinId]);

  // First run after an update (Hina restarted herself): say which version she is now.
  const updateChecked = useRef(false);
  useEffect(() => {
    if (updateChecked.current || !settings) return;
    updateChecked.current = true;
    void Promise.all([api.updateJustUpdated(), getVersion()]).then(([from, version]) => {
      if (from) window.setTimeout(() => say("updated", { version }, 10_000), 4_000);
    });
  }, [settings, say]);

  // First greeting or onboarding, once profile + settings are known.
  const greeted = useRef(false);
  useEffect(() => {
    if (greeted.current || !profile || !settings) return;
    greeted.current = true;
    if (!profile.name) setBubble({ kind: "onboard" });
    else say("greet", {}, 6000);
  }, [profile, settings, say]);

  const periodAt = (n: number) => dayPeriod(new Date(n), sleepHours(settings?.sleepStart, settings?.sleepEnd));

  /** Idle, or asleep / nodding off when left alone long enough (see restingState for the hours).
   * The chat box keeps her awake. */
  const restingAt = (n: number) =>
    chatOpen ? "idle" : restingState(n - lastInteraction.current, periodAt(n), sleepAfter.current, nightAwake.current);

  // ---------- clock: expiries + idle actions ----------
  useEffect(() => {
    const id = window.setInterval(() => {
      const n = Date.now();
      setNow(n);
      setModel((m) => prune(m, n));
      setBubble((b) => (b?.kind === "say" && b.until && b.until < n ? null : b));
    }, 400);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    const n = now;
    if (n < nextIdleAt.current || peeking || bubble || input || menuOpen || chatOpen) return;
    if (activeLayer(model, n) || restingAt(n) !== "idle") return;
    const period = periodAt(n);
    const timing = settings?.idleTiming;
    const s = queuedIdle.current ?? pickIdle(idleWeights(persona, period), lastIdle.current, Math.random());
    queuedIdle.current = undefined;
    if (s === "idle") {
      nextIdleAt.current = n + idleDelay(Math.random(), timing);
      return;
    }
    lastIdle.current = s;
    const ms = idleDuration(s, Math.random(), timing);
    layer("idleAction", s, ms);
    // After the beanbag she may fall asleep right away; otherwise rest before the next activity.
    queuedIdle.current = followUp(s, period, Math.random());
    nextIdleAt.current = n + ms + (queuedIdle.current ? 0 : idleDelay(Math.random(), timing));
  }, [now, model, peeking, bubble, input, menuOpen, chatOpen, persona, layer, settings?.idleTiming]);

  // ---------- click-through regions ----------
  useEffect(() => {
    let last = "";
    const id = window.setInterval(() => {
      const rects = rectsOf("[data-hit]");
      const key = JSON.stringify(rects);
      if (key !== last) {
        last = key;
        void api.setHitRects(rects);
      }
    }, 150);
    return () => window.clearInterval(id);
  }, []);

  // ---------- backend events ----------
  /** Something to open once Hina is back from hiding (picked from the hide icon's menu). */
  const afterPeek = useRef<"note" | null>(null);
  useEvent<boolean>("pet://icon-hover", setIconHover);
  // The quick-note shortcut.
  useEvent("pet://note", () => openInput("note"));
  // A new version is out (checked in the background, told once per version).
  useEvent<UpdateInfo>("pet://update", (u) => {
    setBubble({ kind: "update", text: line(lang, persona, "updateAvailable", { user, version: u.version }) });
  });
  useEvent<boolean>("pet://peek", (on) => {
    setPeeking(on);
    setMenuOpen(false);
    setInput(null);
    if (!on) {
      touch();
      if (afterPeek.current === "note") openInput("note");
    }
    afterPeek.current = null;
  });

  // The quick menu and an empty quick note close by themselves after a few seconds.
  const [menuHover, setMenuHover] = useState(false);
  useEffect(() => {
    if (!menuOpen || menuHover) return;
    const id = window.setTimeout(() => setMenuOpen(false), AUTO_CLOSE_MS);
    return () => window.clearTimeout(id);
  }, [menuOpen, menuHover]);
  useEffect(() => {
    if (!menuOpen) setMenuHover(false);
  }, [menuOpen]);
  useEffect(() => {
    if (input !== "note" || draft.trim()) return;
    const id = window.setTimeout(() => setInput(null), AUTO_CLOSE_MS);
    return () => window.clearTimeout(id);
  }, [input, draft]);

  /** Outside sleep hours a reminder wakes her up for good: afterwards she stays idle or plays on
   * her phone, has a snack or juggles. At night and during the lunch nap she goes back to sleep. */
  const wakeForReminder = () => {
    const n = Date.now();
    const period = periodAt(n);
    // In her sleep hours: she comes up for it and goes back to sleep a minute later.
    if (period === "night" || period === "noon_nap") {
      lastInteraction.current = n;
      nightAwake.current = NIGHT_ALERT_MS;
    }
    const asleep = restingAt(n) !== "idle" || isAsleep(model.idleAction?.state ?? "");
    if (asleep && (period === "day" || period === "drowsy")) {
      lastInteraction.current = n;
      sleepAfter.current = sleepAfterMs(Math.random());
      unlayer("idleAction");
      queuedIdle.current = pickWeighted(AFTER_WAKE, Math.random());
      nextIdleAt.current = n + 20_000;
    }
  };

  useEvent<string>("pet://reminder", (kind) => {
    // Hiding: a system notification instead of a bubble.
    if (peeking) {
      void api.notifyUser(line(lang, persona, kind, { user }));
      return;
    }
    wakeForReminder();
    layer("reminder", `reminder_${kind}`, 20_000);
    say(kind, {}, 20_000);
  });

  // Chat history and memory passed 90% of the storage limit (checked once a day).
  useEvent<number>("pet://storage", (percent) => say("storageWarn", { percent }, 15_000));

  useEvent<Timer>("pet://alarm", (timer) => {
    wakeForReminder();
    layer("reaction", "alarm", 6_000);
    if (timer.started) say("timerDone", { label: countdownName(timer) }, 0);
    else say("alarm", { label: timer.label }, 0);
  });

  /** The morning greeting is on screen until then: the day's plan waits for it. */
  const morningUntil = useRef(0);
  const afterMorning = (f: () => void) => {
    const wait = morningUntil.current - Date.now();
    if (wait > 0) window.setTimeout(f, wait);
    else f();
  };
  // Good morning + encouragement, then the day's fun fact; good night in the evening.
  useEvent<TaskEvent>("pet://task", (e) => {
    if (e.kind !== "morning" && e.kind !== "night") return;
    const s = settingsRef.current;
    const lang = s?.language ?? "en";
    const speak = (key: string, vars: Record<string, string | number> = {}) => line(lang, s?.persona ?? "friendly", key, { user, ...vars });
    if (e.kind === "night") {
      // Praise for the day, a health tip, then rest: picked separately, so the message changes.
      const text = [speak("nightPraise"), speak("nightHealth"), speak("nightRest")].join(" ");
      setBubble({ kind: "say", text, until: Date.now() + 30_000 });
      void api.chatLogSaid(text, true);
      return;
    }
    const h = new Date().getHours();
    const hello = `${speak(h < 11 ? "morningHello" : h < 17 ? "afternoonHello" : "eveningHello")} ${speak("cheer")}`;
    morningUntil.current = Date.now() + 26_000;
    setBubble({ kind: "say", text: hello, until: Date.now() + 9_000 });
    void funFact(lang).then((fact) => {
      const factLine = fact ? speak("funFact", { fact }) : "";
      if (factLine) window.setTimeout(() => setBubble({ kind: "say", text: factLine, until: Date.now() + 17_000 }), 9_000);
      void api.chatLogSaid(factLine ? `${hello}\n\n${factLine}` : hello, true);
    });
  });

  // Task calendar: start time, time's up, morning agenda.
  useEvent<TaskEvent>("pet://task", (e) => {
    if (e.kind === "morning" || e.kind === "night") return;
    wakeForReminder();
    layer("reaction", "alarm", 6_000);
    if (e.kind === "start") say(e.minutes ? "taskStartFor" : "taskStart", { title: e.title, minutes: e.minutes ?? 0 }, 30_000);
    else if (e.kind === "due") say("taskDue", { title: e.title }, 0);
    else if (e.kind === "review") {
      // The evening review: a fixed message (no AI); the user answers in the chat.
      const key = e.open.length ? (e.overdue ? "reviewOverdue" : "review") : e.overdue ? "reviewOnlyOverdue" : "reviewAllDone";
      afterMorning(() => {
        const text = say(key, { count: e.open.length, list: e.open.join(" · "), done: e.done, overdue: e.overdue }, 30_000);
        void api.chatLogSaid(text, true);
      });
    } else if (e.kind === "agenda") {
      // The day's plan: a fixed message (no AI), also kept in the chat and sent as a notification.
      const list = e.titles.join(" · ");
      const key = e.titles.length ? (e.overdue ? "agendaOverdue" : "agenda") : e.overdue ? "agendaOnlyOverdue" : "agendaEmpty";
      afterMorning(() => {
        const text = say(key, { count: e.titles.length, list, overdue: e.overdue }, 30_000);
        void api.chatLogSaid(text, true);
      });
    }
  });

  useEvent<Rhythm>("pet://rhythm", (r) => {
    setRhythm(r);
    if (prevPeriod.current && prevPeriod.current !== r.period && r.period !== "active") {
      say(r.period, {}, 8000);
    }
    prevPeriod.current = r.period;
  });

  // Birthday / holiday: celebrate once per day.
  useEffect(() => {
    if (!rhythm?.event || !profile) return;
    const key = `hina.event.${new Date().toDateString()}.${rhythm.event}`;
    if (localStorage.getItem(key)) return;
    localStorage.setItem(key, "1");
    layer("mood", "event", 20_000);
    say(rhythm.event, {}, 15_000);
  }, [rhythm?.event, profile, layer, say]);

  useEvent<null>("chat://thinking", () => {
    setToolName(null);
    layer("thinking", "thinking");
  });
  useEvent<string>("chat://tool", (name) => {
    setToolName(name);
    layer("thinking", "working"); // carrying documents while tools run
  });
  useEvent<{ text: string }>("chat://reply", ({ text }) => {
    setToolName(null);
    setModel((m) => clearLayer(clearLayer(m, "thinking"), "mood"));
    layer("speaking", "speaking", speakingMs(text.length));
    // Chat minimized: show a preview bubble; clicking it opens the box.
    if (!chatOpenRef.current) setBubble({ kind: "say", text, markdown: true, reply: true, until: Date.now() + 60_000 });
  });
  useEvent<ChatError>("chat://error", (e) => {
    setToolName(null);
    unlayer("thinking");
    const key = { offline: "offline", config: "noProvider", auth: "authError", permission: "permission" }[
      e.kind as string
    ];
    if (e.kind === "offline") layer("mood", "offline");
    if (chatOpenRef.current) return; // the chat box shows it
    if (key) say(key, {}, 12_000);
    else setBubble({ kind: "say", text: e.message, until: Date.now() + 12_000 });
  });
  useEvent("files://plan", () => unlayer("thinking"));
  useEvent<Profile>("profile://changed", setProfile);

  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "enter") layer("typing", "typing", 10_000);
      else unlayer("typing");
    });
    return () => {
      void un.then((f) => f());
    };
  }, [layer, unlayer]);

  // ---------- pointer ----------
  // Hina moves the window herself (see window::drag_start) for smooth repeat drags.
  const dragging = useRef(false);
  const startDrag = useCallback(() => {
    dragging.current = true;
    void api.dragStart();
  }, []);
  const endDrag = useCallback(() => {
    if (!dragging.current) return;
    dragging.current = false;
    void api.dragEnd();
  }, []);
  useEffect(() => {
    window.addEventListener("pointerup", endDrag);
    window.addEventListener("blur", endDrag);
    return () => {
      window.removeEventListener("pointerup", endDrag);
      window.removeEventListener("blur", endDrag);
    };
  }, [endDrag]);
  const onZone = (zone: Zone | null) => {
    if (peeking) {
      // Double-click brings her back; a single click does nothing (easy to hit by accident).
      if (clickTimer.current) {
        window.clearTimeout(clickTimer.current);
        clickTimer.current = undefined;
        void api.setPeek(false);
      } else {
        clickTimer.current = window.setTimeout(() => (clickTimer.current = undefined), DOUBLE_CLICK_MS);
      }
      return;
    }
    if (clickTimer.current) {
      window.clearTimeout(clickTimer.current);
      clickTimer.current = undefined;
      if (chatOpenRef.current) {
        layer("reaction", "petting", 2000);
        return;
      }
      setMenuOpen(true);
      layer("reaction", "quick_menu", 1500);
      say("quickMenu", {}, 3000);
      return;
    }
    clickTimer.current = window.setTimeout(() => {
      clickTimer.current = undefined;
      if (!zone) return;
      const state = zone === "head" ? "petting" : "tickled";
      layer("reaction", state, 2600);
      say(state, {}, 3000);
    }, DOUBLE_CLICK_MS);
  };

  const onPointerDown = (e: React.PointerEvent) => {
    const el = e.target as HTMLElement;
    if (!el.closest(".pet-frame, .hide-icon")) return;
    touch(); // any button wakes her
    if (e.button === 1) {
      // Middle click: open / minimize the chat box.
      e.preventDefault();
      if (chatOpenRef.current) closeChat();
      else openChat();
      return;
    }
    if (e.button !== 0) return;
    el.setPointerCapture(e.pointerId);
    down.current = { x: e.clientX, y: e.clientY, zone: (el.dataset.zone as Zone) ?? null };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = down.current;
    if (d && Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) {
      down.current = null;
      startDrag(); // also the hide icon, which stays where it is dropped
    }
  };
  const onPointerUp = () => {
    endDrag();
    const d = down.current;
    down.current = null;
    if (d) onZone(d.zone);
  };

  const showSize = (n: number) => {
    liveSizeRef.current = n;
    setLiveSize(n);
  };
  // One window resize at a time, always towards the latest wheel target. Growing resizes
  // the window before Hina grows and shrinking after she shrinks, so she never gets cropped.
  const pumpWheel = async () => {
    if (wheelBusy.current) return;
    wheelBusy.current = true;
    try {
      for (;;) {
        const target = wheelTarget.current;
        const shown = liveSizeRef.current ?? settingsRef.current?.size;
        if (target === null || shown === undefined || target === shown) break;
        if (target > shown) {
          await api.previewPetSize(target);
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          showSize(target);
        } else {
          showSize(target);
          await new Promise((r) => requestAnimationFrame(r));
          await api.previewPetSize(target);
        }
      }
    } catch (err) {
      console.warn("resize failed", err);
    } finally {
      wheelBusy.current = false;
    }
  };

  const onWheel = (e: React.WheelEvent) => {
    if (!settings || peeking || chatOpen || !(e.target as HTMLElement).closest(".pet-frame")) return;
    touch();
    const base = wheelTarget.current ?? liveSizeRef.current ?? settings.size;
    const next = Math.round(Math.min(1000, Math.max(100, base * (e.deltaY < 0 ? 1.06 : 1 / 1.06))));
    wheelTarget.current = next;
    void pumpWheel();
    window.clearTimeout(wheelTimer.current);
    wheelTimer.current = window.setTimeout(() => {
      const size = wheelTarget.current;
      wheelTarget.current = null;
      if (size !== null) void api.setPetSize(size);
    }, 400);
  };

  const onContextMenu = async (e: React.MouseEvent) => {
    if ((e.target as HTMLElement).closest(".chat-box")) return; // native menu for copy/paste
    e.preventDefault();
    setMenuOpen(false);
    const menu = await Menu.new({
      items: peeking ? [
        { id: "show", text: t(lang, "menu.show"), action: () => void api.setPeek(false) },
        { id: "chat", text: t(lang, "quick.chat"), action: openChat },
        {
          id: "note",
          text: t(lang, "quick.note"),
          action: () => {
            afterPeek.current = "note";
            void api.setPeek(false);
          },
        },
        { id: "settings", text: t(lang, "menu.settings"), action: () => void api.openSettings() },
        { id: "close", text: t(lang, "menu.close"), action: () => void api.quit() },
      ] : [
        chatOpen
          ? { id: "chat", text: t(lang, "chat.minimize"), action: closeChat }
          : { id: "chat", text: t(lang, "quick.chat"), action: openChat },
        peeking
          ? { id: "show", text: t(lang, "menu.show"), action: () => void api.setPeek(false) }
          : { id: "hide", text: t(lang, "menu.hide"), action: () => void api.setPeek(true) },
        { id: "settings", text: t(lang, "menu.settings"), action: () => void api.openSettings() },
        { id: "close", text: t(lang, "menu.close"), action: () => void api.quit() },
      ],
    });
    await menu.popup();
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setInput(null);
        setMenuOpen(false);
      }
      if ((e.key === "h" || e.key === "H") && e.ctrlKey && e.shiftKey) setShowHit((v) => !v);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // ---------- quick actions & input ----------
  const openInput = (mode: "chat" | "note") => {
    setMenuOpen(false);
    if (mode === "chat") {
      openChat();
      return;
    }
    setDraft("");
    setInput(mode);
    if (bubble?.kind === "say" && !bubble.markdown) setBubble(null);
  };

  const submit = async () => {
    const text = draft.trim();
    if (!text) return;
    setDraft("");
    unlayer("typing");
    const note = input === "note" ? text : stripNotePrefix(text);
    setInput(null);
    if (note !== null) {
      try {
        const r = await api.quickNote(note);
        const said = r.remindAt ? say("noteSavedTime", { time: hhmm(r.remindAt) }, 6000) : say("noteSaved", {}, 4000);
        // The note is in the chat history: Hina's answer goes with it.
        void api.chatSay(said);
      } catch (e) {
        setBubble({ kind: "say", text: t(lang, "common.error", { msg: errorText(e) }), until: Date.now() + 8000 });
      }
      return;
    }
    setBubble(null);
    void api.chatSend(text);
  };

  if (skinError) return <div className="boot-error">{skinError}</div>;
  if (!settings || !skin) return null;

  const resting = restingAt(now);
  const base = current(model, now, resting);
  // On the chat box Hina lies on its top edge with her tablet; short reactions still play.
  const state = chatOpen && !CHAT_REACTIONS.has(base) ? "chat_perch" : base;
  const size = liveSize ?? settings.size;
  const H = window.innerHeight;
  const W = window.innerWidth;
  const spriteHalf = size * 0.27;
  const qx = (dx: number) => Math.min(W - 30, Math.max(30, W / 2 + dx));
  const quick = [
    { id: "chat", icon: "💬", label: t(lang, "quick.chat"), x: qx(-spriteHalf - 34), y: H - size * 0.78, run: () => openInput("chat") },
    { id: "note", icon: "📝", label: t(lang, "quick.note"), x: qx(spriteHalf + 34), y: H - size * 0.78, run: () => openInput("note") },
    { id: "hide", icon: "🙈", label: t(lang, "quick.hide"), x: qx(-spriteHalf - 40), y: H - size * 0.45, run: () => { setMenuOpen(false); void api.setPeek(true); } },
    { id: "settings", icon: "⚙️", label: t(lang, "quick.settings"), x: qx(spriteHalf + 40), y: H - size * 0.45, run: () => { setMenuOpen(false); void api.openSettings(); } },
  ];

  const showBubble = !peeking && !chatOpen && (bubble || input || toolName);

  return (
    <div
      className={`pet-root${peeking ? " peeking" : ""}${chatOpen ? " chat-mode" : ""}`}
      style={{ "--speed": SPEED[persona] ?? 1, "--perch-overlap": `${PERCH - PERCH_OVERLAP}px` } as CSSProperties}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={endDrag}
      onAuxClick={(e) => e.button === 1 && e.preventDefault()}
      onWheel={onWheel}
      onContextMenu={onContextMenu}
    >
      {peeking && (
        <button
          type="button"
          className={`hide-icon${iconHover ? " hover" : ""}`}
          data-hit
          title={t(lang, "menu.show")}
          style={{ "--hide-opacity": settings?.hideOpacity ?? 0.75 } as CSSProperties}
        >
          <img src={hideIcon} alt="" draggable={false} />
        </button>
      )}
      <ChatBox
        settings={settings}
        user={user}
        avatar={hideIcon}
        open={chatOpen}
        onClose={closeChat}
        onTyping={() => layer("typing", "typing", 1500)}
        onNeedsAttention={openChat}
        onBusyChange={onBusyChange}
        onDragStart={startDrag}
      />

      <div className="pet-stage" style={{ height: chatOpen ? PERCH : size }}>
        <PetSprite skin={skin} state={state} showHitboxes={showHit} />
      </div>

      {showBubble && (
        <div className="bubble-wrap" style={{ bottom: size - 6 }}>
          <div className="bubble" data-hit onPointerDown={(e) => e.stopPropagation()}>
            {bubble && bubble.kind !== "onboard" && (
              <button className="close" onClick={() => setBubble(null)} aria-label="close">
                ✕
              </button>
            )}
            {toolName && !bubble && <div className="meta">{t(lang, "chat.tool", { name: toolName })}</div>}
            {bubble?.kind === "say" &&
              (bubble.reply ? (
                <div className="reply-preview" onClick={openChat} title={t(lang, "chat.openFull")}>
                  <Markdown text={bubble.text} />
                </div>
              ) : bubble.markdown ? (
                <Markdown text={bubble.text} />
              ) : (
                <div>{bubble.text}</div>
              ))}
            {bubble?.kind === "update" && (
              <>
                <div>{bubble.text}</div>
                <div className="row">
                  <button
                    className="btn primary"
                    onClick={() => {
                      setBubble(null);
                      void api.openSettings("general");
                    }}
                  >
                    {t(lang, "update.view")}
                  </button>
                  <button className="btn" onClick={() => setBubble(null)}>
                    {t(lang, "update.later")}
                  </button>
                </div>
              </>
            )}
            {bubble?.kind === "onboard" && (
              <Onboarding
                lang={lang}
                persona={persona}
                onTyping={() => layer("typing", "typing", 1500)}
                onDone={(p) => {
                  setProfile(p);
                  say("onboardDone", { user: p.address || p.name }, 6000);
                  layer("reaction", "petting", 2500);
                }}
              />
            )}
            {input && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void submit();
                }}
                style={{ marginTop: bubble ? 6 : 0 }}
              >
                <textarea
                  autoFocus
                  rows={2}
                  value={draft}
                  placeholder={t(lang, input === "note" ? "chat.notePlaceholder" : "chat.placeholder")}
                  onChange={(e) => {
                    setDraft(e.target.value);
                    layer("typing", "typing", 1500);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      void submit();
                    }
                  }}
                />
              </form>
            )}
          </div>
        </div>
      )}

      {menuOpen && !peeking && (
        <div className="quick-menu" onPointerEnter={() => setMenuHover(true)} onPointerLeave={() => setMenuHover(false)}>
          {quick.map((q, i) => (
            <button
              key={q.id}
              data-hit
              title={q.label}
              style={{ left: q.x, top: q.y, animationDelay: `${i * 40}ms` }}
              onPointerDown={(e) => e.stopPropagation()}
              onClick={q.run}
            >
              {q.icon}
              <span>{q.label}</span>
            </button>
          ))}
        </div>
      )}

      {showHit && <div className="dev-label">{state}</div>}
    </div>
  );
}
