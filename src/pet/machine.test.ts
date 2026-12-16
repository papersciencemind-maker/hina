import { describe, expect, it } from "vitest";
import {
  IDLE_WEIGHTS,
  clearLayer,
  current,
  pickWeighted,
  prune,
  restingState,
  isNight,
  dayPeriod,
  nightAwakeMs,
  sleepHours,
  followUp,
  idleWeights,
  isAsleep,
  sleepAfterMs,
  setLayer,
  skinChain,
  speakingMs,
  idleDelay,
  idleDuration,
  pickIdle,
} from "./machine";

describe("idle timing", () => {
  it("uses the per-activity range in seconds", () => {
    const t = { gap: [60, 120] as [number, number], idle_doze: [600, 900] as [number, number] };
    expect(idleDuration("idle_doze", 0, t)).toBe(600_000);
    expect(idleDuration("idle_doze", 1, t)).toBe(900_000);
    expect(idleDelay(0.5, t)).toBe(90_000);
  });
  it("falls back to defaults", () => {
    expect(idleDuration("idle_play", 0.3)).toBe(10_000);
    expect(idleDuration("idle_snack", 0)).toBe(180_000);
    expect(idleDuration("unknown", 0)).toBe(10_000);
  });
});

describe("idle order", () => {
  it("never repeats the previous activity", () => {
    const w: [string, number][] = [["a", 1], ["b", 1], ["c", 1]];
    for (let i = 0; i < 50; i++) expect(pickIdle(w, "b", i / 50)).not.toBe("b");
    expect(pickIdle([["a", 1]], "a", 0.5)).toBe("a");
  });
});

describe("state machine", () => {
  it("higher priority overlay wins and expires", () => {
    let m = setLayer({}, "reaction", "petting", 0, 2000);
    m = setLayer(m, "thinking", "thinking", 0);
    expect(current(m, 100, "idle")).toBe("thinking");
    m = clearLayer(m, "thinking");
    expect(current(m, 100, "idle")).toBe("petting");
    expect(current(m, 2500, "idle")).toBe("idle");
    expect(prune(m, 2500)).toEqual({});
  });

  it("reminder beats speaking", () => {
    let m = setLayer({}, "speaking", "speaking", 0, 5000);
    m = setLayer(m, "reminder", "reminder_water", 0, 5000);
    expect(current(m, 1, "idle")).toBe("reminder_water");
  });

  it("resting state follows the part of the day", () => {
    const min = 60_000;
    // Daytime: idle until left alone for the nap threshold (10–15 min), then asleep.
    expect(restingState(9 * min, "day", 12 * min)).toBe("idle");
    expect(restingState(12 * min, "day", 12 * min)).toBe("sleeping");
    // Lunch nap: back to sleep a minute after an interaction.
    expect(restingState(30_000, "noon_nap", 12 * min)).toBe("idle");
    expect(restingState(min, "noon_nap", 12 * min)).toBe("sleeping");
    // Night: woken she is sleepy for 1–3 minutes (1 after a timer or task).
    expect(restingState(min, "night", 12 * min, 2 * min)).toBe("sleepy");
    expect(restingState(2 * min, "night", 12 * min, 2 * min)).toBe("sleeping");
    expect(restingState(min, "night", 12 * min)).toBe("sleeping");
    expect(nightAwakeMs(0)).toBe(min);
    expect(nightAwakeMs(1)).toBe(3 * min);
    // Drowsy: nods off after 3 minutes alone.
    expect(restingState(2 * min, "drowsy", 12 * min)).toBe("idle");
    expect(restingState(3 * min, "drowsy", 12 * min)).toBe("idle_doze");
    expect(sleepAfterMs(0)).toBe(10 * min);
    expect(sleepAfterMs(1)).toBe(15 * min);
  });

  it("parts of the day", () => {
    const at = (h: number, m: number) => dayPeriod(new Date(2026, 11, 3, h, m));
    expect(at(21, 14)).toBe("day");
    expect(at(21, 15)).toBe("drowsy");
    expect(at(22, 14)).toBe("drowsy");
    expect(at(22, 15)).toBe("night");
    expect(at(3, 0)).toBe("night");
    expect(at(4, 59)).toBe("night");
    expect(at(5, 0)).toBe("drowsy");
    expect(at(7, 29)).toBe("drowsy");
    expect(at(7, 30)).toBe("day");
    expect(at(11, 44)).toBe("day");
    expect(at(11, 45)).toBe("noon_nap");
    expect(at(12, 59)).toBe("noon_nap");
    expect(at(13, 0)).toBe("day");
    expect(isNight(new Date(2026, 11, 3, 23, 0))).toBe(true);
    expect(isNight(new Date(2026, 11, 3, 6, 0))).toBe(false);
    // Custom hours, also not crossing midnight.
    const late = sleepHours("01:00", "09:00");
    expect(dayPeriod(new Date(2026, 11, 3, 23, 0), late)).toBe("day");
    expect(dayPeriod(new Date(2026, 11, 3, 0, 30), late)).toBe("drowsy");
    expect(dayPeriod(new Date(2026, 11, 3, 8, 0), late)).toBe("night");
  });

  it("beanbag break, then maybe a nap", () => {
    for (const p of Object.values(IDLE_WEIGHTS)) expect(p.some(([s]) => s === "idle_beanbag")).toBe(true);
    expect(followUp("idle_beanbag", "day", 0.2)).toBe("idle_nap");
    expect(followUp("idle_beanbag", "drowsy", 0.2)).toBe("idle_doze");
    expect(followUp("idle_beanbag", "day", 0.8)).toBeUndefined();
    expect(followUp("idle_snack", "day", 0)).toBeUndefined();
    expect(skinChain("idle_beanbag")).toEqual(["idle_beanbag", "idle_phone"]);
    expect(skinChain("idle_nap")[0]).toBe("sleeping");
    expect(isAsleep("idle_nap") && isAsleep("idle_doze") && !isAsleep("idle_beanbag")).toBe(true);
  });

  it("nods off as an idle action only while drowsy", () => {
    expect(idleWeights("friendly", "day").some(([s]) => s === "idle_doze")).toBe(false);
    expect(idleWeights("friendly", "drowsy").some(([s]) => s === "idle_doze")).toBe(true);
  });

  it("weighted pick is normalized and covers the range", () => {
    const w = IDLE_WEIGHTS.sloth;
    expect(pickWeighted(w, 0)).toBe("idle_exercise");
    expect(pickWeighted(w, 0.999)).toBe("idle_beanbag");
    const counts: Record<string, number> = {};
    for (let i = 0; i < 1000; i++) {
      const s = pickWeighted(w, i / 1000);
      counts[s] = (counts[s] ?? 0) + 1;
    }
    expect(counts.idle_snack).toBeGreaterThan(counts.idle_play);
    for (const p of Object.values(IDLE_WEIGHTS)) expect(p.some(([s]) => s === "idle_doze")).toBe(false);
  });

  it("skin chain always ends in an existing fallback", () => {
    expect(skinChain("reminder_stretch")).toEqual(["reminder_stretch", "petting"]);
    expect(skinChain("whatever").at(-1)).toBe("idle");
    expect(speakingMs(10)).toBe(2500);
    expect(speakingMs(10_000)).toBe(12_000);
  });
});
