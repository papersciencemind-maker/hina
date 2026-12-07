import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { HitboxSet, LoadedSkin, SkinSummary, StateDef } from "./types";

export const listSkins = () => invoke<SkinSummary[]>("list_skins");
export const loadSkin = (id: string) => invoke<LoadedSkin>("load_skin", { id });

/** First state in the chain that the skin has images for, else the skin's fallback. */
export function resolveChain(skin: LoadedSkin, chain: string[]): { name: string; def: StateDef } {
  for (const name of chain) {
    const s = skin.manifest.states[name];
    if (s && s.images.length > 0) return { name, def: s };
  }
  const name = skin.manifest.fallback;
  return { name, def: skin.manifest.states[name] };
}

export function pickImage(def: StateDef, previous?: string): string {
  if (def.images.length === 1) return def.images[0];
  const pool = def.images.filter((i) => i !== previous);
  return pool[Math.floor(Math.random() * pool.length)];
}

export function imageUrl(skin: LoadedSkin, image: string): string {
  return convertFileSrc(`${skin.dir}/${image}`);
}

export function hitboxesFor(skin: LoadedSkin, image: string): HitboxSet {
  return skin.manifest.hitboxes.perImage[image] ?? skin.manifest.hitboxes.default;
}

/** A still image for places that can't animate (avatars, thumbnails). */
export function stillImage(skin: LoadedSkin, image: string): string {
  return skin.manifest.animations?.[image]?.frames[0] ?? image;
}
