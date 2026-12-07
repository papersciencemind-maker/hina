/** UI strings and persona lines for vi / en / ja / zh. Missing keys fall back to English. */
type Dict = Record<string, string>;
type Lines = Record<string, Record<string, string[]>>;

const files = import.meta.glob<{ default: Dict | Lines }>("./locales/*.json", { eager: true });

function pick<T>(prefix: string, lang: string): T | undefined {
  return files[`./locales/${prefix}.${lang}.json`]?.default as T | undefined;
}

export type Lang = "vi" | "en" | "ja" | "zh";
export const LANGS: { id: Lang; label: string }[] = [
  { id: "en", label: "English" },
  { id: "vi", label: "Tiếng Việt" },
  { id: "ja", label: "日本語" },
  { id: "zh", label: "中文" },
];

/** BCP 47 locale for dates and times in a UI language. */
export function localeOf(lang: string): string {
  return { vi: "vi-VN", en: "en-US", ja: "ja-JP", zh: "zh-CN" }[lang] ?? "en-US";
}

export function fill(s: string, vars: Record<string, string | number> = {}): string {
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
}

export function t(lang: string, key: string, vars?: Record<string, string | number>): string {
  const s = pick<Dict>("ui", lang)?.[key] ?? pick<Dict>("ui", "en")?.[key] ?? key;
  return fill(s, vars);
}

/** A random variant of a persona line. */
export function line(lang: string, persona: string, key: string, vars?: Record<string, string | number>): string {
  const variants =
    pick<Lines>("lines", lang)?.[persona]?.[key] ??
    pick<Lines>("lines", lang)?.friendly?.[key] ??
    pick<Lines>("lines", "en")?.[persona]?.[key] ??
    pick<Lines>("lines", "en")?.friendly?.[key] ??
    [key];
  return fill(variants[Math.floor(Math.random() * variants.length)], vars);
}
