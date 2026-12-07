# Skin pipeline

Turns each skin's source art in `art/<id>/` (white backgrounds, ~2500 px) into
transparent, trimmed WebP sprites plus a `skin.json` in `skins/<id>/`.

```
art/<id>/config.json          name, persona, baseHeight, fallback, per-state motion/fx, animations
art/<id>/poses.csv            file,state,variant[,scale][,keep]   (file relative to poses/)
art/<id>/poses/*.png          still pictures
art/<id>/animations/<name>/   numbered frames (frame_001.png …)
```

## Setup (once)

```bash
python3 -m venv tools/skin-pipeline/.venv
tools/skin-pipeline/.venv/bin/pip install "rembg[cpu]" pillow scipy
```

The first run downloads rembg's `isnet-anime` model (~170 MB) into `~/.rembg/models/`.

## Use

1. Put pictures in `art/<id>/poses/` and add rows to `art/<id>/poses.csv`: `file,state,variant[,scale][,keep]`.
   `keep` marks an image that was cleaned by hand: it is never re-rendered, even with `--force`.
2. Skin settings, per-state `motion` / `fx` and animations live in `art/<id>/config.json`. An animation's
   `"src"` is a folder name in `animations/`; `"state"` can be one state or a list.
3. Run `npm run skins` (add `-- --only <id>` for one skin, `-- --force` to re-render, `-- --prune` to delete
   unused output, `-- --reset-hitboxes` to recompute boxes, `-- --anim <name>` to rebuild one animation,
   `-- --model birefnet-general` to try another rembg model).

## How the cut-out works

The art is line art on a near-white background, so the art's own outline is the edge:

- **Background** = pixels close to the background colour that the model (`isnet-anime`) also calls
  background. The model only protects white areas inside her (apron, frills); it doesn't draw the edge.
- **Soft edges** come from the pixel colour (an anti-aliased outline pixel is part line, part
  background). That is the same in every video frame, so animation edges don't shimmer, and there is
  no grey halo outside the outline.
- **Shadows**: pale shadows on the floor (bottom fifth of the figure) stay as see-through shadows;
  drop shadows joined to her higher up are removed. Separate pale things (soap bubbles) stay see-through.
- Loose specks are dropped, and the white fringe is un-mixed from edge pixels.
- **Loops**: the pipeline finds the two frames that match best and trims the clip to them, so a
  `loop`/`pingpong` animation becomes a seamless loop (set `"autoLoop": false` to keep the full clip).

## Doing the cut-out yourself

Any source that is **already transparent** (PNG or WebP with an alpha channel, at least 1% see-through)
is used exactly as it is: no background removal. The pipeline still crops, trims the loop, resizes and
writes `skin.json`, so all frames stay aligned.

**Animation**

1. Cut out the frames in your editor (Photoshop, Krita, GIMP, Photopea…). Keep every frame the **same
   canvas size** with Hina in the same place, as exported from the video, and don't crop frames
   one by one.
2. Save them as transparent PNG (or WebP) in the animation's folder, e.g. `art/maid/animations/idle/`,
   replacing the old frames and named so they sort in order (`frame_001.png`, `frame_002.png`, …).
3. To keep every frame you cleaned, set `"autoLoop": false` on the animation in `config.json`.
   A thin line along the canvas edge (some editors export one) is removed automatically.
4. Rebuild just that animation: `npm run skins -- --only maid --anim idle --force-anim`.
5. Restart Hina.

You can mix: frames you cut yourself are used as-is, and any frame still on a white background in the
same folder is cut automatically.

**Still image**: put the transparent PNG in `art/<id>/poses/`, point its `poses.csv` row at it,
and run `npm run skins -- --force` (add `keep` to the row so later `--force` runs never touch it).

Best results come from art on a plain white or flat-colour background with no floor, props or
room behind her. A busy background (like the room behind the iPad picture) needs hand cleanup.

Hitboxes are auto-estimated from the alpha mask the first time an image appears;
after that, values in `skin.json` are kept, so hand calibration survives re-runs.
