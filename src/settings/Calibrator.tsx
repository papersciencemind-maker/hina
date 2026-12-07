import { useEffect, useRef, useState } from "react";
import { errorText } from "../api";
import { hitboxesFor, imageUrl, loadSkin, stillImage } from "../skin/skin";
import type { LoadedSkin, Rect } from "../skin/types";

type Zone = "head" | "body";
const r4 = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 10000) / 10000;

/** Dev-only tool: draw head/body boxes on each skin image and save them to skin.json. */
export function Calibrator({ skinId, L, report }: { skinId: string; L: (k: string) => string; report: (m: string) => void }) {
  const [skin, setSkin] = useState<LoadedSkin | null>(null);
  const [image, setImage] = useState<string>("");
  const [zone, setZone] = useState<Zone>("head");
  const [boxes, setBoxes] = useState<Record<Zone, Rect> | null>(null);
  const [drag, setDrag] = useState<{ x: number; y: number } | null>(null);
  const imgRef = useRef<HTMLImageElement>(null);

  useEffect(() => {
    loadSkin(skinId).then((s) => {
      setSkin(s);
      const first = Object.values(s.manifest.states).flatMap((d) => d.images)[0];
      setImage(first);
    });
  }, [skinId]);
  useEffect(() => {
    if (skin && image) setBoxes({ ...hitboxesFor(skin, image) });
  }, [skin, image]);

  if (!skin || !boxes) return null;
  const images = [...new Set(Object.values(skin.manifest.states).flatMap((d) => d.images))];

  const pos = (e: React.PointerEvent) => {
    const r = imgRef.current!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  };

  return (
    <section>
      <p className="note">{(L as (k: string) => string)("calib.hint")}</p>
      <div className="row">
        <select value={image} onChange={(e) => setImage(e.target.value)}>
          {images.map((i) => (
            <option key={i}>{i}</option>
          ))}
        </select>
        {(["head", "body"] as const).map((z) => (
          <button key={z} className={`btn ${zone === z ? "primary" : ""}`} onClick={() => setZone(z)}>
            {L(`calib.${z}`)}
          </button>
        ))}
        <button
          className="btn primary"
          onClick={async () => {
            try {
              const { invoke } = await import("@tauri-apps/api/core");
              await invoke("save_hitbox", { skinId, image, head: boxes.head, body: boxes.body });
              const s = await loadSkin(skinId);
              setSkin(s);
              report(L("common.saved"));
            } catch (e) {
              report(errorText(e));
            }
          }}
        >
          {L("calib.save")}
        </button>
      </div>
      <div className="calib">
        <div
          className="calib-stage"
          onPointerDown={(e) => {
            (e.target as HTMLElement).setPointerCapture(e.pointerId);
            setDrag(pos(e));
          }}
          onPointerMove={(e) => {
            if (!drag) return;
            const p = pos(e);
            const rect: Rect = [r4(Math.min(drag.x, p.x)), r4(Math.min(drag.y, p.y)), r4(Math.abs(p.x - drag.x)), r4(Math.abs(p.y - drag.y))];
            setBoxes((b) => (b ? { ...b, [zone]: rect } : b));
          }}
          onPointerUp={() => setDrag(null)}
        >
          <img ref={imgRef} src={imageUrl(skin, stillImage(skin, image))} draggable={false} />
          {(["head", "body"] as const).map((z) => {
            const [x, y, w, h] = boxes[z];
            return (
              <div
                key={z}
                className={`calib-box ${z}`}
                style={{ left: `${x * 100}%`, top: `${y * 100}%`, width: `${w * 100}%`, height: `${h * 100}%` }}
              />
            );
          })}
        </div>
        <pre>{JSON.stringify(boxes, null, 1)}</pre>
      </div>
    </section>
  );
}
