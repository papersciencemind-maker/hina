import { describe, expect, it } from "vitest";
import type { ProviderConfig, Task } from "../api";
import { dayKey, dayLabel } from "./ChatBox";
import { readyGroups } from "./ModelMenu";
import { monthGrid, msLeft, ymd } from "./TaskPanel";
import { countdownName, hms, parseLength } from "./TimerPanel";

const prov = (id: string, needsKey: boolean, models: string[]): ProviderConfig => ({
  id,
  kind: "openai",
  name: id,
  baseUrl: "",
  model: models[0] ?? "",
  needsKey,
  models,
});

describe("model menu", () => {
  const providers = [
    prov("deepseek", true, ["deepseek-chat", "deepseek-reasoner"]),
    prov("gemini", true, ["gemini-2.5-flash"]),
    prov("openai", true, []),
    prov("claude", true, ["claude-haiku-5-5"]),
    prov("ollama", false, ["llama3.2"]),
    prov("lmstudio", false, []),
  ];

  it("offers only providers with a key and a fetched model list", () => {
    const g = readyGroups(providers, { deepseek: true, gemini: true });
    expect(g.map((x) => x.id)).toEqual(["deepseek", "gemini", "ollama"]);
  });

  it("keeps the current model visible", () => {
    const g = readyGroups(providers, { deepseek: true }, "claude", "claude-haiku-5-5");
    expect(g[0]).toEqual({ id: "claude", name: "claude", models: ["claude-haiku-5-5"] });
    const h = readyGroups(providers, { deepseek: true }, "deepseek", "deepseek-old");
    expect(h.find((x) => x.id === "deepseek")?.models[0]).toBe("deepseek-old");
  });
});

describe("task calendar", () => {
  it("formats local dates", () => {
    expect(ymd(new Date(2026, 0, 5))).toBe("2026-01-05");
  });

  it("month grid starts on Monday and covers the month", () => {
    const g = monthGrid(2026, 11); // December 2026 starts on a Tuesday
    expect(g).toHaveLength(42);
    expect(g[0].getDay()).toBe(1);
    expect(ymd(g[1])).toBe("2026-12-01");
  });

  it("countdown time left", () => {
    const base: Task = {
      id: "t",
      title: "x",
      date: "2026-12-06",
      time: null,
      minutes: 25,
      note: "",
      done: false,
      startedAt: "2026-12-06T10:00:00+07:00",
      announcedStart: true,
      announcedDue: false,
    };
    const start = new Date(base.startedAt!).getTime();
    expect(msLeft(base, start + 60_000)).toBe(24 * 60_000);
    expect(msLeft({ ...base, done: true }, start)).toBeNull();
    expect(msLeft({ ...base, startedAt: null }, start)).toBeNull();
  });
});

describe("countdowns", () => {
  it("parses lengths", () => {
    expect(parseLength("25")).toBe(1500);
    expect(parseLength("1:30")).toBe(90);
    expect(parseLength("1:05:00")).toBe(3900);
    expect(parseLength("0")).toBeNull();
    expect(parseLength("abc")).toBeNull();
    expect(parseLength("25:00:00:00")).toBeNull();
  });
  it("formats time left", () => {
    expect(hms(25 * 60_000)).toBe("25:00");
    expect(hms(42_000)).toBe("0:42");
    expect(hms(3_909_000)).toBe("1:05:09");
    expect(hms(-5)).toBe("0:00");
  });
  it("names a countdown by label or length", () => {
    const base = { id: "t", at: "2026-12-06T10:30:00Z", started: "2026-12-06T10:00:00Z", label: "", eventAt: null };
    expect(countdownName(base)).toBe("30 min");
    expect(countdownName({ ...base, label: "Tea" })).toBe("Tea");
  });
});

describe("chat history", () => {
  it("groups messages by local day", () => {
    const now = new Date(2026, 11, 6, 9, 0);
    expect(dayKey(new Date(2026, 11, 6, 23, 59).toISOString())).toBe("2026-12-06");
    expect(dayLabel(new Date(2026, 11, 6, 1, 0).toISOString(), "en", now)).toBe("Today");
    expect(dayLabel(new Date(2026, 11, 5, 22, 0).toISOString(), "vi", now)).toBe("Hôm qua");
    expect(dayLabel(new Date(2026, 11, 1, 8, 0).toISOString(), "en", now)).toBe("Tuesday, December 1");
    expect(dayLabel(new Date(2025, 0, 2).toISOString(), "en", now)).toContain("2025");
  });
});
