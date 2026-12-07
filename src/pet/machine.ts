/**
 * Hina's state machine (spec §3, §4): pure functions, unit-tested.
 *
 * The visible state is the highest-priority active overlay, else the resting
 * state derived from time-of-day + persona.
 */

export type Persona = "friendly" | "tsundere" | "sloth";

export type Layer = "reminder" | "speaking" | "thinking" | "typing" | "reaction" | "mood" | "idleAction";
export const PRIORITY: Layer[] = ["reminder", "speaking", "thinking", "typing", "reaction", "mood", "idleAction"];

export interface Overlay {
  state: string;
  /** epoch ms; undefined = until cleared */
  until?: number;
}
export type Model = Partial<Record<Layer, Overlay>>;

export function setLayer(m: Model, layer: Layer, state: string, now: number, durationMs?: number): Model {
  return { ...m, [layer]: { state, until: durationMs === undefined ? undefined : now + durationMs } };
}

export function clearLayer(m: Model, layer: Layer): Model {
  if (!m[layer]) return m;
  const next = { ...m };
  delete next[layer];
  return next;
}

export function prune(m: Model, now: number): Model {
  let changed = false;
  const next: Model = {};
  for (const l of PRIORITY) {
    const o = m[l];
    if (o && (o.until === undefined || o.until > now)) next[l] = o;
    else if (o) changed = true;
  }
  return changed ? next : m;
}

export function activeLayer(m: Model, now: number): Layer | undefined {
  return PRIORITY.find((l) => {
    const o = m[l];
    return o && (o.until === undefined || o.until > now);
  });
}

export function current(m: Model, now: number, resting: string): string {
  const l = activeLayer(m, now);
  return l ? m[l]!.state : resting;
}

/** Sleep hours (local time): 22:30 – 05:00. */
export const NIGHT_START_MIN = 22 * 60 + 30;
export const NIGHT_END_MIN = 5 * 60;
/** Lunch nap: 11:45 – 13:00. */
export const NOON_NAP_START_MIN = 11 * 60 + 45;
export const NOON_NAP_END_MIN = 13 * 60;
/** Drowsy (she nods off): the hour before bed, 21:30 – 22:30, and early morning, 05:00 – 07:30. */
export const DROWSY_SPANS: [number, number][] = [
  [21 * 60 + 30, NIGHT_START_MIN],
  [NIGHT_END_MIN, 7 * 60 + 30],
];

/** Part of the day that decides how sleepy she is. */
export type DayPeriod = "night" | "noon_nap" | "drowsy" | "day";

const minuteOfDay = (d: Date) => d.getHours() * 60 + d.getMinutes();

export function dayPeriod(d: Date): DayPeriod {
  const m = minuteOfDay(d);
  if (m >= NIGHT_START_MIN || m < NIGHT_END_MIN) return "night";
  if (m >= NOON_NAP_START_MIN && m < NOON_NAP_END_MIN) return "noon_nap";
  if (DROWSY_SPANS.some(([a, b]) => m >= a && m < b)) return "drowsy";
  return "day";
}
export const isNight = (d: Date) => dayPeriod(d) === "night";

/** In the daytime she falls asleep after 10–15 minutes without any interaction. */
export const sleepAfterMs = (rand: number) => 600_000 + rand * 300_000;
/** During sleep hours (night, lunch nap) she goes back to sleep this soon after an interaction. */
export const NIGHT_AWAKE_MS = 60_000;
/** While drowsy she nods off after this long alone. */
export const DROWSY_AFTER_MS = 180_000;

/**
 * Resting state when no overlay is active:
 * - night and lunch nap: "sleeping" a minute after the last interaction;
 * - drowsy (late evening, early morning): "idle_doze" (nodding off) after 3 minutes alone;
 * - daytime: "sleeping" after `sleepAfter` ms alone.
 */
export function restingState(idleMs: number, period: DayPeriod, sleepAfter: number): string {
  switch (period) {
    case "night":
    case "noon_nap":
      return idleMs >= NIGHT_AWAKE_MS ? "sleeping" : "idle";
    case "drowsy":
      return idleMs >= DROWSY_AFTER_MS ? "idle_doze" : "idle";
    default:
      return idleMs >= sleepAfter ? "sleeping" : "idle";
  }
}

/** Idle-action weights (spec §4.2); normalized by pickWeighted. Sleep is not an idle action:
 * she only sleeps when left alone (see restingState). The beanbag is her break: now and then. */
export const IDLE_WEIGHTS: Record<Persona, [string, number][]> = {
  friendly: [
    ["idle_exercise", 20],
    ["idle_play", 20],
    ["idle_phone", 10],
    ["idle_daydream", 20],
    ["idle_snack", 20],
    ["idle_beanbag", 10],
  ],
  tsundere: [
    ["idle_exercise", 5],
    ["idle_play", 10],
    ["idle_phone", 30],
    ["idle_daydream", 20],
    ["idle_snack", 15],
    ["idle_pout", 15],
    ["idle_beanbag", 10],
  ],
  sloth: [
    ["idle_exercise", 1],
    ["idle_play", 5],
    ["idle_phone", 30],
    ["idle_daydream", 10],
    ["idle_snack", 30],
    ["idle_beanbag", 25],
  ],
};

/** Weights for this part of the day: while drowsy she often nods off. */
export function idleWeights(persona: Persona, period: DayPeriod): [string, number][] {
  const w = IDLE_WEIGHTS[persona];
  return period === "drowsy" ? [...w, ["idle_doze", 40]] : w;
}

/** Chance that a beanbag break ends in a nap. */
export const BEANBAG_NAP_CHANCE = 0.5;

/** What follows an idle action straight away, if anything: after the beanbag she may fall asleep
 * (a short nap in the daytime, nodding off while drowsy). */
export function followUp(state: string, period: DayPeriod, rand: number): string | undefined {
  if (state !== "idle_beanbag" || rand >= BEANBAG_NAP_CHANCE) return undefined;
  return period === "drowsy" ? "idle_doze" : "idle_nap";
}

/** Woken by a reminder in the daytime, she then stays idle or picks one of these. */
export const AFTER_WAKE: [string, number][] = [
  ["idle", 25],
  ["idle_phone", 25],
  ["idle_snack", 25],
  ["idle_exercise", 25],
];

/** Asleep or nodding off (resting or as an idle action). */
export const isAsleep = (state: string) => state === "sleeping" || state === "idle_doze" || state === "idle_nap";

export function pickWeighted(weights: [string, number][], rand: number): string {
  const total = weights.reduce((a, [, w]) => a + Math.max(0, w), 0);
  let r = rand * total;
  for (const [s, w] of weights) {
    r -= Math.max(0, w);
    if (r < 0) return s;
  }
  return weights[weights.length - 1][0];
}

/** Random next idle activity, never the same as the previous one (so the order feels random). */
export function pickIdle(weights: [string, number][], previous: string | undefined, rand: number): string {
  const others = weights.filter(([s, w]) => s !== previous && w > 0);
  return pickWeighted(others.length ? others : weights, rand);
}

/** Skin states to try, most specific first. Any skin always has its fallback (idle). */
export function skinChain(state: string): string[] {
  const map: Record<string, string[]> = {
    typing: ["listening", "idle"],
    speaking: ["speaking", "idle"],
    quick_menu: ["quick_menu", "tickled"],
    offline: ["offline", "pouting", "thinking"],
    working: ["working", "thinking"],
    idle_pout: ["pouting", "idle"],
    event: ["event", "petting"],
    idle_play: ["idle_play", "idle_exercise"],
    idle_daydream: ["idle_daydream", "thinking"],
    idle_doze: ["idle_doze", "sleeping"],
    idle_nap: ["sleeping", "idle_doze"],
    idle_beanbag: ["idle_beanbag", "idle_phone"],
    idle_read: ["idle_read", "idle_phone"],
    reminder_stretch: ["reminder_stretch", "petting"],
    reminder_water: ["reminder_water", "idle"],
    alarm: ["alarm", "tickled"],
  };
  return map[state] ?? [state, "idle"];
}

/** Motion/FX that depend on the app state rather than the skin image. */
export function overrides(state: string): { motion?: string; fx?: string } {
  switch (state) {
    case "typing":
      return { motion: "nod" };
    case "speaking":
      return { motion: "talk" };
    case "thinking":
      return { motion: "sway", fx: "dots" };
    case "working":
      return { fx: "dots" };
    case "offline":
      return { motion: "breathe-slow", fx: "offline" };
    case "event":
      return { motion: "hop", fx: "confetti" };
    case "quick_menu":
    case "alarm":
      return { motion: "hop" };
    case "idle_doze":
    case "idle_nap":
      return { fx: "zzz" };
    default:
      return {};
  }
}

/** Seconds [min, max] per idle activity, plus "gap" = rest between activities (Settings → Routine). */
export type IdleTiming = Record<string, [number, number]>;
/** Same defaults as the backend (settings.rs IDLE_TIMING_DEFAULTS). */
export const IDLE_TIMING_DEFAULTS: IdleTiming = {
  gap: [60, 180],
  idle_play: [10, 10],
  idle_exercise: [10, 20],
  idle_daydream: [10, 20],
  idle_pout: [10, 20],
  idle_snack: [180, 180],
  idle_phone: [60, 180],
  idle_beanbag: [120, 300],
  idle_nap: [300, 900],
  idle_doze: [600, 900],
};

function spanMs(timing: IdleTiming | undefined, key: string, rand: number): number {
  const [lo, hi] = timing?.[key] ?? IDLE_TIMING_DEFAULTS[key] ?? [10, 20];
  return (lo + rand * Math.max(0, hi - lo)) * 1000;
}
/** Rest before the next idle action (measured from the end of the previous one). */
export const idleDelay = (rand: number, timing?: IdleTiming) => spanMs(timing, "gap", rand);
/** How long an idle action lasts, e.g. playing 10 s, a snack 3 min, a beanbag break 2–5 min. */
export const idleDuration = (state: string, rand: number, timing?: IdleTiming) => spanMs(timing, state, rand);
/** Time Hina keeps "speaking" for a reply of n characters. */
export const speakingMs = (n: number) => Math.min(12_000, Math.max(2_500, n * 45));
