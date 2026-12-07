import { useEffect } from "react";
import { api } from "./api";

/** Must match ZOOM_MIN / ZOOM_MAX in src-tauri/src/settings.rs. */
export const ZOOM_MIN = 0.8;
export const ZOOM_MAX = 1.6;

/** One 10% step up (+1) or down (-1), clamped and rounded. */
export function stepZoom(zoom: number, dir: 1 | -1): number {
  const next = Math.round((zoom + dir * 0.1) * 10) / 10;
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, next));
}

/** Ctrl + / Ctrl − / Ctrl 0 change the text size, like a browser. */
export function useZoomKeys(zoom: number | undefined) {
  useEffect(() => {
    if (zoom === undefined) return;
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      let next: number | null = null;
      if (e.key === "+" || e.key === "=") next = stepZoom(zoom, 1);
      else if (e.key === "-" || e.key === "_") next = stepZoom(zoom, -1);
      else if (e.key === "0") next = 1;
      if (next === null) return;
      e.preventDefault();
      if (next !== zoom) void api.updateSettings({ uiZoom: next });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [zoom]);
}
