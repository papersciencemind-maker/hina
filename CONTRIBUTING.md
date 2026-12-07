# Contributing to Hina

Thanks for helping! Hina is a desktop maid built with **Tauri 2 (Rust)** and **React + TypeScript**.
Overview and layout: [README.md](README.md).

## Getting started

Linux is the main platform. Windows and macOS builds are experimental and untested: if you use one
of them, your reports and fixes are especially welcome (CI shows whether they still compile).
You need Node.js 22+, a recent stable Rust and, on Linux, the Tauri system libraries:

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev libssl-dev patchelf
npm install
npm run tauri dev
```

For the AI part, the easiest start is [Ollama](https://ollama.com) running locally, or an API key
(Settings → AI). See [docs/HOW_TO_USE.md](docs/HOW_TO_USE.md).

## Before you open a pull request

Run the same checks as CI, from the repository root:

```bash
npx tsc --noEmit
npx vitest run
npm run build                      # the Rust build needs dist/
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test
```

- Keep pull requests small and about one thing. Open an issue first for bigger changes.
- Add or update tests for logic changes (`src/pet/machine.test.ts`, `#[cfg(test)]` modules in Rust).
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org):
  `feat(chat): …`, `fix(pet): …`, `docs: …`.

## Where things are

| Area | Path |
| :--- | :--- |
| Rust backend (windows, files, AI, scheduler, settings) | `src-tauri/src/` |
| Pet behaviour (state machine, sprite) | `src/pet/` |
| Chat box | `src/chat/` |
| Settings window | `src/settings/` |
| Translations | `src/locales/` |
| Skins | `skins/` (built) and `art/` (source) |

## Good ways to help

- **Translations**: copy `src/locales/ui.en.json` and `lines.en.json` to a new language code, then
  add it to `LANGS` in `src/i18n.ts` and `LANGUAGES` in `src-tauri/src/settings.rs`.
- **Skins and poses**: see [docs/SKIN_GUIDE.md](docs/SKIN_GUIDE.md). Only submit art
  you have the right to share, and say how it was made.
- **Windows / macOS support**: transparency, click-through and packaging.
- **Bug reports**: use the issue templates; include your distribution, desktop (X11 / Wayland)
  and the terminal output.

## Security and privacy

Hina reads files, runs tools and stores API keys. Please read [SECURITY.md](SECURITY.md) and don't
report vulnerabilities in public issues. Never commit API keys or personal memory files.

## License

By contributing, you agree that your code is released under the [MIT License](LICENSE).
Artwork is licensed separately (see [skins/LICENSE.md](skins/LICENSE.md)).
