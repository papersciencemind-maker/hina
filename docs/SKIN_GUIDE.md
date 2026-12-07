# Skin guide: changing how Hina looks

A **skin** is a folder of transparent images plus a `skin.json` that says which image to show in
which situation. You can change a single pose, add an animation or make a whole new character.

- [Where things are](#where-things-are)
- [Quick recipes](#quick-recipes)
- [What the maid skin uses now](#what-the-maid-skin-uses-now)
- [States: what she can show](#states-what-she-can-show)
- [skin.json reference](#skinjson-reference)
- [Click areas (hitboxes)](#click-areas-hitboxes)
- [The skin pipeline](#the-skin-pipeline)
- [Cutting out images yourself](#cutting-out-images-yourself)
- [Making a new skin](#making-a-new-skin)
- [Checklist](#checklist)

---

## Where things are

Each skin has **two folders**: its source art (`art/<skin>/`) and the finished files the app loads
(`skins/<skin>/`). Paths below are relative to the repository root.

```
art/maid/                    source of the maid skin
├── config.json              name, personality, motions/effects per state, animations   (in git)
├── poses.csv                which picture is which pose                                (in git)
├── poses/                   still pictures, e.g. sleeping_chair.png                    (local only)
└── animations/<name>/       numbered frames: frame_001.png, frame_002.png…             (local only)
skins/maid/                  finished skin the app shows: *.webp + skin.json            (in git)
```

| What | Where |
| :--- | :--- |
| The pipeline script | `tools/skin-pipeline/process.py` ([details](../tools/skin-pipeline/README.md)) |
| All other art: future poses, outfits, raw clips, videos, PSDs | `../art_library/`, next to the repository (not in git, see its README) |
| Skins installed by a user | `~/.local/share/com.hina.pet/skins/<id>/` (these override built-in ones with the same id) |

`art/<skin>/` holds **only** what the skin uses. To use a picture from `art_library/`, copy it
into `poses/` (or a clip into `animations/<name>/`) first. The pictures themselves are not in git;
back up `art/` and `art_library/` yourself.

You normally **don't edit `skins/maid/` by hand**: put art in `art/maid/`, describe it in
`poses.csv` / `config.json`, and run the pipeline. It removes the background, trims, resizes and
writes `skin.json` for you. Hitboxes you calibrated are kept.

```bash
npm run skins                                    # build new or changed images
npm run skins -- --only maid --force             # re-cut every still image
npm run skins -- --only maid --anim idle --force-anim   # rebuild one animation
npm run skins -- --only maid --prune             # delete finished files the skin no longer uses
```

Restart Hina (`npm run tauri dev`) to see the changes.

## Quick recipes

**Replace a pose** (e.g. a new snack picture)
1. Put the picture in `art/maid/poses/` with a clear name, e.g. `eating_cookie.png`. A plain white
   background works best.
2. In `art/maid/poses.csv`, add a row `eating_cookie.png,idle_snack,cookie`
   (file, state, variant). Several rows for one state = she picks one at random.
3. `npm run skins`, then restart Hina.
4. Check her click areas (`Ctrl+Shift+H`) and fix them in the calibrator if needed.

**Add an animation**
1. Export the video as numbered PNG frames into `art/maid/animations/wave/`
   (`frame_001.png`, `frame_002.png`, …).
2. In `art/maid/config.json` → `animations`, add:
   `"wave": { "src": "wave", "state": "event", "fps": 10, "mode": "loop" }`
3. `npm run skins -- --only maid --anim wave --force-anim`, then restart Hina.

The pipeline finds the best loop point by itself.

**Use one animation for several states**: give `"state"` a list, e.g.
`"pout": { "src": "pout", "state": ["pouting", "tickled"], ... }`.

**Change how a pose moves**: in `art/maid/config.json` → `states`, set e.g.
`"idle_play": { "motion": "sway", "fx": "notes" }` and run `npm run skins`.

**Make a pose bigger or smaller**: the `scale` column of `poses.csv` is the display
height compared to a standing pose. Lying down is about `0.42`, sitting about `0.7`.

## What the maid skin uses now

A small set for the first build. Missing states fall back (see the table below).

| State | Source | Notes |
| :--- | :--- | :--- |
| `idle` | animation `idle` | cut out by hand, 15 frames, used as-is |
| `reminder_water` | animation `water` | background removed by the pipeline; to clean by hand later |
| `pouting`, `tickled` | animation `pout` | one animation used for two states |
| `idle_phone` | animation `beanbag` | |
| `sleeping` | `sleeping_standing`, `sleeping_floor`, `sleeping_chair` | |
| `idle_doze` | `doze_lying`, `doze_curled` | |
| `petting` | `petting_cheer_a`, `petting_cheer_b` | |
| `chat_perch` | `chat_perch_tablet` (the iPad picture) | cleaned by hand, marked `keep` |

The poses taken out (thinking, reading, snack, exercise, play…) are listed as comments at the
bottom of `art/maid/poses.csv`. Their art is in `art_library/maid/poses/`.

## States: what she can show

A skin only **needs** `idle`. Any missing state falls back to a similar one, so you can add poses
little by little.

| State | When it shows | If missing, falls back to |
| :--- | :--- | :--- |
| `idle` | Default, standing | (required) |
| `idle_read`, `idle_play`, `idle_phone`, `idle_snack`, `idle_exercise`, `idle_daydream` | Little things she does on her own | `idle_phone`, `idle_exercise`, `idle`, `thinking`, `sleeping`… |
| `idle_beanbag` | Her break on the beanbag, now and then; half the time she falls asleep after it | `idle_phone` → `idle` |
| `pouting` | Tsundere sulking; also when offline | `idle` |
| `petting` | Head clicked | `idle` |
| `tickled` | Body clicked | `idle` |
| `quick_menu` | Double-click menu open | `tickled` |
| `listening` | You're typing | `idle` |
| `thinking` | Waiting for the AI | `idle` |
| `speaking` | Showing a reply | `idle` |
| `working` | Using a tool (reading files, plugins) | `thinking` |
| `sleeping` | Asleep: after 10–15 min without interaction in the daytime, at night (22:30–05:00), during the lunch nap (11:45–13:00) and after some beanbag breaks | `idle` |
| `idle_doze` | Nodding off: the hour before bed (21:30–22:30) and early morning (05:00–07:30) | `sleeping` → `idle` |
| `offline` | AI not reachable | `pouting` → `thinking` |
| `reminder_water` | Water reminder | `idle` |
| `reminder_stretch` | Stretch reminder | `petting` |
| `alarm` | A timer goes off | `tickled` |
| `event` | Birthday, holidays | `petting` |
| `chat_perch` | Lying on top of the chat box | `idle` |

**Motions** (a gentle CSS movement on top of the image): `breathe`, `breathe-slow`, `sway`,
`wiggle`, `hop`, `nod`, `talk`, `none`. Animations already move, so they ignore motions except `hop`.

**Effects** (`fx`): `hearts`, `notes`, `zzz`, `dots`, `confetti`, `offline`.

## skin.json reference

The pipeline writes this file. You only edit it by hand for a skin you build without the pipeline.

```jsonc
{
  "id": "maid",                    // folder name
  "name": "Blue-haired Maid",
  "persona": "friendly",           // suggested personality: friendly | tsundere | sloth
  "baseHeight": 768,               // pixel height of a standing image
  "anchor": { "x": 0.5, "y": 1.0 },// she stands on the bottom-centre point
  "fallback": "idle",              // state used when nothing else fits (must have an image)
  "states": {
    "idle": { "images": ["idle_a.webp", "idle_b.webp", "anim_idle"], "motion": "breathe" },
    "petting": { "images": ["petting_a.webp"], "motion": "wiggle", "fx": "hearts" }
  },
  "animations": {                  // listed in a state's "images" by their key
    "anim_idle": { "frames": ["anim_idle_000.webp", "…"], "fps": 8, "mode": "loop" }  // loop | pingpong | once
  },
  "scales": { "chat_perch_tablet.webp": 0.95 },   // display height compared to standing (default 1)
  "hitboxes": {
    "default": { "head": [0.18, 0, 0.59, 0.31], "body": [0, 0.31, 1, 0.69] },
    "perImage": { "petting_a.webp": { "head": [...], "body": [...] } }
  }
}
```

- Images are transparent **WebP or PNG**, trimmed close to the character, and about the same
  resolution (the maid uses 768 px tall stills and 640 px animation frames).
- When a state has several images, she picks one at random each time.
- Hina checks the skin when it loads. A missing file or a bad value shows an error instead of a broken pet.

## Click areas (hitboxes)

Each image has a **head** and a **body** rectangle: `[x, y, width, height]` as fractions (0–1)
of the image. A click in the head pets her, a click in the body tickles her.

- **See them:** press `Ctrl+Shift+H` while Hina is focused.
- **Fix them:** in a development build (`npm run tauri dev`), use Settings → **Hitbox calibrator**: pick
  the image, drag a box for the head, then for the body, and save. The values are written into
  `skins/<id>/skin.json`.
- The pipeline keeps calibrated boxes when it re-runs. `--reset-hitboxes` recalculates them all
  from the image shape.

## The skin pipeline

One-time setup:

```bash
python3 -m venv tools/skin-pipeline/.venv
tools/skin-pipeline/.venv/bin/pip install "rembg[cpu]" pillow scipy
```

How it cuts out the art:
- The outline of the drawing is used as the edge, so there's no grey halo and animation edges don't flicker.
- An AI model only protects white areas inside her (apron, frills).
- Floor shadows become soft see-through shadows.
- Loose specks are removed.

Every option and detail is in [tools/skin-pipeline/README.md](../tools/skin-pipeline/README.md).

**Tips for new art**
- Ask the image generator for a **plain white or flat green background**, no floor, no props, no
  room behind her. A busy background (like the iPad picture) needs hand cleanup.
- Keep the same character size and style as the existing poses, so switching poses doesn't jump.
- For animations, keep the camera still and the motion short (2–3 s) so it loops well.

## Cutting out images yourself

Any image that is **already transparent** is used exactly as it is. The pipeline only crops,
loops and resizes it. A thin line along the canvas edge (some editors export one) is removed
automatically. To keep every frame you cleaned, set `"autoLoop": false` on the animation (idle does).

- **Animation:** put your transparent frames, all the same canvas size, in the animation's folder
  (e.g. replace the frames in `art/maid/animations/water/`), then run
  `npm run skins -- --only maid --anim water --force-anim`.
- **Still:** put the transparent PNG in `art/maid/poses/` and point its `poses.csv` row at it.
  Add `keep` in the last column so `--force` never re-cuts it (the iPad perch uses this).

You can also edit the finished files in `skins/maid/` directly. Keep each animation's frames the
same size, and don't re-run that animation with `--force-anim` afterwards.

## Making a new skin

1. Pick an id, e.g. `casual` (lowercase, no spaces). `art_library/` already has folders for
   other outfits.
2. Create `art/casual/` with `poses/` and `animations/`. Copy `config.json` and `poses.csv` from
   `art/maid/` and change `name`, `persona` and, if needed, `baseHeight`.
3. Put her pictures in `art/casual/poses/` and list them in `poses.csv`. Start with just `idle`.
4. `npm run skins -- --only casual` → creates `skins/casual/`.
5. Settings → Skins → choose her.

To share a skin, copy its `skins/<id>/` folder. The other person puts it in
`~/.local/share/com.hina.pet/skins/<id>/`.

## Checklist

- [ ] `idle` has at least one image and every listed file exists.
- [ ] Images are transparent with no white fringe (check on a dark wallpaper).
- [ ] Poses are about the same size: no jump when she changes pose.
- [ ] `Ctrl+Shift+H`: head and body boxes sit on the right places for each pose.
- [ ] Animations loop without a jump and every frame has the same size.
- [ ] Open the chat box: the `chat_perch` pose sits nicely on the top edge.
