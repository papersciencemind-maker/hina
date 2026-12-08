/** One fun fact a day, in the morning greeting. The lists are loaded only when needed. */

const lists = import.meta.glob<{ default: string[] }>("./locales/funfacts.*.json");

/** Days since 1 Jan 2026 (local date): the same fact all day, a new one each day, and no repeat
 * until the whole list has been used (1 095 facts = 3 years). */
export function dayNumber(d: Date): number {
  return Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(2026, 0, 1)) / 86_400_000);
}

/** Today's fun fact in `lang` (English when there is no list for it). */
export async function funFact(lang: string, d = new Date()): Promise<string | null> {
  const load = lists[`./locales/funfacts.${lang}.json`] ?? lists["./locales/funfacts.en.json"];
  if (!load) return null;
  const facts = (await load()).default;
  if (!facts.length) return null;
  const n = dayNumber(d);
  return facts[((n % facts.length) + facts.length) % facts.length];
}
