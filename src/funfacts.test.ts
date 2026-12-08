import { describe, expect, it } from "vitest";
import en from "./locales/funfacts.en.json";
import vi from "./locales/funfacts.vi.json";
import ja from "./locales/funfacts.ja.json";
import zh from "./locales/funfacts.zh.json";
import { dayNumber, funFact } from "./funfacts";

describe("fun facts", () => {
  it("has three years of facts, the same count in each language, no repeats", () => {
    expect(en.length).toBe(1095);
    for (const list of [vi, ja, zh]) expect(list.length).toBe(en.length);
    for (const list of [en, vi, ja, zh]) {
      expect(new Set(list).size).toBe(list.length);
      for (const f of list) expect(f.trim().length).toBeGreaterThan(3);
    }
  });

  it("gives one fact per day and moves on the next day", async () => {
    const a = await funFact("vi", new Date(2026, 4, 3, 7, 0));
    expect(await funFact("vi", new Date(2026, 4, 3, 23, 59))).toBe(a);
    expect(await funFact("vi", new Date(2026, 4, 4, 0, 1))).not.toBe(a);
    expect(dayNumber(new Date(2026, 0, 1))).toBe(0);
    expect(dayNumber(new Date(2029, 0, 1))).toBe(1096);
  });

  it("falls back to English for languages without a list", async () => {
    const d = new Date(2026, 6, 1);
    expect(await funFact("fr", d)).toBe(await funFact("en", d));
    expect(ja).toContain(await funFact("ja", d));
    expect(zh.indexOf((await funFact("zh", d))!)).toBe(en.indexOf((await funFact("en", d))!));
  });
});
