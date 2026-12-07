# PROJECT SPECIFICATION: AI AGENT HINA (PROJECT HINA)

> **Document Purpose:** A comprehensive specification consolidating all concepts, features, behavioral states, security guardrails, and visual asset guidelines for **Project HINA**. All source code has been omitted to serve as a clean foundation for a complete ground-up rebuild (V2).

## 1. Overview & Project Identity

* **Name:** Hina (Project HINA).
* **Product Positioning:** A standalone, open-source Desktop Pet & AI Agent application, designed to evolve into a **Desktop Omnipresent Node** (a persistent, lightweight AI touchpoint across the desktop environment).
* **Target Platform:** Optimized for Linux Mint (Cinnamon), ultra-lightweight with minimal resource consumption.
* **Planned Language Support (i18n):** **Vietnamese, English, Japanese, and Chinese** (covering UI localization, system prompts, and persona dialogues).
* **Core Conceptual Architecture:**
  * **Application Layer:** Tauri 2 architecture (Rust Backend for OS operations, file management, and timers + Web Frontend for character rendering and chat UI).
  * **AI Brain (Cloud & Local):** Flexible, provider-agnostic architecture supporting both **Cloud AI APIs** (e.g., Gemini, Claude, OpenAI, DeepSeek) and **Local AI** runtimes (e.g., Ollama, LM Studio, llama.cpp / OpenAI-compatible local endpoints).
  * **Long-Term Memory:** **Markdown Memory** system—human-readable, transparent, and easy to edit or sync for persistent context and personalization.
* **Core Character Identity (Default Concept):**
  * **Style:** 90s retro chibi anime style, flat colors, clean vector-like linework, Chibi 1:2.5 proportion.
  * **Default Concept:** **Blue-haired Maid** *(mặc hầu gái, tóc xanh)*.
  * **Key Visual Traits:** Wavy blue hair with an ahoge, deep blue eyes, wearing a classic maid outfit.

## 2. UI & Interactive Experience (UI/UX)

### 2.1. Window & Display Configuration

* **Floating Frameless Window:** Fully transparent background, borderless, Always-on-top, and freely draggable anywhere on the screen.
* **Dynamic Scaling:** Users can zoom/resize the character (from ~100px up to 1000px) via mouse scroll or Settings without breaking aspect ratios or losing image sharpness.
* **Chat Window Management:** Supports 2 display modes—anchored directly to Hina like a speech bubble, or detached to a screen corner to avoid obstructing the workspace.
* **Notifications & Do Not Disturb:** Uses native OS notifications, integrated with a **Do Not Disturb** mode (manual toggle or schedule-synced).

### 2.2. Mouse Interactions & Hitbox Calibration

* **Skin-Calibrated Hitbox System:** Instead of fixed hardcoded ratios, transparent interactive zones (**Head** and **Body**) are **measured and aligned directly to the actual skin artwork**. Each skin defines its own head and body bounding areas so clicks remain accurate across different outfits, poses, and zoom levels.
* **Left Click (Single Click):**
  * *Click on Head zone:* Triggers **Petting** state.
  * *Click on Body zone:* Triggers **Tickled** state (laughing, startled, or annoyed depending on persona).
* **Left Click (Double Click):** Opens a **Floating Action Menu** around Hina for quick actions (e.g., Quick Chat, Quick Note, Toggle Hide). *(Note: Voice/Microphone actions are currently omitted/deferred).*
* **Right Click:** Opens the system Context Menu with 3 primary options:
  * **Hide:** Switches to **Peek-a-boo** mode—Hina hides along the screen edge, occasionally peeking out, and only emerges for notifications or alarms.
  * **Settings:** Opens the configuration panel (AI Providers/Local AI, Permissions, Language, Persona, Size, User Profile).
  * **Close Pet:** Completely exits the application.

### 2.3. Initial Onboarding Flow

* Upon first-time AI configuration, Hina automatically greets the user, asks for their **Name, Gender, and Birthday**, and stores this profile in Markdown Memory for personalized addressing and automatic birthday events.

## 3. Persona System & State Matrix

Hina operates on a **State Machine** synchronized with smooth motion to align expressions, gestures, and conversational tone across 3 core personas:

1. **Default — Friendly / Cute:** Cheerful, attentive, and enthusiastically supportive.
2. **Tsundere:** Cold or prickly on the outside, caring on the inside; prone to blushing, glaring, and denying her affection.
3. **Sloth (Lazy):** Sleepy, laid-back, prioritizes napping and lounging, yet still gets work done when called upon.

### Persona Response Matrix

| State | Default (Friendly) | Tsundere | Sloth (Lazy) |
| :--- | :--- | :--- | :--- |
| **Peek-a-boo** *(Hidden at edge)* | Occasionally peeks out curiously, waddling along the edge. | Turns her back, peeking with half an eye, occasionally huffing (*"hứ"*). | Fast asleep (Zzz), rolling around, or scrolling on her phone. |
| **User Chat** *(User is typing)* | Nods along with bright, attentive eyes. | Crosses arms with a *"sao lại hỏi nữa"* look, yet still nods. | Yawning continuously with half-closed eyes, nodding lazily. |
| **Thinking** *(Awaiting AI response)* | Shows `...` bubble, hand resting on chin. | Shows `...` bubble, looks away while stealing glances. | Shows `...` bubble, lying flat on the floor with eyes half-shut. |
| **Speaking** *(Replying)* | Mouth moving, waving hands with lively gestures. | Pouting, talking while looking away. | Talking mid-yawn with sluggish gestures. |
| **Petting** *(Click Head)* | Smiling with eyes closed, floating hearts appear. | Blushing, saying *"Đừng có xoa đầu!"*, while visibly pleased. | Eyes closed enjoying it, purring softly (*"ư ử"*). |
| **Tickled** *(Click Body)* | Giggling, squirming away, musical notes appear. | Startled, frowning, turning away in protest with blushing cheeks. | Rolls away, muttering *"Để yên cho ngủ..."*, covering face with a pillow. |
| **Double Click** *(Quick Menu)* | Wide-eyed surprise, small hop, hands ready to assist. | Flips hair, crosses arms with a *"Có chuyện gì nói mau"* look. | Sits up slowly, scratching head, still half-asleep. |

## 4. Natural Rhythm, Events & Health Reminders

To make Hina feel genuinely "alive" alongside the user's daily routine, her appearance and actions dynamically adapt to real-time schedules.

### 4.1. Time-Based Skins

The system reads local OS time to automatically shift outfits and moods:

* **Early Morning (06:00 – 06:59) — "Just Woke Up":**
  * *Friendly:* Pajamas, slightly messy hair, stretching and yawning good morning.
  * *Tsundere:* Bedhead, grumpy about being woken up, hugging a pillow while glaring.
  * *Sloth:* Eyes still shut, nodding off, drooping ahoge.
* **Work Hours (07:00 – 17:59) — "Active":**
  * Default neat outfit (**Blue-haired Maid**), maintaining a focused, supportive demeanor.
* **Relaxation Hours (18:00 – 20:59) — "Unwinding":**
  * *Friendly:* Comfortable homewear, holding a cup of tea or coffee.
  * *Tsundere:* Oversized cardigan/shirt, reading a book.
  * *Sloth:* Sprawled on the floor under a light blanket, browsing her phone.
* **Late Night (21:00 – 05:59) — "Bedtime":**
  * *Friendly:* Pajamas with a nightcap; after 23:00 transitions to sleepy, nodding off.
  * *Tsundere:* Sleepy yet stubbornly staying awake (*"Chưa ngủ sao... tôi không có đợi cậu đâu"*).
  * *Sloth:* Tucked completely into a sleeping bag or snoring (Zzz).

### 4.2. Spontaneous Idle Actions (Weighted Random)

After 1–3 minutes of inactivity, Hina randomly selects an idle action lasting 5–10 seconds before returning to her resting state. Selection uses normalized relative weights per persona:

| Idle Action | Default (Friendly) | Tsundere | Sloth (Lazy) |
| :--- | :---: | :---: | :---: |
| Jump rope / Light exercise | 20% | 5% | 1% |
| Watering plants / Playing instrument | 20% | 10% | 5% |
| Browsing phone | 10% | 30% *(scrolling, smirking)* | 30% *(lying on back)* |
| Looking around / Daydreaming | 20% | 20% | 10% |
| Snacking | 20% | 15% | 30% |
| Dozing off / Lounging | 10% | 20% *(pretending to sleep)* | 90% *(highest weight)* |

*(Implementation Note: Normalize raw weights into probabilities automatically in the engine).*

### 4.3. Special Event Skins

* **User's Birthday:** Matches system date against the saved birthday. Hina wears party attire, holds a cake, displays a celebratory message, and triggers a confetti effect.
* **Holidays:** Matches a configurable holiday list to swap outfits and greetings:
  * *Christmas (Dec 24–25):* Santa hat / reindeer headband / red cape holding a gift box.
  * *Tết Nguyên Đán (Lunar New Year):* Traditional Áo dài or festive mini tunic.
  * *Halloween:* Bat ears, holding a pumpkin lantern.

### 4.4. Health & Wellness Reminders

A background timer runs every 30–45 minutes; each reminder lasts ~20 seconds with a visual animation and chat bubble before returning to normal:

* **Hydration Reminder:**
  * *Friendly:* Drinks water happily, wipes mouth, and gently reminds the user.
  * *Tsundere:* Pushes a glass of water toward the screen (*"Uống đi cho đỡ khô, không phải tôi quan tâm đâu!"*).
  * *Sloth:* Slowly sips water through a straw while lying down.
* **Stretch / Posture Reminder:**
  * *Friendly:* Stands up, stretches both arms high, swaying refreshingly.
  * *Tsundere:* Stretches and glares (*"Ngồi lâu vậy không thấy mỏi à, đứng lên đi!"*).
  * *Sloth:* Rolls over, half-heartedly stretches an arm, then flops back down.

### 4.5. Phase 2 Expansion: Interruptive Mode

* **Default / Non-Intrusive Mode:** Hina stays in place and displays a gentle reminder bubble.
* **Interruptive Mode (Future):** Interacts with OS window positioning so Hina actively moves to the center of the screen, drops down from the top edge, or runs along the borders to force a break.

## 5. Agent Capabilities & Memory

*(Note: Voice capabilities — TTS and STT — are intentionally excluded from the current scope and deferred for future consideration).*

### 5.1. AI Connectivity (Cloud APIs & Local AI)

* **Cloud AI APIs:** Configurable support for multiple external providers (Gemini, Claude, OpenAI, DeepSeek, etc.) with customizable API keys, base URLs, and model selection.
* **Local AI Integration:** Native support for local inference servers (Ollama, LM Studio, llama.cpp, or any OpenAI-compatible local endpoint), allowing completely private, zero-cost, and offline AI operation.
* **Flexible Routing:** Users can switch models on the fly or assign lightweight/local models for casual chat and stronger cloud models for complex document analysis.

### 5.2. File Management & Processing (Rust Backend)

* **Document Reading & Summarization:** Drag and drop TXT or PDF files directly onto Hina -> switches to `Thinking` -> extracts text and summarizes via the active AI model -> displays the result.
* **Folder Organization & Cleanup:** Executed strictly through the Rust backend. Every move/rename operation **must be logged** to power a one-click **Undo** button in the UI in case of misclassifications.

### 5.3. Quick Notes & Automatic Timers

* Supports natural language commands (e.g., *"Ghi chú: Chiều nay họp lúc 3h"* or *"Note: Meeting at 3 PM today"*).
* Hina appends the entry to a Markdown notes file (`notes.md`) and automatically extracts timestamps to schedule background Rust timers (e.g., triggering a 15-minute advance reminder at 2:45 PM).

### 5.4. Long-Term Memory & Offline Mode

* **Markdown Memory:** Stores user profiles, preferences, long-term memories, and notes in plain Markdown files, making them easy to inspect, edit, and sync (e.g., via Obsidian/Syncthing).
* **Offline Mode:** If internet connectivity or a Cloud API fails (and no Local AI is active), Hina displays a "Disconnected" expression and pauses cloud chat, while **keeping Timers, Health Reminders, and Local File Operations fully functional**.

## 6. Permission System & Security Guardrails

Because Hina is a standalone desktop application capable of interacting with the local filesystem, security is enforced across 3 explicit tiers in the **Permissions** settings tab:

### 6.1. Three File Access Tiers

1. **Tier 1 — Sandbox (Default):** Fully isolated; read/write access is restricted strictly to the application's own App Data directory.
2. **Tier 2 — Workspace Scoped (Recommended):** Read/write access is granted only to specific directories manually selected by the user via the OS folder picker (e.g., `Downloads` or a dedicated Workspace folder).
3. **Tier 3 — Full Access (High Risk):** Grants access across the user's `Home` directory for broad file search/organization. Requires an explicit risk warning dialog and user confirmation before enabling.

### 6.2. Mandatory Security Guardrails

* **Backend-Enforced Access Control:** The WebView frontend must never read/write files directly; every request is validated and path-checked by the Rust backend.
* **Hard Blacklist:** Even under Tier 3, the backend permanently blocks access to sensitive paths:
  * SSH keys (`~/.ssh`)
  * System/App configurations (`~/.config`)
  * OS system configurations (`/etc`)
  * Agent/Harness system data (`~/.dsh`)
* **Human-in-the-Loop for Deletion:** Hina **must never delete files automatically**. Any deletion request must trigger a confirmation popup listing exact file names/counts and execute only after explicit user approval.

## 7. Skin System & Visual Assets

The visual system follows a **Plug-and-Play** philosophy: dropping properly named assets and their metadata into the skin directory allows the app to load them automatically without modifying core logic.

### 7.1. Sprite Sheet Architecture Options

Two sprite sheet approaches were explored in earlier drafts; V2 should standardize on one (or a hybrid):

| Criteria | Option A: Unified Skin Sheet | Option B: Per-State Animation Sheets |
| :--- | :--- | :--- |
| **Organization** | Folders by outfit theme (`default`, `pajamas`, `events`); files named `[theme]_[persona].png`. | Folders by persona (`default`, `tsundere`, `sloth`, `events`, `reminders`); files named `hina_[persona]_[state].png`. |
| **Frame Structure** | Single horizontal strip of **6 core states** (`idle`, `thinking`, `speaking`, `sleeping`, `petting`, `tickled`). | Each file is a horizontal strip of **2–5 animation frames** (blinking, swaying, snacking, squirming, etc.). |
| **Scaling Mechanism** | **Dynamic Percentage Scaling** (frame shifting by percentage), resolution-independent. | Uniform frame dimensions (e.g., 200x200px or 300x300px) stepped through as sprite animations. |
| **Trade-offs** | Fast to produce, easy to scale to 2K/4K, ideal for MVP; relies on CSS/engine motion for liveliness. | Lively 2D-game-like animations; significantly higher artwork production effort. |

*(Lottie JSON remains an optional alternative for vector-based skins).*

### 7.2. Technical Standards & Skin-Calibrated Hitboxes

* **Format:** `.png` with a fully transparent background.
* **Recommended Resolution:** Minimum 300x300px per frame; **500x500px** or **600x600px** per frame recommended for 2K/4K displays to prevent blurring when zoomed.
* **Hitbox Calibration Standard:** Rather than forcing artwork into a rigid 50/50 vertical split, each skin package will include **measured hitbox coordinates** (e.g., percentage-based bounding boxes for `head` and `body` calibrated to the actual sprite). This guarantees accurate Petting and Tickling detection regardless of pose, hat, or outfit silhouette.

### 7.3. Character Consistency Guidelines

* **Base Body Method (Recommended for manual drawing):** Create a single proportioned base body and separate layers for Eyes, Hair, Expressions, and Outfits to maintain 100% consistency.
* **AI-Assisted Generation:** Lock core visual descriptors (blue wavy hair, ahoge, classic maid outfit) alongside character reference tools.

### 7.4. Sample Skin Concepts

* **Default Skin (Blue-haired Maid — 6 core expressions):** 90s retro chibi anime girl with wavy blue hair, ahoge, and a classic maid outfit. Expressions: gentle smile (`idle`), hand on chin (`thinking`), talking (`speaking`), eyes closed sleeping (`sleeping`), overjoyed while petted (`petting`), startled/giggling when tickled (`tickled`).
* **Tsundere Pajamas Skin:** Oversized cute pajamas with a nightcap; prickly/blushing expressions across all 6 states.
* **Christmas Event Skin:** Red Santa cape layered over the default maid outfit, reindeer antler headband on her blue hair, holding a small gift box.

### 7.5. Phased Asset Rollout (MVP Agile)

1. **Phase 1 (Core MVP):** Build **only 1 default skin (Blue-haired Maid — Friendly)** to complete the window engine, drag-and-drop, calibrated hitboxes, state machine, and AI connectivity.
2. **Phase 2 (Persona Expansion):** Add the **Tsundere** and **Sloth** default maid skins once persona switching is live.
3. **Phase 3 (Living Desktop):** Gradually add Pajamas, Homewear, Health Reminder poses, and Holiday/Birthday skins.

## 8. V2 Rebuild Decision Checklist

Key architectural decisions to lock in before writing code for V2:

1. **Core Balance (Pet vs. Omnipresent Agent):** Define the priority split between *desktop pet charm* (animations, skins, reminders) and *Desktop Omnipresent Node* utility (work assistant, clipboard/context awareness, multi-tasking, Markdown/Obsidian integration).
2. **AI Brain & Memory Architecture:** Finalize the **Markdown Memory** folder schema (user profile, long-term memory, summaries, notes) and build a unified **Cloud API + Local AI** adapter layer from day one.
3. **Animation & Hitbox Schema:** Choose between Option A, Option B, or a hybrid sprite system, and define the skin metadata format (e.g., `skin.json`) that stores measured `head` and `body` hitbox coordinates per skin.
4. **Multi-Language (i18n) Architecture:** Structure UI strings, persona system prompts, and reminder templates cleanly for **Vietnamese, English, Japanese, and Chinese** from the start.
5. **Decoupled Core Engine & Skills/Tools:** Design agent capabilities (PDF reading, folder cleanup, notes, timers) as modular Tools/Skills bound directly to the Rust permission layer so new abilities can be added without bloating the core engine.