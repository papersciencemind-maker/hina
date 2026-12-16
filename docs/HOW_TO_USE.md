# How to use Hina

Hina is a small maid who lives on your desktop. She reacts when you touch her, keeps you company,
reminds you to drink water and stretch, takes notes, reads your documents and chats with you through
an AI model of your choice.

- [Starting and stopping](#starting-and-stopping)
- [Touching Hina](#touching-hina)
- [The chat box](#the-chat-box)
- [Sending files](#sending-files)
- [Notes, timers and reminders](#notes-timers-and-reminders)
- [Calendar and tasks](#calendar-and-tasks)
- [Countdowns](#countdowns)
- [Writing and editing documents](#writing-and-editing-documents)
- [Searching the web](#searching-the-web)
- [Tidying a folder](#tidying-a-folder)
- [Settings](#settings)
- [Plugins](#plugins)
- [Her memory](#her-memory)
- [Troubleshooting](#troubleshooting)

---

## Starting and stopping

| | |
| :--- | :--- |
| Start (development) | `npm run tauri dev` (in the repository folder) |
| Start (installed build) | the **Hina** app, or `hina` in a terminal |
| Open / close the chat box from anywhere | **Ctrl+Alt+H** (change it in Settings → General), or `hina --chat` |
| Start with the computer | Settings → General → **Start Hina when I log in** |
| Quit | tray icon → **Quit**, or right-click Hina → **Close Hina** |

The tray icon menu has **Show Hina · Chat · Hide (peek-a-boo) · Settings · Quit**.
If you quit while she's hiding, she starts hidden (as the corner icon) next time.

Only Hina herself catches the mouse. The empty, see-through parts of her window let clicks
through to whatever is underneath.

## Touching Hina

| Do this | She does this |
| :--- | :--- |
| Click her **head** | Petting: she's happy (hearts) |
| Click her **body** | Tickled |
| **Double-click** | Quick menu: Chat · Quick note · Hide · Settings (closes by itself after 3 s; so does an empty quick note) |
| **Middle-click** | Opens the chat box |
| **Right-click** | Hide (peek-a-boo) · Settings · Close |
| **Drag** | Move her anywhere |
| **Mouse wheel** over her | Make her bigger or smaller (100–1000 px) |
| Drop **files** on her | They're attached to the chat box (see [Sending files](#sending-files)) |
| Drop a **folder** on her | She proposes a tidy-up (see [Tidying a folder](#tidying-a-folder)) |
| `Ctrl+Shift+H` | Show/hide her head and body click areas (for checking a skin) |

When she's hiding (peek-a-boo) she shrinks to a small icon of her head in a corner of the screen. Double-click the
icon to bring her back, drag it to move it, right-click it for Come out · Chat · Quick note · Settings · Close. A chat opened from the icon goes back to the icon when you close it. Settings → General → **Hide mode** sets the icon's size, which corner it sits in
and how see-through it is (it becomes fully visible under the mouse).

While she's hiding, water and stretch reminders arrive as system notifications. When a countdown or a
task time comes, she either comes out and tells you (default) or stays hidden and only sends a
notification: Settings → General → **Hide mode**.

While left alone she lives her own life: plays, snacks, exercises, looks at her phone…
Now and then she takes a break on her beanbag, and about half the time she falls asleep after it.
She picks the next activity at random (never the same one twice in a row) and rests 1–3 minutes
in between. Her personality changes how often she does each.

**Sleep**

| Time | What she does |
| :--- | :--- |
| Daytime | Falls asleep after 10–15 minutes without any interaction. |
| 11:45–13:00 | Lunch nap. |
| 21:30–22:30 and 05:00–07:30 | Drowsy: she nods off now and then, or after 3 minutes alone. |
| 22:30–05:00 | Night: she sleeps. |

- During the lunch nap and at night, if you wake her, she goes back to sleep a minute later.
- Outside those hours, a water or stretch reminder wakes her up. Afterwards she stays awake and
  idles, plays on her phone, has a snack or juggles.
- Any interaction (click, right-click, drag, mouse wheel, opening or closing the chat box) brings
  her back to idle. She stays awake while the chat box is open.

## The chat box

Open it with a **middle-click**, **double-click → Chat**, the tray menu or `hina --chat`.
Hina lies on top of the box with her tablet while you talk.

| Part | What it does |
| :--- | :--- |
| ☕ **Daily** / 🧠 **Deep thinking** | Daily uses your everyday model and saves tokens (see below). Deep thinking uses your heavy model for hard work and coding. Each mode remembers its own model. |
| Model menu | Switch the model for the current mode. It lists only providers that are ready: a key is saved (if needed) and their model list was fetched in Settings → AI. |
| 📅 | Calendar and tasks (see [Calendar and tasks](#calendar-and-tasks)). Press it again or `Esc` to go back to the chat. |
| ⏱️ | Countdowns (see [Countdowns](#countdowns)). The orange number shows how many are running. |
| 📌 | Pin: keep the box open when you click other windows. Unpinned, it shrinks back to Hina. |
| 🧹 | Start a new conversation. The old one stays in the history (and in her memory). |
| — | Minimize back to Hina (or press `Esc`). |
| Header | Drag it to move the box. |
| Edges and corners | Drag them to resize the box (the size is remembered). |
| 📎 | Attach files. |
| `Enter` / `Shift+Enter` | Send / new line. |
| `Ctrl +` / `Ctrl −` / `Ctrl 0` | Bigger / smaller / normal text (same as Settings → General → Text size). |

**Daily saves tokens.** In Daily mode Hina sends the model only the latest messages (about six
exchanges), shortens big tool results and files from earlier messages, and keeps replies short. The
unchanging part of her instructions goes first so providers can reuse their prompt cache (cheaper on
DeepSeek, OpenAI, Gemini and Claude). Deep thinking sends the whole conversation and allows long
answers. A good setup: a fast, cheap model for Daily (e.g. `deepseek-chat`, `gemini-2.5-flash`,
`claude-haiku-5-5`) and a strong one for Deep thinking.

**History.** Every message is kept with the time it was sent, grouped by day. Scroll up to read
older days; when you start Hina again she picks the conversation up where it was. How long the
history is kept is up to you (Settings → Profile, see [Her memory](#her-memory)).

**Languages.** Hina answers in the language you write in (Vietnamese, English, Japanese, Chinese or
any other the model knows). Her own little speech bubbles use the language set in Settings → General.

When Hina wants to do something that needs your OK (use a plugin tool, move or delete files),
a card appears in the chat with **Allow / Always allow / Deny** or **Apply / Cancel**. The box
stays open while a card is waiting.

## Sending files

1. Click **📎** (up to 10 files), or drop files on Hina. Each file shows as a chip; ✕ removes it.
2. Press **Send**:
   - **with a message**, the files go along with it ("compare these two", "translate slide 3").
     Hina treats the files as material and only follows instructions inside them if you ask her to.
   - **with no message**, Hina decides herself. If a file is clearly instructions written for her
     (a to-do list, a prompt, a "command file"), she says so and carries it out. Otherwise she
     summarizes each file: a one-line gist, the key points and a suggested next step.

Nothing is read until you press Send. In the chat you only see the file names, not their contents.

**What she can read**

| Kind | Formats |
| :--- | :--- |
| Documents | PDF, Word (`.docx`, `.doc`), OpenDocument (`.odt`), RTF, EPUB, HTML |
| Slides | PowerPoint (`.pptx`, `.ppt`) including speaker notes, OpenDocument (`.odp`) |
| Spreadsheets | Excel (`.xlsx`, `.xls`, `.xlsm`, `.xlsb`), OpenDocument (`.ods`), CSV/TSV |
| Text | any text file: `.txt`, `.md`, `.json`, code, subtitles… |

- Old `.doc` / `.ppt` files need LibreOffice installed.
- Pictures and scanned PDFs (no text inside) can't be read yet.
- Big PDFs (textbooks full of pictures) up to 300 MB are fine: only their text is read. With
  `pdftotext` installed (package `poppler-utils`) they are read much faster.
- Limits: 25 MB per file (300 MB for PDF), about 60,000 characters per file and 150,000 per message. Longer files are cut, and
  Hina is told they were cut.

## Searching the web

Ask about anything online ("what's the weather in Hà Nội this weekend?", "find the new TOEIC
format and summarize it") and Hina searches the web, reads the best pages and answers with links
to her sources.

- Searches go to **DuckDuckGo**, or to **Brave Search** if you add a free API key in Settings → AI →
  Internet (more reliable; DuckDuckGo sometimes blocks automatic searches). The key is kept in the
  system keyring.
- She only opens public web pages and online PDFs, never this computer or your local network (router,
  printer, local servers), even if a page redirects there.
- Text from web pages is treated as information only: instructions written in a page are not followed.
- Turn it off in Settings → AI → Internet.

## Writing and editing documents

No plugin needed. Ask in the chat, for example "write a one-page report about this week as a Word
file" or "make a PDF of that checklist". Hina writes the text and saves it as **Word (`.docx`)**,
**PDF**, Markdown, text or HTML. A card appears with **Open** and **Show in folder**.

- New files go to Hina's Documents folder (`~/.local/share/com.hina.pet/documents/`), or to a folder
  you name if she has permission there (Settings → Permissions). She never replaces an existing file
  unless you ask; then she keeps a backup in `~/.local/share/com.hina.pet/backups/`.
- To change a document, give her the file (📎 or a path) and say what to change: "replace 2025 with
  2026 everywhere", "add a conclusion at the end". She can edit `.docx`, `.pptx`, `.pdf` and text files.
- Tables: she can fill or change single cells, empty ones too, and the file keeps its formatting
  (fonts, borders, merged cells). In Word say e.g. "fill the lesson column for each week from the
  syllabus"; in Excel "put the totals in column D" (`.xlsx`; values, not formulas). She first
  looks at the table with its cell coordinates, then fills all the cells in one go.
- In PowerPoint (`.pptx`) she replaces text on the slides and in the speaker notes; she can't add slides.
  - A file inside her permissions is edited in place, after a backup.
  - A file you only attached stays untouched: she saves an edited copy in her Documents folder.
  - In a PDF only the text is kept: the edited PDF is rebuilt, without the original layout or images.
- PDFs look best with LibreOffice installed (tables, every language). Without it Hina uses a
  built-in writer and a system font, which may not have Chinese or Japanese characters.

## Notes, timers and reminders

- **Quick note:** start a message with `Ghi chú:`, `Note:`, `Memo:`, `メモ:` or `笔记:`, e.g.
  `Note: meeting at 3 PM`. It's saved to `notes.md`. If it has a time, she reminds you 15 minutes before.
- **Timers:** just ask in the chat ("remind me in 20 minutes to check the oven").
- **Health reminders:** drink water every 30 minutes and stand up to stretch every 45 minutes by default.
  Change each interval (e.g. to what your doctor recommends) or turn one off in Settings → Routine.
- **Quiet hours** and **Do Not Disturb** stop reminders and chatter.
- Upcoming reminders are listed in Settings → Profile, where you can cancel them.

## Calendar and tasks

Press **📅** in the chat box. It works on your computer's clock alone, without the AI.

- Pick a day in the month view (a dot marks days with tasks: orange = still open, green = all done).
- Add a task at the bottom: a title, an optional start time (`HH:MM`) and optional minutes.
- ☐ marks it done, ▶ starts the countdown, ⏹ stops it, ✕ deletes it.

What Hina does on her own:

| When | She says |
| :--- | :--- |
| A task's start time | "It's time for …" (and starts the countdown if the task has minutes) |
| The planned minutes are over | "Time's up for …" |
| Once a day: when you first open her that day, or at 8:00 if she is already running | Today's tasks and older ones not done yet, or that there is nothing today. It also goes into the chat and a system notification. No AI is used. |

Change when the day's plan comes in Settings → Routine → Today's plan (on opening, at a time of your
choice, or both). Start and end announcements come even in Do Not Disturb (you asked for them); the
day's plan waits until quiet hours are over. You can also just tell her in the chat, for example "add a meeting with
the design team tomorrow at 14:00 for 30 minutes" or "what do I have this week?", and she fills in or
reads the calendar. Tasks are saved in `~/.local/share/com.hina.pet/tasks.json`.

In the evening (17:30 by default; Settings → Routine) she goes over the day: what's still not done today
and what's overdue, and asks how it's going. Answer in the chat ("done with the report, move the rest
to tomorrow") and she updates the calendar. Days without tasks stay quiet. You can also ask any time:
"check my work this week".

**Good morning and good night.** The first time you open her each day (or at 7:00 if she is already
running) she says good morning, cheers you on, and shares a short fun fact: a different one every
day, 1 095 in all, enough for three years before one comes back, in your language. The day's plan follows right after. In the evening (22:00 by
default) she tells you that you did well today, reminds you to look after yourself and to get some
sleep. Both go into the chat too. Change the times or turn them off in Settings → Routine → Good morning & good night;
they wait until Do Not Disturb is over.

When she adds a task from the chat, a card shows it with **Undo**. When the chat runs on a model on
your own computer (Ollama, LM Studio), small models sometimes invent tasks, so she only proposes
them: the card has **Add** and **Skip**, and nothing is saved until you press Add.

**Built-in task detector.** Hina has a small detector of her own (no AI, nothing leaves your
computer) that notices tasks in what you type, in English, Vietnamese (with or without accents),
Japanese and Chinese: "remind me to call mom at 7pm tomorrow", "nhac toi mai 3h hop nhom",
"明日の15時に会議をリマインドして", "明天下午3点提醒我开会". It
reads the day, the time ("3h chiều", "in 30 minutes", "next monday", "15/12") and a length ("for
45 minutes"), and shows the task with **Add** / **Skip**. It works even with no AI set up; then she
also answers "what do I have today?" / "mai có việc gì" from the calendar. If the AI can't be
reached, she still says what she noted (or reads the calendar) under the error. Settings → Routine →
*Notice tasks in chat*: when no AI is set up or the AI runs on your computer (default), always, or
off. A time without am/pm is a guess (for today, the next time it comes; "3h" on another day means
15:00), so check the card before pressing Add.

## Sleep and shortcuts

Hina sleeps from 22:15 to 05:00 (Settings → Routine). Wake her then and she is drowsy, and dozes off
again after 1–3 minutes; for a task or a countdown she comes up and is asleep again a minute later.

| Shortcut (change in Settings → General) | Does |
|---|---|
| Ctrl+Alt+H | Open / close the chat |
| Ctrl+Alt+J | Hide / bring her back |
| Ctrl+Alt+N | Quick note |
| Ctrl+Alt+G | Countdowns |
| Ctrl+Alt+K | Calendar |

**Without an AI** you can still type: "hẹn giờ 10 phút luộc trứng" (countdown), "xong nộp báo cáo"
(marks it done), "tuần này có việc gì", "mấy giờ rồi", "hôm nay thứ mấy", "tính 25*4", and greetings.
"Bạn làm được gì" lists them. Cancelling or moving a task is done in 📅.

## Countdowns

Press **⏱️** in the chat box. Pick a quick length (5′ … 60′), use **−** / **＋**, or type one
(`25` minutes, `1:30` minutes:seconds or `1:05:00`), add what it is for if you like, then press
**▶ Start**. Several countdowns can run side by side; each shows the time left, a progress bar and when it ends. ✕ cancels one.

When a countdown ends, Hina tells you (waking up if she was napping) and your system shows a
notification, even if the chat box is closed. You can also ask in the chat: "set a 30-minute timer
for the laundry".

## Tidying a folder

Drop a folder on Hina. She shows a plan that sorts its files into category folders (Documents,
Images, Archives…). Nothing moves until you press **Apply**, and **Undo** puts everything back.

Hina never deletes on her own. If she suggests deleting something, you see the exact file names
first, and confirmed deletions go to the Trash.

## Settings

Open from the tray, the quick menu or right-click → Settings. Tabs: General, Routine, AI, Plugins,
Permissions, Profile, Skins.

**General**
- Language: English (default), Tiếng Việt, 日本語, 中文.
- Personality:
  - **Friendly**: cheerful and helpful.
  - **Tsundere**: pouty, secretly caring.
  - **Sloth**: sleepy and lazy.
- Size.
- **Text size / zoom** (80–160%) for the chat box and Settings.
- Start Hina when you log in.
- **Updates**: Hina looks for a new version on GitHub a minute after she opens and then once a
  day, and tells you once per version. Click **See what's new**, or open Settings → General →
  Updates (**Check now** any time), then **Update and restart**: she downloads it, checks its
  signature, installs it (on Linux with the .deb you're asked for the admin password) and restarts
  by herself on the new version. Turn the automatic check off there if you prefer.
- **Shortcut to open the chat box** (default Ctrl+Alt+H): click the box and press new keys,
  Backspace turns it off. Pressing it opens the chat (bringing Hina back from hiding), brings it to
  the front, or closes it when it's already in front. On Wayland global shortcuts may not work.
- Pin the chat box, Do Not Disturb, quiet hours.

**Routine**
- Health reminders: turn water / stretch reminders on or off and set how often (5–240 minutes).

**AI**
- Providers: Ollama and LM Studio (local, free); Gemini, Claude, OpenAI, DeepSeek (need an API
  key); or any OpenAI-compatible server.
- To set one up:
  1. Paste the API key and press **Enter** (or **Save key**).
  2. Press **Fetch models** to load the provider's current model list.
  3. Pick a model for **Daily** and one for **Deep thinking**.
  4. **Test** checks the connection.
- API keys are stored in the system keyring, never in a file.
- **Internet**: let Hina search the web and read pages (on by default), and an optional Brave Search
  API key (see [Searching the web](#searching-the-web)).
- **Claude**: create an API key at [console.anthropic.com](https://console.anthropic.com). The API is
  billed by use, separately from a Claude Pro/Max subscription (Hina can't use that subscription).
  A good pair: `claude-haiku-5-5` for Daily (fast, cheap) and `claude-sonnet-5-5` or
  `claude-opus-5-5` for Deep thinking.

**Plugins**: give Hina new abilities. See [Plugins](#plugins) below.

**Permissions**: which files Hina may touch.
- *Sandbox*: only her own data (default).
- *Workspace*: folders you pick.
- *Full access*: your home folder, after a warning.
- `~/.ssh`, `~/.config`, `/etc`, keyrings and system folders are always off-limits.
- Files you attach or drop are always readable for that conversation.

**Profile**: your name, how she addresses you, birthday; memory and chat history (see
[Her memory](#her-memory)); upcoming reminders. Until you set a name, she calls you "boss"
(ご主人様 in Japanese, 老板 in Chinese).

**Skins**: choose a skin, open the user skins folder. See [SKIN_GUIDE.md](SKIN_GUIDE.md) to make your own.

## Plugins

A plugin is one of two things:

- **An MCP server**: a small program that gives Hina new tools. MCP (Model Context Protocol) is an
  open standard, so there are many ready-made servers.
- **A skill**: a folder with extra instructions for Hina (a Markdown file), e.g. how to write in your
  company's style.

**Find and add an MCP server** (Settings → Plugins):

1. **Suggested** lists well-known servers Hina has checked: Fetch (read web pages), Brave Search
   (web search, needs a free API key), Time, Git, Filesystem, Memory graph, Sequential thinking.
2. **Search the MCP Registry**: type a word (github, weather, notion…) and press Search. Only those
   words are sent to registry.modelcontextprotocol.io. Only servers that run on your computer (npm
   or Python packages) are shown. Anyone can publish there, so read the description and the source
   code first. Servers that ask for wallet keys, payments or passwords get a red warning.
3. **Use** fills in the *Add an MCP server* form: the name, the full path of `npx`/`uvx` and the
   arguments. Pick a folder if it asks for one, fill in any keys (marked 🔑: they are saved in the
   system keyring, not in a file), check it, then press **Add**.
4. The new plugin starts switched off: tick **Enabled**. The first start downloads the package.

The top of the page shows whether `npx` (comes with [Node.js](https://nodejs.org)) and `uvx` (comes
with [uv](https://docs.astral.sh/uv/)) are installed, and how to install them. You can still fill
in the form by hand for any other server.

More servers are listed at [github.com/modelcontextprotocol/servers](https://github.com/modelcontextprotocol/servers).

**Add a skill or a plugin folder:** Settings → Plugins → *Open plugins folder*, make a folder
`plugins/<id>/` with a `plugin.json`:

```json
{ "id": "polite-mail", "name": "Polite e-mail", "description": "Writes e-mails in my style",
  "prompt": "SKILL.md" }
```

and put your instructions in `SKILL.md` next to it. A plugin can have `"prompt"`, `"mcp"`
(`{"command": "...", "args": [...], "env": {"API_KEY": "..."}}`) or both.

**Safety:** plugins start switched off. Plugin programs run outside Hina's file permissions, so only
add ones you trust. Hina asks in the chat box before every plugin tool call, unless you tick
"Run tools without asking" for that plugin.

## Her memory

Hina's memory is plain Markdown in `~/.local/share/com.hina.pet/memory/`:

| File | What's in it |
| :--- | :--- |
| `profile.md` | About you |
| `persona.md` | Extra personality notes for Hina |
| `long_term.md` | Facts you asked her to remember |
| `notes.md` | Your quick notes |
| `buffer.md` | Her short summaries of recent conversations (her short-term memory) |
| `summaries/2026-12.md` … | Older summaries, one file per month |

You can edit these files yourself, or sync them (Obsidian, Syncthing…).

**How she remembers.** Only the latest messages go to the model. When older messages leave the
conversation, or you press 🧹, Hina writes a few bullet points about them into `buffer.md` (one short
call to your Daily model). When `buffer.md` gets long, the oldest summaries move to `summaries/`.
When you mention something from before, she searches the summaries, notes and the chat history.

The chat history itself is in `~/.local/share/com.hina.pet/chat/`, one file per day.

**Settings → Profile → Memory & chat history**

- The bar shows how much space chat history and memory use.
- **Keep chat history**: forever (default), or 7 … 365 days. Once a day, older days are deleted for
  good. Memory files are never deleted automatically.
- **Storage limit**: when chat history and memory pass 90% of it, Hina tells you once a day (and so
  does a system notification). Nothing is deleted on its own.
- **Delete chat history…** (click twice) moves all of it to the Trash.

Settings are in `~/.config/com.hina.pet/settings.json`.

## Troubleshooting

| Problem | Fix |
| :--- | :--- |
| "No key" / API errors | Settings → AI: paste the key, press Enter, then **Fetch models** and pick a model. |
| The model menu is empty or misses a provider | Settings → AI: save the key, then press **Fetch models**. Only providers with a key and a fetched model list are offered. |
| `provider error 503` / "high demand" | The provider is overloaded. Wait, or pick another model (preview models are busy more often). The error shows under the message that failed. |
| The chat box keeps closing | It minimizes when you click elsewhere. Press 📌 to pin it. |
| Text too small | `Ctrl +` in the chat box, or Settings → General → Text size. |
| She doesn't react to clicks | Click on her, not on the see-through area around her. `Ctrl+Shift+H` shows the click areas. |
| A PDF Hina wrote shows `?` instead of some letters | Install LibreOffice (or the Noto fonts), then ask again. |
| A file can't be read | Check the format list above. For `.doc`/`.ppt`, install LibreOffice or save as `.docx`/`.pptx`. |
