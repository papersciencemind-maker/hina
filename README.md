# Hina — an AI desktop pet

> **🧪 Beta — help wanted!** Hina works day to day on Linux, but she is young: expect rough edges,
> and please [tell us](../../issues) when something breaks. Windows and macOS builds are experimental.
> Testers, artists, translators and developers are all very welcome: see [Help Hina grow](#help-hina-grow-).

![Hina: idle, happy, juggling, snacking, on her beanbag, drinking water, napping](docs/images/hina-poses.webp)

Hina is a blue-haired chibi maid who lives on your desktop. She reacts when you touch her, lives her
own little life (plays, snacks, naps on her beanbag, nods off late at night), reminds you to drink
water and stretch, keeps a calendar of your tasks (morning plan, evening review), runs countdowns,
takes notes, reads and summarizes your documents, writes Word and PDF files, fills tables in Word and
Excel, searches the web, tidies folders, remembers your past conversations,
and chats with you through the AI model of your choice: free local models (Ollama, LM Studio) or
cloud ones (Claude, Gemini, OpenAI, DeepSeek…).

She speaks Vietnamese, English, Japanese and Chinese, and has three personalities: friendly,
tsundere and sloth.

**Guides:** [How to use Hina](docs/HOW_TO_USE.md) · [Skin guide: changing how she looks](docs/SKIN_GUIDE.md)

## Install

Download the latest build from [Releases](../../releases).

| System | File | Status |
| :--- | :--- | :--- |
| Linux (Debian, Ubuntu, Mint…) | `.deb`: `sudo apt install ./Hina_*.deb` | Tested on X11 |
| Linux (other distributions) | `.AppImage`: make it executable and run it | Tested on X11 |
| Windows 10/11 | `-setup.exe` | Experimental, not tested yet |
| macOS (Apple silicon and Intel) | `.dmg` | Experimental, not tested yet |

The Windows and macOS installers are not signed yet:

- **Windows:** SmartScreen warns about an unknown app. Click **More info → Run anyway**.
- **macOS:** copy Hina to Applications, then run `xattr -cr /Applications/Hina.app` once in Terminal.

**Linux Wayland:** the transparent window and click-through have not been tested yet.

Then pick an AI in **Settings → AI**: [Ollama](https://ollama.com) is free and runs on your own
computer, or paste an API key for a cloud model. See [How to use Hina](docs/HOW_TO_USE.md#settings).

## Help Hina grow 💙

Hina is a hobby project and there is a lot left to do. Every bit of help counts, and you don't need
to be a Rust expert:

- **Try her on Windows, macOS or Wayland** and tell us what works and what doesn't. Nobody has tested
  these yet, so a short report with a screenshot is already a big help.
- **Report bugs and ideas** in [Issues](../../issues).
- **Draw or animate poses.** She still borrows poses for thinking, speaking, listening and reading.
  See the [skin guide](docs/SKIN_GUIDE.md).
- **Make a new skin**: an outfit, or a whole new character.
- **Translate** her lines and the interface (`src/locales/`), or polish the existing languages.
- **Code:** Windows/macOS fixes, reading scanned PDFs and images (OCR), new plugins, tests.

Issues marked **good first issue** are a gentle place to start. Read [CONTRIBUTING.md](CONTRIBUTING.md)
for how to run Hina from source and send a pull request. Thank you!

## Using Hina

| Action | What happens |
| :--- | :--- |
| Click her **head** | Petting (hearts) |
| Click her **body** | Tickled |
| **Double-click** | Quick menu: Chat · Quick note · Hide · Settings (closes by itself after 3 s) |
| **Right-click** | Chat · Hide · Settings · Close |
| **Hide** | She becomes a small icon of her head in a screen corner: click it to bring her back, drag it, right-click for a menu |
| **Ctrl+Alt+H** (anywhere) | Open / close the chat box (change it in Settings → General) |
| **Drag** | Move her anywhere |
| **Middle-click** | Open the chat box |
| **Mouse wheel** over her | Resize (100–1000 px) |
| **Drop files** on her / 📎 in the chat box | Attached to the next message: Word, PowerPoint, Excel, PDF, OpenDocument, RTF, EPUB, HTML, text. Send with no message and she decides whether to summarize or follow it |
| **Drop a folder** on her | She proposes sorting it into category folders (Apply / Undo) |
| Type `Ghi chú: họp lúc 3h chiều` / `Note: meeting at 3 PM` | Saved to `notes.md`, reminder 15 min before |
| Tray icon | Show · Hide · Settings · Quit |
| `Ctrl+Shift+H` (Hina focused) | Show hitbox overlay (debug) |

The empty, transparent parts of her window let clicks through to the desktop.

### Settings

- **General** — language (Tiếng Việt, English, 日本語, 中文), personality (Friendly / Tsundere / Sloth),
  size, text size / zoom, start at login, chat shortcut, hide-mode icon (size, corner, opacity), pin the chat
  box (otherwise it minimizes back to Hina when you click another window), Do Not Disturb, quiet hours.
- **Routine** — water / stretch reminders, the day's plan in the morning and the evening review.
- **AI** — Ollama, LM Studio, Gemini, Claude, OpenAI, DeepSeek or any OpenAI-compatible endpoint;
  web search on/off and an optional Brave Search key.
  Choose one model for **Daily** chat and one for **Deep thinking** (heavy work, coding). API keys go to the system keyring (Secret Service on
  Linux, Keychain on macOS, Credential Manager on Windows), never to disk or the WebView.
- **Permissions** — file access tiers: *Sandbox* (app data only, default) · *Workspace* (folders you pick) ·
  *Full access* (home, after a warning). `~/.ssh`, `~/.config`, `/etc`, `~/.dsh`, `~/.gnupg`, keyrings,
  browser profiles and system dirs are always blocked. Hina never deletes on her own: deletions need your confirmation and go to Trash.
- **Profile** — name, gender, birthday, how she addresses you; upcoming reminders.
- **Skins** — choose a skin, open the user skins folder.

### Memory

Plain Markdown in `~/.local/share/com.hina.pet/memory/`: `profile.md`, `persona.md` (extra personality notes),
`long_term.md` (facts she was asked to remember), `notes.md`. Edit them freely or sync them (e.g. Obsidian/Syncthing).

## Development

Built with **Tauri 2** (Rust backend) + **React** (WebView). Design notes:
[docs/SPECIFICATION.md](docs/SPECIFICATION.md) · build plan: [docs/V2_BUILD_PLAN.md](docs/V2_BUILD_PLAN.md).

Requirements: Rust (stable), Node 20+, and on Linux Tauri's system libraries (`libwebkit2gtk-4.1-dev`,
`libayatana-appindicator3-dev`, …; see [CONTRIBUTING.md](CONTRIBUTING.md)).

```bash
npm install
npm run tauri dev        # run
npm test                 # frontend unit tests (state machine)
cd src-tauri && cargo test          # backend tests (fs_guard, files, scheduler, llm, memory…)
cd src-tauri && cargo test -- --ignored ollama   # live test against a local Ollama
npm run tauri build      # installers in src-tauri/target/release/bundle/ (AppImage + .deb on Linux)
```

### Skins

Each skin's source lives in `art/<id>/`: `config.json` and `poses.csv` (in git) plus its pictures and
animation frames (local only). All other art (future poses, outfits, raw clips) is kept outside the repository, in `../art_library/`.
Full guide: [docs/SKIN_GUIDE.md](docs/SKIN_GUIDE.md). The pipeline in [tools/skin-pipeline](tools/skin-pipeline/README.md)
removes backgrounds, trims, resizes and writes `skins/<id>/skin.json`:

```bash
npm run skins
```

`skin.json` maps states (`idle`, `petting`, `tickled`, `thinking`, `sleeping`, `idle_phone`, `idle_snack`,
`idle_doze`, `reminder_water`, …) to images, with per-image head/body hitboxes and display scale. Missing states
fall back sensibly (e.g. `reminder_stretch` → `petting` → `idle`), so a skin works with as few as one image.
In dev builds, **Settings → Hitbox calibrator** lets you draw hitboxes and saves them to the repo.

A user can drop a skin folder into `~/.local/share/com.hina.pet/skins/<id>/` to add or override a skin.

### Layout

```
src-tauri/src/
  lib.rs        app setup, tray, window events (drag-drop, position)
  commands.rs   every command the WebView can call
  window.rs     pet window sizing, click-through, peek-a-boo, chat-box mode, settings window
  settings.rs   persisted settings (security fields only via dedicated commands)
  fs_guard.rs   permission tiers + blacklist — the only gate to the filesystem
  files.rs      organize plan/apply/undo, delete-with-confirmation
  docs.rs       text from attached documents (Office, OpenDocument, PDF, RTF, EPUB, HTML, text)
  llm.rs        OpenAI-compatible + Anthropic adapters, tool calling
  chat.rs       system prompt from memory, tool loop, routing, attachments, drop handling
  mcp.rs        MCP client (JSON-RPC over stdio)
  plugins.rs    plugin folders: skills (prompt) and MCP tool servers, per-call confirmation
  memory.rs     Markdown memory, conversation summaries (buffer.md), memory search
  history.rs    chat log by day (scroll-back, resume, prune)
  writer.rs     write .docx / .pdf / .md / .html, edit .docx and text files
  office.rs     Word table cells, Excel cells, PowerPoint text (formatting kept)
  web.rs        web search (DuckDuckGo / Brave) and page reading, private addresses refused
  tasks.rs      task calendar, morning plan, evening review
  system.rs     start at login, global chat shortcut
  plugin_store.rs  plugin suggestions and MCP registry search
  scheduler.rs  timers, health reminders, time-of-day periods, birthday/holidays, DND
  secrets.rs    API keys in the OS keyring
  skins.rs      skin discovery + validation
src/
  pet/          PetApp (interaction, bubble, quick menu), state machine, sprite, onboarding
  chat/         messenger chat box (Hina perches on top), plan/delete/undo/permission cards
  settings/     settings window, hitbox calibrator
  locales/      ui.*.json and persona lines.*.json for vi / en / ja / zh
art/<skin>/     skin source: config.json + poses.csv (in git), poses/ + animations/<name>/ (local)
skins/<skin>/   finished skins the app loads (*.webp + skin.json)
tools/skin-pipeline/  process.py: art/<skin>/ → skins/<skin>/
docs/           HOW_TO_USE.md, SKIN_GUIDE.md, SPECIFICATION.md, V2_BUILD_PLAN.md, RELEASE_CHECKLIST.md
.github/        CI, release workflow, issue and pull request templates
memory-template/  starting Markdown memory files
```

## Plugins

Settings → Plugins adds MCP servers (name + command + args) or lists plugin folders in
`~/.local/share/com.hina.pet/plugins/<id>/plugin.json`:

```json
{ "id": "web-search", "name": "Web search", "prompt": "SKILL.md",
  "mcp": { "command": "npx", "args": ["-y", "some-mcp-server"] } }
```

`prompt` (a skill: extra instructions) and `mcp` (tools) are both optional, but one is required.
Plugins start disabled. Their tools run outside Hina's file sandbox, so Hina asks in the chat box
before every call unless you tick "Run tools without asking" for that plugin.

`hina --chat` opens the chat box (handy for a keyboard shortcut).

## Animations

Skins can play frame animations. `art/<id>/config.json` → `animations` maps a folder of PNG frames
(inside `art/<id>/animations/`) to one or more states, with `fps` and `mode` (`loop`, `pingpong` or `once`). `npm run skins`
cuts every frame out along the art's outline (no shimmer between frames), trims the clip to its best loop point,
crops every frame to the same box, and writes `anim_<name>_NNN.webp` and the manifest entry
(add `--force-anim` to rebuild them). The maid skin uses four clips: idle, pout (pouting, offline and tickled), water reminder
and the beanbag (her break, also used for phone time).

## Contributing and license

- [CONTRIBUTING.md](CONTRIBUTING.md): how to run, test and send changes.
- [SECURITY.md](SECURITY.md): report vulnerabilities privately.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.
- Code: [MIT License](LICENSE). Hina's artwork is not covered by it: see [skins/LICENSE.md](skins/LICENSE.md)
  (CC BY-NC 4.0).
  The Patrick Hand font is under the SIL Open Font License ([OFL.txt](src/assets/fonts/OFL.txt)).
- Hina's artwork: © Jim, made with generative AI tools (including Google Gemini) and cleaned up by
  hand, licensed [CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/). Remixes and new
  poses are welcome; please credit the original and don't use it commercially.

## Support

Hina is free and made in spare time. If she makes your day a little nicer and you'd like to help
cover development costs, you can [buy me a coffee on Ko-fi](https://ko-fi.com/jimmakearts) ☕.
Stars, bug reports and pull requests help just as much. 💙
