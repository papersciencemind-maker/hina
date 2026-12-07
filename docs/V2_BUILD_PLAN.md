# Project HINA — V2 Ground-Up Build Plan

Source of truth: [SPECIFICATION.md](SPECIFICATION.md).
Kept as-is: `Hina_library_image/` (raw art library), `hina_persona.md`, `user_profile.md` (they become seed Markdown Memory).

---

## Status (2026-12-03)

| Phase | State | Notes |
| :--- | :--- | :--- |
| P0 Reset & assets | ✅ Done | Tag `v1-final`; skin pipeline; 19 maid images (4.6 MB) |
| P1 Living pet | ✅ Done | Transparent window, click-through, drag, wheel resize, hitboxes, calibrator, state machine, idle actions, context menu, tray, peek-a-boo |
| P2 Brain | ✅ Done | OpenAI-compatible + Anthropic adapters, keyring, routing, Markdown Memory, onboarding, V1 profile import. Verified live with Ollama `llama3.2` (chat + tool calls) |
| P3 Agent tools | ✅ Done | `fs_guard` tiers/blacklist, drop-to-summarize, organize + undo, quick notes + timers, delete-with-confirmation → Trash |
| P4 Rhythm | ✅ Done | Health reminders, time-of-day resting states, DND + quiet hours, offline state, birthday/holidays (Tết table to 2036) |
| P5 Personas & i18n | ✅ Done | Friendly/Tsundere/Sloth lines and idle weights; VI/EN/JA/ZH UI and lines |
| P6 Polish & release | 🟡 Partly | AppImage/.deb build. **Open:** new art (speaking, peek, stretch, pajamas, holiday outfits); interruptive mode (spec §4.5) |

Implementation notes that differ from the plan:
- LLM calls are non-streaming; the reply appears when complete (simpler, robust tool calling).
- Time-of-day "skins" are resting states (e.g. bedtime → sleeping) until pajama/homewear art exists.
- Per-image `scales` in `skin.json` keep head size constant across standing / sitting / lying poses.

---

## 0. What exists today (V1) and what we do with it

| Item | State | V2 action |
| :--- | :--- | :--- |
| `src/components/Pet.tsx` (2,600 lines) + `Pet.css` (700) | Monolith: UI, chat, personas, file ops mixed | **Discard.** Re-split into modules (below). |
| `src-tauri/src/lib.rs` (343 lines) | Commands + workspace confinement, CSP, webkit mic hack | **Discard**, reuse ideas (path confinement) only. Drop `webkit2gtk` mic code (voice is out of scope). |
| `src/assets/skins/default/default_friendly.png` | Single sprite | Replaced by processed skin pack. |
| `src/assets/fonts/patrick-hand-*.woff2` | Good (has Vietnamese subset) | **Keep.** Add a CJK fallback stack for JA/ZH. |
| `Hina_library_image/` (392 MB, 87 PNG + PSD + MP4) | Untracked, white (opaque) backgrounds | **Keep untouched** as raw source. Never committed. Processed output goes to `skins/`. |

Step one is `git tag v1-final` so nothing is lost, then delete V1 sources on a `v2` branch.

---

## 1. Locked architecture decisions (spec §8 checklist)

1. **Pet vs. Omnipresent Node** — V2.0 is ~60% pet / 40% agent. Pet loop (window, skins, states, reminders) ships first; agent tools plug into a registry so the Node side grows without touching the core.
2. **AI + memory** — one Rust `LlmProvider` trait with two impls: `OpenAiCompatible` (covers OpenAI, DeepSeek, Ollama, LM Studio, llama.cpp, Gemini's OpenAI endpoint) and `Anthropic` (native Messages API). A native Gemini impl is optional later. API keys live in the OS keyring (`keyring` crate → libsecret on Mint), never in Markdown or the WebView.
3. **Sprites** — **hybrid of Option A + B**: each state maps to a *list of single-pose images* (variants picked at random) with CSS motion (breathing bob, squash on click, hop, sway). Optional `frames` strips per state can be added later without schema change. This matches the library we actually have: many single poses, no frame strips.
4. **i18n** — `i18next` on the frontend (`locales/{vi,en,ja,zh}/ui.json`), persona prompts and reminder lines in `personas/{persona}/{lang}.md` loaded by Rust. Vietnamese is the reference language; others can be drafted with Gemini CLI and reviewed.
5. **Tools/Skills** — every capability is a Rust `Tool` (name, JSON schema, required permission tier, `execute()`); the LLM calls them via function-calling. All file access goes through one `fs_guard` module.

---

## 2. Target repository layout

```
Project_HINA/
├─ Hina_library_image/          # raw art, gitignored, untouched
├─ skins/                       # processed, committed (small WebP)
│  └─ maid/                     # one folder per outfit theme
│     ├─ skin.json              # states → images, hitboxes, anchor
│     └─ *.webp
├─ tools/skin-pipeline/         # Python: bg removal, trim, resize, manifest
├─ src-tauri/src/
│  ├─ main.rs / lib.rs          # app setup, tray, windows
│  ├─ window.rs                 # transparent always-on-top pet window, peek-a-boo edge logic
│  ├─ state.rs                  # app state, settings persistence
│  ├─ llm/{mod,openai_compat,anthropic,router}.rs
│  ├─ memory/{mod,profile,notes,longterm}.rs   # Markdown Memory
│  ├─ tools/{mod,registry,summarize_doc,organize_folder,undo,quick_note,timer}.rs
│  ├─ fs_guard.rs               # tiers, blacklist, canonicalize, symlink checks
│  ├─ scheduler.rs              # timers, health reminders, time-of-day/event skin clock
│  └─ i18n.rs
├─ src/                         # React + TS frontend (WebView)
│  ├─ pet/{PetSprite,Hitbox,useStateMachine,motion.css}
│  ├─ chat/{ChatBubble,ChatDock,Markdown}
│  ├─ menus/{QuickMenu,ContextMenu}
│  ├─ settings/{Providers,Permissions,Persona,Language,Size,Profile}
│  ├─ dev/HitboxCalibrator.tsx  # dev-only page to drag head/body boxes
│  └─ locales/{vi,en,ja,zh}/
└─ memory-template/             # copied to AppData on first run
   ├─ profile.md  persona.md  long_term.md  notes.md  summaries/
```

Two webview windows: `pet` (transparent, frameless, always-on-top, skip-taskbar) and `panel` (settings / detached chat, normal window). Native context menu via Tauri `Menu` API; tray icon as a fallback way to show/quit.

---

## 3. Skin system

### 3.1 `skin.json` schema

```json
{
  "id": "maid", "name": "Blue-haired Maid", "persona": "friendly",
  "baseHeight": 768,
  "anchor": { "x": 0.5, "y": 1.0 },
  "states": {
    "idle":     { "images": ["idle_a.webp", "idle_b.webp"], "motion": "breathe" },
    "petting":  { "images": ["petting_a.webp"], "motion": "wiggle", "fx": "hearts" },
    "sleeping": { "images": ["sleep_a.webp"], "motion": "breathe-slow", "fx": "zzz" }
  },
  "hitboxes": {
    "default": { "head": [0.18, 0.02, 0.64, 0.36], "body": [0.20, 0.36, 0.60, 0.60] },
    "per_image": { "sleep_a.webp": { "head": [0.1, 0.3, 0.5, 0.3], "body": [0.4, 0.4, 0.5, 0.5] } }
  },
  "fallback": "idle"
}
```

Boxes are `[x, y, w, h]` as fractions of the trimmed image, so they survive any zoom (100–1000 px). Per-image overrides handle lying/sitting poses. Missing states fall back to `idle`, so a skin with only 3 images still works (plug-and-play).

Skin resolution order at runtime: **event** (birthday/holiday) → **time-of-day** (wake/active/relax/bedtime) → **persona default** → `maid/friendly`.

### 3.2 Asset pipeline (`tools/skin-pipeline`)

1. `catalog.csv` — one row per library file: `file, keep, skin, state, variant`. Edited by hand (seeded from §3.3).
2. `process.py`: background removal with `rembg` using the **`isnet-anime`** model (the library is opaque white, not transparent) → alpha cleanup (small erode + feather) → trim to content bbox → resize so the character is `baseHeight` px tall → export lossless WebP with alpha.
3. Auto-estimate hitboxes from the alpha mask (head = top region down to the widest point of the hair/neck), write `skin.json`.
4. Fine-tune in the dev `HitboxCalibrator` page, which writes `skin.json` back.

Expected size: ~40 images × ~150 KB ≈ 6 MB versus 392 MB raw.

### 3.3 Library → state mapping (first pass, from the contact sheet)

On-model blue-maid poses (Gemini set) are the core. Off-model ComfyUI renders in `Temp/` (different hair, face, cat ears) are **excluded**. `Untitled Folder/1–6` are duplicates of main-folder files.

| State / use | Candidate files (`Gemini_Generated_Image_` prefix dropped) |
| :--- | :--- |
| **idle** (standing, gentle) | `Base.png` (use the upscayl 2x version as source), `86jeky`, `bf4n5e`, `kq0652`, `y4ukdl`, `yjbk9c`, `ComfyUI_00024_` |
| **petting** (arms up, eyes closed, joyful) | `d374nz`, `rcyhew`, `uvouix`, `wb27ts` |
| **tickled / double-click hop** (surprised, waving) | `rsd2su`, `Untitled Folder/3.png` |
| **thinking** (hands together, looking down) | `yewvt5`, `9riktl` |
| **sleeping** (zzz) | `m2fm17` (standing), `vythcq` (sitting), `dz8z9m` (chair), `h8h2it` (beanbag), `6obdrb` (wink + zzz) |
| **idle_phone / tablet** | `28hple`, `2xaolg`, `9vqmie`, `nig6nj`, `jsgn44`, `rclibi`, `ttynee` |
| **idle_doze / lounging** (Sloth-heavy) | `9cgz2l` (lying), `eh5x33`, `ekir3w`, `c38omm` |
| **idle_snack** | `n4h8w3` (cookie) |
| **idle_exercise / play** | `gjkhcg`, `y8d80v` (juggling), `spf2ks` (bubbles), `xwgo6g` (big fish — fun) |
| **reminder_water** | `u9slz6` (water jug) |
| **relax / reading** | `u8q254` (books) |
| **homewear / casual outfit** | `b60pmj`, `r4bzcl`, `vnrrxx` (gym/T-shirt), `dh6mw2` (light-blue dress) |
| ~~Tsundere alt look~~ (black hair, red eyes) | `37yidk`, `n4n8hw` — not used (Tsundere = same maid) |
| **event / Halloween** (red-haired gothic) | `llkz45`, `txr03t` |
| **references only** (turnarounds + expression sheets) | `2coo28`, `6c9393`, `7fh04f`, `83hi0p`, `9r1e9x`, `fws89d`, `g6u8ri`, `h68sjf`, `l8alop`, `ow4fvh`, `rqwqi1`, `u6nv0o`, `ymsp6m` |
| **prop** | `7aa8aj` (beanbag alone) |
| **exclude** | `Temp/*`, `open a pose.png`, `q4oy9v`/`xsi61f` (long-hair variants, optional), `.psd`, `.mp4` |

**Gaps to generate later** (using the turnaround sheets as character reference in Gemini): `speaking` (open mouth), `peek` (half-body at screen edge), `reminder_stretch`, pajamas/nightcap set, Christmas, Tết áo dài, birthday cake. Phase 1 can fake `speaking` with a mouth-bob motion on `idle`.

---

## 4. Frontend state machine

States: `idle, user_typing, thinking, speaking, petting, tickled, quick_menu, peek, sleeping, idle_action:*, reminder:*, offline, event`.

- Priority order (higher interrupts lower): `reminder > speaking > thinking > user_typing > petting/tickled > quick_menu > idle_action > idle`. `peek` is a window mode that wraps all states.
- Idle actions: after a random 60–180 s of no interaction, pick from the persona's weight table (spec §4.2), normalized in code, for 5–10 s.
- Pure TS reducer (`useStateMachine`) so it is unit-testable with Vitest; images and lines are looked up from `skin.json` and persona files.
- Hitbox: one transparent `<div>` per box over the sprite; single click → head = petting, body = tickled; double click (with ~250 ms single-click delay) → quick menu; drag on any non-hitbox area → `startDragging()`; wheel → resize (clamped 100–1000 px, persisted).
- Transparent-window click-through: on Linux use `set_ignore_cursor_events` toggled by pointer position against the alpha mask, so empty pixels around Hina don't block the desktop.

---

## 5. Rust backend

### 5.1 `fs_guard` (spec §6)
- Tier 1: AppData only. Tier 2: user-picked folders (stored in settings). Tier 3: `$HOME`, enabled only after a risk dialog.
- Every path: `canonicalize` (resolves `..` and symlinks) → must be inside an allowed root → must not be inside the blacklist (`~/.ssh`, `~/.config`, `/etc`, `~/.dsh`, plus `~/.gnupg`, `~/.local/share/keyrings`).
- No delete API exposed to the LLM. Deletion is a separate command that returns a preview; the frontend shows exact names/counts and calls `confirm_delete(token)`; files go to the system trash (`trash` crate), not unlinked.
- All move/rename ops are appended to `ops_log.jsonl` with a batch id → `undo_batch(id)`.

### 5.2 LLM layer
- `LlmProvider::chat(messages, tools, stream) -> Stream<Event>`; streaming tokens sent to the WebView via Tauri events.
- Router: `casual` → local/light model, `heavy` (documents, folder plans) → stronger cloud model; both user-configurable.
- Offline detection: failed request + no local endpoint → `offline` state; timers, reminders and file tools keep running.

### 5.3 Memory (Markdown)
- AppData `memory/`: `profile.md` (name, gender, birthday, form of address — seeded from `user_profile.md`), `persona.md` (seeded from `hina_persona.md`), `long_term.md` (bullet facts with dates), `notes.md`, `summaries/YYYY-MM.md`.
- System prompt = persona file (lang) + profile + top of long_term + current state/time. Rolling summary when chat history exceeds budget.
- Optional: user can point the memory folder at an Obsidian vault.

### 5.4 Scheduler
- One tokio task with a min-heap of timers: note reminders (15 min before), hydration and stretch every 30–45 min (jittered), skin clock (06/07/18/21/23 boundaries), daily event check (birthday, holiday list in `holidays.json`, Tết via a lunar-date table for the next 10 years).
- Respects Do Not Disturb; notifications via `tauri-plugin-notification`.

### 5.5 Tools (v2.0 set)
`summarize_document` (TXT, PDF via `pdf-extract`, MD) · `organize_folder` (plan → preview → apply, logged) · `undo_last_batch` · `quick_note` (append to notes.md + parse time → timer) · `set_timer` · `remember_fact` (append to long_term.md).

---

## 6. Phased roadmap

| Phase | Goal | Done when |
| :--- | :--- | :--- |
| **P0 — Reset & assets** (1–2 days) | Tag V1, clean branch, scaffold Tauri 2 + React + Vite; build skin pipeline; produce `skins/maid` with ~10 core images | `skins/maid/skin.json` loads; images transparent and crisp at 1000 px |
| **P1 — Living pet** | Transparent window, drag, resize, hitboxes + calibrator, state machine, idle actions, context menu, tray, peek-a-boo | Hina sits on the desktop, reacts to pet/tickle/double-click, hides at the edge |
| **P2 — Brain** | Provider layer (Ollama + Gemini first), streaming chat bubble (anchored/detached), Markdown Memory, onboarding (name/gender/birthday), keyring | Chat works offline with Ollama and online with a cloud key; profile saved to `profile.md` |
| **P3 — Agent tools** | `fs_guard` tiers + blacklist, permissions UI, doc summarize via drag-drop, folder organize + undo, quick notes + timers, deletion confirmation | Security tests pass (traversal, symlink, blacklist); undo restores a batch |
| **P4 — Rhythm** | Health reminders, time-of-day skins, DND, offline state, birthday/holiday events | Reminders fire on schedule and respect DND |
| **P5 — Personas & i18n** | Tsundere + Sloth behaviour, lines and weights; VI/EN/JA/ZH UI and prompts | Switching persona/language changes lines, idle weights and prompts live |
| **P6 — Polish & release** | Generate missing art, AppImage/.deb build for Mint, README, size/RAM check | Idle RAM < 150 MB, idle CPU ≈ 0%, AppImage installs cleanly on Mint Cinnamon |

### Quality gates throughout
- `cargo clippy -D warnings`, `cargo test` (fs_guard has the most tests), `tsc --noEmit`, Vitest for the state machine.
- CSP locked to `self` + configured provider hosts only.
- Release profile: LTO, strip, `panic=abort` (already used in V1).

---

## 7. Work split (to save Claude usage)

| Task | Who |
| :--- | :--- |
| Architecture, `fs_guard`, LLM layer, state machine, review of all delegated output | Claude |
| Image cataloging, persona dialogue lines in 4 languages, holiday lists, UI string translation drafts, missing-art generation prompts | **Gemini CLI** (`gemini -p`, installed v0.53.1) |
| Boilerplate (settings forms, i18n JSON wiring, CSS motion presets) | Gemini CLI first draft → Claude review |
| Grok | Not installed on this machine; add it later if wanted (`grok` CLI) |

Note: Gemini returned HTTP 503 ("high demand") during this planning session, so delegated steps need a retry/fallback.

---

## 8. Decisions (answered 2026-12-03)

1. **Tsundere = same blue maid.** One character, three personalities. Personas differ in lines, idle weights, motion and FX only. The black-hair variants (`37yidk`, `n4n8hw`) are not used for personas.
2. **Cloud provider order:** Ollama (local) first, then **Gemini** via its OpenAI-compatible endpoint (same `OpenAiCompatible` adapter). Claude/OpenAI/DeepSeek come after.
3. **Raw library stays out of git.** `Hina_library_image/` is gitignored; only processed `skins/` is committed. Back up the raw folder separately.
