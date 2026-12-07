#!/usr/bin/env python3
"""Hina skin pipeline: source art -> transparent, trimmed WebP + skin.json.

    npm run skins                       # build every skin in art/
    npm run skins -- --only maid        # one skin
    npm run skins -- --force            # re-render still images that already exist
    npm run skins -- --anim idle --force-anim   # rebuild one animation
    npm run skins -- --prune            # delete output files no longer used by the skin
    npm run skins -- --reset-hitboxes   # discard calibrated hitboxes

Each skin has its own source folder, art/<skin>/:
    config.json        name, persona, baseHeight, fallback, per-state motion/fx, animations
    poses.csv          rows of  file,state,variant[,scale][,keep]   (file relative to poses/)
    poses/             still pictures
    animations/<name>/ numbered frames (PNG/WebP) of one animation

Animations are listed in config.json under
"animations": { "<name>": {"src": "<folder in animations/>", "state": "..." or ["...", "..."],
"fps": 10, "mode": "loop|pingpong|once", "scale": 1.0, "autoLoop": true} }. Every frame gets the
same crop (union of all frames) so the character doesn't jump.

Outputs (what the app loads):
    skins/<skin>/<state>_<variant>.webp
    skins/<skin>/anim_<name>_<nnn>.webp
    skins/<skin>/skin.json   (hitboxes already in an existing skin.json are kept,
                              so calibration done in the app survives re-runs)

The source pictures have plain (white) backgrounds, so the background is removed
along the art's own outline: background = near-background pixels that the rembg
model also calls background, edge softness comes from the pixel colour
(so edges are identical frame to frame and don't shimmer), loose specks are
dropped, and the white fringe is un-mixed from the semi-transparent edge pixels.
Loops are trimmed to the best-matching frame pair so they don't jump.

Sources that are already transparent (cut out by hand: PNG/WebP with an alpha
channel) are used exactly as they are; only the cropping, loop trimming and
resizing still happen. Rows in poses.csv with `keep` in the last column were cleaned by hand and are
never re-rendered, even with --force.
"""
from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ART = ROOT / "art"  # source art, one folder per skin
OUT = ROOT / "skins"
MODEL = "isnet-anime"  # only guards white areas inside her; tested better than birefnet-general here (keeps the ahoge, 12x faster)
ANIM_HEIGHT = 640
ANIM_WORK_HEIGHT = 1280  # cut out at 2x the output size, shrink at the very end
SPECK = 0.004  # loose blobs smaller than this share of the figure are dropped
BG_TOL = 36  # how far (0-255, per channel) a pixel may be from the background colour and still be background
EDGE_FULL = 200  # colour distance at which an edge pixel is fully opaque


def read_poses(art_dir: Path) -> list[dict]:
    path = art_dir / "poses.csv"
    if not path.exists():
        return []
    lines = [l for l in path.read_text().splitlines() if l.strip() and not l.startswith("#")]
    return list(csv.DictReader(lines))


def background_colour(img: Image.Image) -> np.ndarray:
    """Median colour of the four 16px corners of the source image."""
    a = np.asarray(img.convert("RGB"), dtype=np.float32)
    k = 16
    corners = np.concatenate([a[:k, :k], a[:k, -k:], a[-k:, :k], a[-k:, -k:]]).reshape(-1, 3)
    return np.median(corners, axis=0)


def decontaminate(rgba: np.ndarray, bg: np.ndarray) -> np.ndarray:
    """Remove background colour bleeding into semi-transparent edge pixels."""
    out = rgba.astype(np.float32)
    alpha = out[..., 3:4] / 255.0
    edge = (alpha > 0.02) & (alpha < 0.98)
    safe = np.clip(alpha, 0.02, 1.0)
    fg = (out[..., :3] - (1.0 - safe) * bg) / safe
    out[..., :3] = np.where(edge, np.clip(fg, 0, 255), out[..., :3])
    out[..., 3] = np.where(out[..., 3] < 8, 0, out[..., 3])
    return out.astype(np.uint8)


def soft_alpha(img: Image.Image, session) -> np.ndarray:
    """Soft (0-255) matte. No post-processing: that step snaps edges to on/off and makes them jaggy."""
    from rembg import remove

    mask = remove(img, session=session, only_mask=True, post_process_mask=False)
    return np.asarray(mask.convert("L"), dtype=np.float32)


def drop_specks(alpha: np.ndarray) -> np.ndarray:
    """Remove small loose blobs (bits of floor, dust) that aren't attached to the figure."""
    from scipy import ndimage

    lab, n = ndimage.label(alpha > 40)
    if n <= 1:
        return alpha
    sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
    keep = np.zeros(n + 1, bool)
    keep[1:] = sizes >= sizes.max() * SPECK
    region = ndimage.binary_dilation(keep[lab], iterations=3)
    return np.where(region, alpha, 0)


def compose(img: Image.Image, alpha: np.ndarray, bg: np.ndarray) -> Image.Image:
    rgba = np.dstack([np.asarray(img.convert("RGB"), dtype=np.float32), alpha])
    return Image.fromarray(decontaminate(rgba.clip(0, 255), bg), "RGBA")


def already_cut(img: Image.Image) -> Image.Image | None:
    """The source is already a cut-out (made by hand): return it as RGBA, else None.

    Counts as a cut-out when it has an alpha channel and at least 1% of it is
    see-through; a PNG with an alpha channel but a solid white background is not."""
    if img.mode not in ("RGBA", "LA", "PA") and not (img.mode == "P" and "transparency" in img.info):
        return None
    rgba = img.convert("RGBA")
    a = np.asarray(rgba.getchannel("A"))
    if (a < 10).mean() < 0.01:
        return None
    return clear_edge_lines(rgba)


def clear_edge_lines(rgba: Image.Image, depth: int = 4) -> Image.Image:
    """Make lines along the canvas edge transparent when they run almost the whole edge.

    Some editors export a 1-px border or stroke around the canvas. It would stretch the
    crop to the full canvas and show as a thin line beside her. Art never fills a whole edge."""
    arr = np.array(rgba)
    a = arr[..., 3]
    for edge in (a[:depth], a[-depth:], a[:, :depth].T, a[:, -depth:].T):
        for line in edge:
            if (line > 0).mean() >= 0.9:
                line[:] = 0
    return Image.fromarray(arr, "RGBA")


def cut_out(src: Path, session) -> Image.Image:
    raw = Image.open(src)
    if (own := already_cut(raw)) is not None:
        bbox = own.getchannel("A").getbbox()
        if not bbox:
            raise RuntimeError(f"{src.name}: the image is completely transparent")
        return own.crop(bbox)
    img = raw.convert("RGB")
    bg = background_colour(img)
    out = compose(img, drop_specks(line_art_alpha(img, soft_alpha(img, session), bg)), bg)
    bbox = out.getchannel("A").getbbox()
    if not bbox:
        raise RuntimeError(f"{src.name}: background removal left nothing")
    return out.crop(bbox)


def natural_key(p: Path) -> list:
    return [int(t) if t.isdigit() else t for t in re.split(r"(\d+)", p.name)]


def thumbs(paths: list[Path], h: int = 96) -> np.ndarray:
    """Small greyscale copies of the source frames, for comparing frames cheaply."""
    out = []
    for p in paths:
        im = Image.open(p)
        if (own := already_cut(im)) is not None:
            flat = Image.new("RGBA", own.size, (255, 255, 255, 255))
            flat.alpha_composite(own)
            im = flat
        im = im.convert("L")
        out.append(np.asarray(im.resize((max(1, round(im.width * h / im.height)), h), Image.BILINEAR), dtype=np.float32))
    return np.stack(out)


def best_loop(t: np.ndarray, min_share: float = 0.6) -> tuple[int, int, float, float]:
    """Pick start/end so that the frame after `end` looks like `start`: the loop has no visible jump.

    Returns (start, end_exclusive, seam_diff, typical_step_diff)."""
    n = len(t)
    step = float(np.median([np.abs(t[i + 1] - t[i]).mean() for i in range(n - 1)]))
    best = (0, n, float(np.abs(t[-1] - t[0]).mean()) if n > 1 else 0.0)
    for s in range(0, max(1, int(n * 0.25))):
        for e in range(s + max(2, int(n * min_share)), n):
            d = float(np.abs(t[e] - t[s]).mean())
            if d < best[2]:
                best = (s, e, d)
    return best[0], best[1], best[2], step


def line_art_alpha(img: Image.Image, model: np.ndarray, bg: np.ndarray) -> np.ndarray:
    """Matte for line art on a flat background.

    The art's own outline is the edge: background = pixels close to the
    background colour that the model also calls background, so the matte stops
    exactly at the black line instead of leaving a grey halo. Edge softness is
    read from the pixel colour (an anti-aliased outline pixel is part line,
    part background), which is the same in every video frame, so edges don't
    shimmer. The model only guards white areas inside her (apron, frills)."""
    from scipy import ndimage

    rgb = np.asarray(img.convert("RGB"), dtype=np.float32)
    dist = np.abs(rgb - bg).max(axis=2)  # 0 = exactly the background colour
    m = model / 255.0
    bgm = (dist < BG_TOL) & (m < 0.5)
    bgm = ndimage.binary_opening(bgm, iterations=1)  # no single-pixel holes in her
    alpha = np.where(bgm, 0.0, 1.0)
    band = ndimage.binary_dilation(bgm, iterations=2) & ~bgm
    # Pale, greyish areas the model calls background (the floor shadow under
    # her feet) become see-through shadows instead of solid grey discs.
    pale = (rgb.min(axis=2) > 150) & (rgb.max(axis=2) - rgb.min(axis=2) < 40) & (m < 0.3) & ~bgm
    # Only on the floor (bottom fifth of her figure); a drop shadow beside her
    # higher up would read as a dark ghost, so it is removed instead.
    rows = np.nonzero((alpha > 0.5) & ~pale & (m > 0.5))[0]
    floor = int(rows.min() + 0.8 * (rows.max() - rows.min())) if rows.size else 0
    ground = pale.copy()
    ground[:floor] = False
    # Pale areas joined to her body above the floor are drop shadows: remove.
    # Separate pale things (soap bubbles, glass) stay see-through.
    solid = (alpha > 0.5) & ~pale & (m > 0.5)
    lab, n = ndimage.label(solid)
    if n:
        sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
        body = ndimage.binary_dilation(lab == 1 + int(np.argmax(sizes)), iterations=3)
        plab, pn = ndimage.label(pale & ~ground)
        touching = np.unique(plab[body & (plab > 0)])
        shadow = np.isin(plab, touching[touching > 0])
    else:
        shadow = pale & ~ground
    alpha[shadow] = 0.0
    soft = (band & ~pale) | ground | (pale & ~ground & ~shadow)
    alpha[soft] = np.clip(dist[soft] / EDGE_FULL, 0.0, 1.0)
    return alpha * 255.0


def build_animation(name: str, spec: dict, src_root: Path, out_dir: Path, force: bool, session) -> tuple[list[str], str]:
    """Cut out every frame along the art's outline, crop all frames to their union box, save as WebP."""
    src_dir = src_root / spec["src"]
    found = [p for p in src_dir.iterdir() if p.suffix.lower() in (".png", ".webp")] if src_dir.is_dir() else []
    sources = sorted(found, key=natural_key)[:: int(spec.get("step", 1))]
    mode = spec.get("mode", "loop")
    if not sources:
        print(f"  ! no frames in {src_dir}", file=sys.stderr)
        return [], mode
    # Seamless loop: trim to the pair of frames that match best. A good seam
    # turns back-and-forth playback (which looks robotic) into a real loop.
    if mode in ("loop", "pingpong") and spec.get("autoLoop", True) and len(sources) >= 8:
        s, e, seam, step = best_loop(thumbs(sources))
        if seam <= step * 1.5:
            print(f"  loop {s}..{e - 1} of {len(sources)} (seam {seam:.1f} vs step {step:.1f})")
            sources, mode = sources[s:e], "loop"
        else:
            print(f"  no clean loop point (seam {seam:.1f} vs step {step:.1f}); keeping {mode}")
    names = [f"anim_{name}_{i:03d}.webp" for i in range(len(sources))]
    if not force and all((out_dir / n).exists() for n in names):
        return names, mode
    print(f"  {spec['src']} -> {len(sources)} frames")
    cuts = []
    own_count = 0
    for i, src in enumerate(sources):
        raw = Image.open(src)
        own = already_cut(raw)  # checked at full size, before resizing blurs a border line
        if own is not None:
            raw = own
        if raw.height > ANIM_WORK_HEIGHT:
            raw = fit_height(raw, ANIM_WORK_HEIGHT)
        if own is not None:
            # Cut out by hand: used exactly as it is (no background removal).
            cuts.append(raw)
            own_count += 1
        else:
            img = raw.convert("RGB")
            bg = background_colour(img)
            alpha = drop_specks(line_art_alpha(img, soft_alpha(img, session), bg))
            cuts.append(compose(img, alpha, bg))
        print(f"    {i + 1}/{len(sources)}", end="\r", flush=True)
    if own_count:
        print(f"  {own_count} of {len(sources)} frames were already transparent: used as-is")
    boxes = [b for b in (c.getchannel("A").getbbox() for c in cuts) if b]
    union = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
    for cut, n in zip(cuts, names):
        fit_height(cut.crop(union), ANIM_HEIGHT).save(out_dir / n, "WEBP", quality=86, method=6, alpha_quality=95)
    for stale in out_dir.glob(f"anim_{name}_*.webp"):
        if stale.name not in names:
            stale.unlink()
    return names, mode


def fit_height(img: Image.Image, height: int) -> Image.Image:
    w = round(img.width * height / img.height)
    if img.mode in ("P", "PA", "LA", "L", "1"):
        img = img.convert("RGBA" if already_cut(img) is not None else "RGB")
    if img.mode == "RGBA":
        # Resize premultiplied so see-through edge pixels don't darken the outline.
        return img.convert("RGBa").resize((w, height), Image.LANCZOS).convert("RGBA")
    return img.resize((w, height), Image.LANCZOS)


def estimate_hitboxes(img: Image.Image) -> dict:
    """Head/body boxes from the alpha mask.

    Neck = the row with the fewest opaque pixels in the 28-55% height band
    (chibi 1:2.5 proportions put the chin there). Good for standing poses;
    sitting/lying poses should be fine-tuned in the calibrator.
    """
    a = np.asarray(img.getchannel("A")) > 64
    h, w = a.shape
    counts = a.sum(axis=1)
    lo, hi = int(h * 0.28), int(h * 0.55)
    neck = lo + int(np.argmin(counts[lo:hi]))

    def box(r0: int, r1: int) -> list[float]:
        cols = np.where(a[r0:r1].any(axis=0))[0]
        if cols.size == 0:
            return [0.0, r0 / h, 1.0, (r1 - r0) / h]
        x0, x1 = cols[0], cols[-1] + 1
        return [round(x0 / w, 4), round(r0 / h, 4), round((x1 - x0) / w, 4), round((r1 - r0) / h, 4)]

    # Head: skip the top 8% (ahoge / raised hands) when measuring width.
    head = box(int(neck * 0.08), neck)
    head[1], head[3] = 0.0, round(neck / h, 4)
    body = box(neck, h)
    return {"head": head, "body": body}


def build_skin(skin_id: str, art_dir: Path, cfg: dict, args, session) -> None:
    rows = read_poses(art_dir)
    out_dir = OUT / skin_id
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest_path = out_dir / "skin.json"
    old = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    old_boxes = {} if args.reset_hitboxes else old.get("hitboxes", {}).get("perImage", {})

    states: dict[str, dict] = {}
    per_image: dict[str, dict] = {}
    scales: dict[str, float] = {}
    for row in rows:
        name = f"{row['state']}_{row['variant']}.webp"
        dst = out_dir / name
        src = art_dir / "poses" / row["file"]
        locked = (row.get("keep") or "").strip() == "keep"
        if (args.force and not locked) or not dst.exists():
            if not src.exists():
                print(f"  ! missing source {src}", file=sys.stderr)
                continue
            print(f"  {row['file']} -> {name}")
            img = fit_height(cut_out(src, session), cfg["baseHeight"])
            img.save(dst, "WEBP", lossless=True, method=6)
        img = Image.open(dst)
        per_image[name] = old_boxes.get(name) or estimate_hitboxes(img)
        scale = float(row.get("scale") or 1)
        if abs(scale - 1) > 1e-6:
            scales[name] = scale
        states.setdefault(row["state"], {"images": []})["images"].append(name)

    animations: dict[str, dict] = {}
    for name, spec in cfg.get("animations", {}).items():
        if args.anim and name not in args.anim:
            old_anim = old.get("animations", {}).get(f"anim_{name}")
            frames, mode = (old_anim["frames"], old_anim["mode"]) if old_anim else build_animation(name, spec, art_dir / "animations", out_dir, False, session)
        else:
            frames, mode = build_animation(name, spec, art_dir / "animations", out_dir, args.force_anim, session)
        if not frames:
            continue
        key = f"anim_{name}"
        animations[key] = {"frames": frames, "fps": spec.get("fps", 10), "mode": mode}
        per_image[key] = old_boxes.get(key) or estimate_hitboxes(Image.open(out_dir / frames[0]))
        scale = float(spec.get("scale", 1))
        if abs(scale - 1) > 1e-6:
            scales[key] = scale
        targets = spec["state"] if isinstance(spec["state"], list) else [spec["state"]]
        for state in targets:
            states.setdefault(state, {"images": []})["images"].append(key)

    for state, extra in cfg.get("states", {}).items():
        if state in states:
            states[state].update(extra)

    fallback = cfg.get("fallback", "idle")
    if fallback not in states:
        sys.exit(f"skin '{skin_id}': fallback state '{fallback}' has no images")
    default = per_image[states[fallback]["images"][0]]

    manifest = {
        "id": skin_id,
        "name": cfg.get("name", skin_id),
        "persona": cfg.get("persona", "friendly"),
        "baseHeight": cfg["baseHeight"],
        "anchor": {"x": 0.5, "y": 1.0},
        "fallback": fallback,
        "states": dict(sorted(states.items())),
        "hitboxes": {"default": default, "perImage": dict(sorted(per_image.items()))},
    }
    if scales:
        manifest["scales"] = dict(sorted(scales.items()))
    if animations:
        manifest["animations"] = animations
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")

    keep = {n for s in states.values() for n in s["images"]} | {f for a in animations.values() for f in a["frames"]}
    for stale in sorted(out_dir.glob("*.webp")):
        if stale.name not in keep:
            if args.prune:
                stale.unlink()
                print(f"  deleted unused {stale.name}")
            else:
                print(f"  (unused; --prune deletes it) {stale.name}")
    total = sum(f.stat().st_size for f in out_dir.glob("*.webp"))
    print(f"  {skin_id}: {len(keep)} files, {len(animations)} animations, {total / 1e6:.1f} MB")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--only", help="process a single skin id")
    p.add_argument("--force", action="store_true", help="re-render existing images")
    p.add_argument("--force-anim", action="store_true", help="re-render animation frames")
    p.add_argument("--prune", action="store_true", help="delete output images the skin no longer uses")
    p.add_argument("--reset-hitboxes", action="store_true", help="recompute all hitboxes")
    p.add_argument("--anim", action="append", help="only (re)build this animation (repeatable); others keep their frames")
    p.add_argument("--model", default=MODEL, help=f"rembg model (default {MODEL}; isnet-anime is faster)")
    args = p.parse_args()

    from rembg import new_session

    skins = sorted(p.parent for p in ART.glob("*/config.json"))
    if args.only:
        skins = [d for d in skins if d.name == args.only]
        if not skins:
            sys.exit(f"no skin '{args.only}': expected {ART / args.only / 'config.json'}")
    if not skins:
        sys.exit(f"no skins found: expected {ART}/<skin>/config.json")

    session = new_session(args.model)
    for art_dir in skins:
        print(f"[{art_dir.name}]")
        build_skin(art_dir.name, art_dir, json.loads((art_dir / "config.json").read_text()), args, session)


if __name__ == "__main__":
    main()
