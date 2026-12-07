/** Mirrors `src-tauri/src/skins.rs`. Rects are [x, y, w, h] as 0..1 fractions of the image. */
export type Rect = [number, number, number, number];

export interface HitboxSet {
  head: Rect;
  body: Rect;
}

export interface StateDef {
  images: string[];
  motion?: string;
  fx?: string;
}

export interface SkinManifest {
  id: string;
  name: string;
  persona: string;
  baseHeight: number;
  anchor: { x: number; y: number };
  states: Record<string, StateDef>;
  hitboxes: { default: HitboxSet; perImage: Record<string, HitboxSet> };
  fallback: string;
  /** Display height relative to a standing pose (default 1). */
  scales?: Record<string, number>;
  /** Frame animations, listed in states by key like an image. */
  animations?: Record<string, Animation>;
}

export interface Animation {
  frames: string[];
  fps: number;
  mode: "loop" | "pingpong" | "once";
}

export interface LoadedSkin {
  dir: string;
  manifest: SkinManifest;
}

export interface SkinSummary {
  id: string;
  name: string;
  persona: string;
}
