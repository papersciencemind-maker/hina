# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com),
and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

## [0.2.0-beta.3] – 2026-12-16

- Without any AI, chat can now start countdowns ("hẹn giờ 10 phút"), mark a task done ("xong nộp
  báo cáo"), list the week, tell the time and date, do simple sums and answer greetings; "cancel" and
  "move" are no longer mistaken for new tasks. Vietnamese first, with common English forms.
- Chat opened from the hide icon now appears next to the icon, and closing it puts the icon back
  where it was.
- Sleep hours are yours to set (Settings → Routine, default 22:15–05:00). Woken at night she is
  drowsy and dozes off again after 1–3 minutes, or a minute after a task or countdown.
- More global shortcuts: hide / come out, quick note, countdowns, calendar (Settings → General).
- Chat: opens on the conversation at its newest message; Hina's avatar is her icon.

## [0.2.0-beta.2] – 2026-12-16

- Countdowns: clearer timer panel; pick a length, then press Start.
- While Hina hides, water and stretch reminders arrive as system notifications, and you choose
  whether a countdown or task time brings her out or only notifies (Settings → General).

## [0.2.0-beta.1] – 2026-12-15

- Updates: Hina checks GitHub for a new version (soon after opening, then daily), offers it once,
  and installs it and restarts by herself (Settings → General → Updates). Release builds are signed.
- Built-in task detector: notices tasks in chat messages (English, Vietnamese with or without
  accents, Japanese, Chinese) without any AI, reads the day, time and length, and proposes the task
  with Add / Skip. With no AI set up, or when the AI can't be reached, she still says what she
  noted and answers "what do I have today?". Settings → Routine.
- Chat: cards (tasks, files…) show next to the message they belong to; a ↓ button jumps back to
  the latest messages after scrolling up.
- Starting at login: the autostart entry is written again at each launch while the setting is on,
  so it comes back if it went missing or Hina moved.
- Release builds: macOS is built on an Intel runner (still one universal .dmg); one platform can
  be rebuilt by hand for an existing tag.

## [0.1.0] – unreleased

First public version (beta). Linux is tested; Windows and macOS builds are experimental.

- Desktop maid in a transparent, always-on-top window: petting, tickling, dragging, resizing,
  a quick menu. Hiding turns her into a small icon in a screen corner (size, corner and opacity
  in Settings → General).
- Lives on her own: random activities and beanbag breaks; naps after 10–15 minutes alone, a lunch
  nap 11:45–13:00, nods off 21:30–22:30 and 05:00–07:30, sleeps 22:30–05:00.
- Chat box with Daily and Deep-thinking modes; Ollama, LM Studio, Gemini, Claude, OpenAI, DeepSeek
  or any OpenAI-compatible server. API keys in the system keyring.
- Send documents to the chat: PDF, Word, PowerPoint, Excel, OpenDocument, RTF, EPUB, HTML, text.
- Notes, timers, water and stretch reminders with your own intervals.
- Calendar and tasks (📅 in the chat box): start-time reminders, countdowns, "time's up", the day's plan
  when you first open her or at a time you choose (also "nothing today"); works without the AI, and Hina can fill it in from the chat.
- Countdowns (⏱️ in the chat box): several at once, quick lengths, progress bars; Hina and a system
  notification say when each ends.
- Chat history: every message is kept with its time and grouped by day; scroll up for older days,
  and the conversation carries on after a restart. 🧹 starts a new conversation.
- Memory in Markdown: Hina summarizes past conversations into `buffer.md` (older ones move to
  `summaries/`) and searches them, her notes and the chat history when you mention something from before.
- Settings → Profile: how long to keep chat history, a storage limit with a warning at 90%, delete
  chat history (to the Trash).
- Writes documents without plugins: Word (`.docx`), PDF, Markdown, text, HTML; edits `.docx`, `.pptx`,
  PDF and text files, keeping a backup. Attached files stay untouched (an edited copy is saved).
- Web search (DuckDuckGo, or Brave Search with your key) and reading web pages, with links to sources;
  private and local-network addresses are refused.
- Evening review of unfinished and overdue tasks (17:30 by default).
- Start at login; a global shortcut (Ctrl+Alt+H) opens and closes the chat box; Hina starts hidden
  if she was hiding when you quit.
- Tasks Hina adds from the chat show a card with Undo; with a model on your own computer she only
  proposes them (Add / Skip).
- Fills table cells in Word (empty ones too) and cells in Excel (`.xlsx`) while keeping the formatting.
- Answers in the language you write in.
- Daily mode saves tokens (recent messages only, shortened old tool results, prompt-cache friendly);
  Deep thinking keeps the whole conversation.
- The model menu lists only providers that are ready (key saved, models fetched).
- Folder tidying with preview and undo; deletions only after confirmation, to the Trash.
- Plugins: MCP tool servers and skill folders, with per-call approval. Settings → Plugins suggests
  well-known servers and searches the public MCP Registry; a pick fills in the form (full `npx`/`uvx`
  path, folder picker), keys go to the system keyring, risky servers are flagged.
- Permission tiers for file access, with always-blocked system folders.
- Vietnamese, English, Japanese and Chinese.
- Skin system with a pipeline that cuts out the art and builds animations.
