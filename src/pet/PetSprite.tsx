import { useEffect, useRef, useState, type CSSProperties } from "react";
import type { Animation, LoadedSkin, Rect } from "../skin/types";
import { hitboxesFor, imageUrl, pickImage, resolveChain, stillImage } from "../skin/skin";
import { overrides, skinChain } from "./machine";
import "./pet.css";

export type Zone = "head" | "body";

interface Props {
  skin: LoadedSkin;
  /** App-level state, e.g. "speaking", "reminder_water". */
  state: string;
  showHitboxes: boolean;
}

const rectStyle = ([x, y, w, h]: Rect): CSSProperties => ({
  left: `${x * 100}%`,
  top: `${y * 100}%`,
  width: `${w * 100}%`,
  height: `${h * 100}%`,
});

/** Image for the current state + CSS motion + FX + hitbox zones (data-zone). Pointer logic lives in PetApp. */
export function PetSprite({ skin, state, showHitboxes }: Props) {
  const { name, def } = resolveChain(skin, skinChain(state));
  const key = `${state}:${name}`;
  const [pick, setPick] = useState(() => ({ key, image: pickImage(def) }));
  if (pick.key !== key) setPick({ key, image: pickImage(def, pick.image) });
  const image = pick.key === key ? pick.image : def.images[0];

  const ov = overrides(state);
  const anim = skin.manifest.animations?.[image];
  // Frame animations carry their own movement; only keep short CSS reactions.
  const motion = anim ? (ov.motion === "hop" ? "hop" : "none") : (ov.motion ?? def.motion ?? "none");
  const fx = ov.fx ?? def.fx;
  const boxes = hitboxesFor(skin, image);
  const scale = (img: string) => skin.manifest.scales?.[img] ?? 1;

  // Pose changes cross-fade: the old pose lingers as a fading "ghost" while the new one fades in.
  const [shown, setShown] = useState(image);
  const [ghost, setGhost] = useState<{ image: string; n: number } | null>(null);
  const ghostCount = useRef(0);
  if (shown !== image) {
    setShown(image);
    setGhost({ image: shown, n: ++ghostCount.current });
  }
  useEffect(() => {
    if (!ghost) return;
    const id = window.setTimeout(() => setGhost((g) => (g?.n === ghost.n ? null : g)), FADE_MS);
    return () => window.clearTimeout(id);
  }, [ghost]);

  return (
    <>
    {ghost && (
      <img
        key={ghost.n}
        className="pet-ghost"
        src={imageUrl(skin, stillImage(skin, ghost.image))}
        style={{ height: `${scale(ghost.image) * 100}%` }}
        alt=""
        draggable={false}
      />
    )}
    <div className={`pet-frame motion-${motion}`} style={{ height: `${scale(image) * 100}%` }} data-hit>
      {anim ? (
        <AnimImage key={image} skin={skin} anim={anim} fadeIn={ghost !== null} />
      ) : (
        <img key={image} className={`pet-img${ghost ? " pose-in" : ""}`} src={imageUrl(skin, image)} alt="Hina" draggable={false} />
      )}
      {(["head", "body"] as const).map((zone) => (
        <div
          key={zone}
          data-zone={zone}
          className={`hitbox hitbox-${zone}${showHitboxes ? " visible" : ""}`}
          style={rectStyle(boxes[zone])}
        />
      ))}
      {fx && <div className={`fx fx-${fx}`} aria-hidden />}
    </div>
    </>
  );
}

/** Length of the cross-fade between poses (keep in step with pet.css). */
const FADE_MS = 180;

/** Plays frame animations: frames are preloaded, then swapped on a timer. */
function AnimImage({ skin, anim, fadeIn }: { skin: LoadedSkin; anim: Animation; fadeIn: boolean }) {
  const urls = anim.frames.map((f) => imageUrl(skin, f));
  const [frame, setFrame] = useState(0);
  const [ready, setReady] = useState(false);
  const key = anim.frames[0];

  useEffect(() => {
    let alive = true;
    setReady(false);
    setFrame(0);
    Promise.all(
      urls.map((u) => {
        const img = new Image();
        img.src = u;
        return img.decode().catch(() => undefined);
      }),
    ).then(() => alive && setReady(true));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  useEffect(() => {
    if (!ready || anim.frames.length < 2) return;
    const n = anim.frames.length;
    const cycle = anim.mode === "pingpong" ? 2 * n - 2 : n;
    let tick = 0;
    const id = window.setInterval(() => {
      tick += 1;
      if (anim.mode === "once" && tick >= n) {
        window.clearInterval(id);
        return;
      }
      const t = tick % cycle;
      setFrame(t < n ? t : cycle - t);
    }, 1000 / anim.fps);
    return () => window.clearInterval(id);
  }, [ready, anim]);

  return <img className={`pet-img${fadeIn ? " pose-in" : ""}`} src={urls[frame]} alt="Hina" draggable={false} />;
}
