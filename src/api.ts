/** Typed wrappers around Rust commands and events. */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";

export interface ProviderConfig {
  id: string;
  kind: "openai" | "anthropic";
  name: string;
  baseUrl: string;
  model: string;
  needsKey: boolean;
  models: string[];
}

export interface Settings {
  language: string;
  persona: string;
  skin: string;
  size: number;
  position: [number, number] | null;
  chatPinned: boolean;
  chatDeep: boolean;
  chatSize: [number, number] | null;
  /** Text / zoom for the chat box and Settings, 1 = 100%. */
  uiZoom: number;
  routeCasualModel: string | null;
  routeHeavyModel: string | null;
  dnd: boolean;
  quietHoursEnabled: boolean;
  quietStart: number;
  quietEnd: number;
  /** Master switch for health reminders. */
  reminders: boolean;
  waterReminder: boolean;
  /** Minutes between "drink water" reminders. */
  waterMinutes: number;
  stretchReminder: boolean;
  /** Minutes between "stand up and stretch" reminders. */
  stretchMinutes: number;
  /** Seconds [min, max] per idle activity, plus "gap" (rest between activities). */
  idleTiming: Record<string, [number, number]>;
  providers: ProviderConfig[];
  routeCasual: string | null;
  routeHeavy: string | null;
  tier: number;
  workspaceFolders: string[];
  tier3Acknowledged: boolean;
  enabledPlugins: string[];
  autoApprovePlugins: string[];
  /** Hina may search the web and read web pages. */
  webAccess: boolean;
  /** Hina was hiding when the app closed (she starts hidden). */
  hidden: boolean;
  /** Start Hina when the user logs in. */
  startAtLogin: boolean;
  /** Global shortcut for the chat box, e.g. "Ctrl+Alt+H"; "" = none. */
  chatHotkey: string;
  hideHotkey: string;
  noteHotkey: string;
  timerHotkey: string;
  taskHotkey: string;
  /** Hide mode: icon size in px, screen corner, and opacity (0.2–1). */
  hideIconSize: number;
  hideCorner: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  /** Timer / task time while hiding: come out, or only a system notification. */
  hiddenAlerts: "popup" | "notify";
  /** Her sleep hours, "HH:MM". */
  sleepStart: string;
  sleepEnd: string;
  hideOpacity: number;
  /** Read today's tasks when Hina is first opened each day. */
  agendaAtStart: boolean;
  /** …and at this time ("HH:MM"); null = no fixed time. */
  agendaTime: string | null;
  /** Evening review of unfinished tasks at this time ("HH:MM"); null = off. */
  reviewTime: string | null;
  morningAtStart: boolean;
  morningTime: string | null;
  nightTime: string | null;
  taskDetect: "auto" | "always" | "off";
  /** Look for new versions on GitHub (soon after launch, then daily). */
  autoUpdate: boolean;
  /** Newest version Hina already told the user about. */
  updateNotified: string | null;
  /** Delete chat history older than this many days; 0 = keep it all. */
  historyDays: number;
  /** Warn when chat history + memory pass 90% of this many MB. */
  storageLimitMb: number;
}

export interface PluginEnvVar {
  name: string;
  description: string;
  required: boolean;
  /** Kept in the system keyring. */
  secret: boolean;
}

/** An MCP server that can be added (Hina's list or the public MCP Registry). */
export interface PluginCandidate {
  name: string;
  source: string;
  description: string;
  repository: string;
  runtime: "npx" | "uvx";
  package: string;
  args: string[];
  env: PluginEnvVar[];
  curated: boolean;
  danger: boolean;
}

export interface PluginInfo {
  manifest: { id: string; name: string; description: string; version: string; prompt?: string; mcp?: { command: string; args: string[] } };
  dir: string;
  enabled: boolean;
  autoApprove: boolean;
  status: string;
  tools: string[];
}

export interface ConfirmRequest {
  token: string;
  plugin: string;
  tool: string;
  args: unknown;
}

export interface Profile {
  name: string;
  gender: string;
  birthday: string;
  address: string;
}

export interface Rhythm {
  period: "wake" | "active" | "relax" | "bedtime";
  hour: number;
  event: string | null;
  dnd: boolean;
}

/** A file attached to the next chat message (already granted read access). */
export interface Attachment {
  path: string;
  name: string;
  ext: string;
  bytes: number;
}

/** One line of the chat log. "divider" = 🧹 started a new conversation. */
export interface ChatEntry {
  role: "user" | "assistant" | "divider" | "error";
  text: string;
  /** ISO time it was sent. */
  at: string;
  /** For errors: offline, config, auth, permission, file… */
  kind?: string;
}

export interface StorageInfo {
  chatBytes: number;
  memoryBytes: number;
  limitBytes: number;
  chatDays: number;
}

/** A document Hina wrote or edited (shown as a card with Open / Show in folder). */
export interface OutputFile {
  path: string;
  name: string;
  action: "created" | "edited";
}

export interface OrganizePlan {
  id: string;
  folder: string;
  moves: { from: string; to: string }[];
  summary: [string, number][];
}

export interface PendingDelete {
  token: string;
  names: string[];
  totalBytes: number;
}

/** A task in the calendar (see src-tauri/src/tasks.rs). */
export interface Task {
  id: string;
  title: string;
  /** YYYY-MM-DD */
  date: string;
  /** HH:MM */
  time: string | null;
  minutes: number | null;
  note: string;
  done: boolean;
  startedAt: string | null;
  announcedStart: boolean;
  announcedDue: boolean;
}

export type TaskEvent =
  | { kind: "start"; title: string; minutes: number | null }
  | { kind: "due"; title: string }
  | { kind: "agenda"; titles: string[]; overdue: number }
  | { kind: "review"; open: string[]; done: number; overdue: number }
  | { kind: "morning" }
  | { kind: "night" };

export interface Timer {
  id: string;
  at: string;
  label: string;
  eventAt: string | null;
  /** Set for countdowns (⏱️ panel): when it started. */
  started: string | null;
}

export interface ChatError {
  kind: "offline" | "config" | "auth" | "permission" | "file" | "other";
  message: string;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch: Partial<Settings>) => invoke<Settings>("update_settings", { patch }),
  setPetSize: (size: number) => invoke<Settings>("set_pet_size", { size }),
  previewPetSize: (size: number) => invoke<void>("preview_pet_size", { size }),
  setTier: (tier: number, acknowledged: boolean) => invoke<Settings>("set_tier", { tier, acknowledged }),
  addWorkspaceFolder: () => invoke<Settings>("add_workspace_folder"),
  removeWorkspaceFolder: (path: string) => invoke<Settings>("remove_workspace_folder", { path }),
  permissionInfo: () => invoke<{ blacklist: string[]; appData: string; home: string }>("permission_info"),
  setHitRects: (rects: number[][]) => invoke("set_hit_rects", { rects }),
  setPeek: (on: boolean) => invoke("set_peek", { on }),
  isPeeking: () => invoke<boolean>("is_peeking"),
  openSettings: (tab?: string) => invoke("open_settings", { tab }),
  setChatOpen: (open: boolean) => invoke("set_chat_open", { open }),
  dragStart: () => invoke("drag_start"),
  frontendLog: (level: string, message: string) => invoke("frontend_log", { level, message }),
  dragEnd: () => invoke("drag_end"),
  isChatOpen: () => invoke<boolean>("is_chat_open"),
  refreshModels: (providerId: string) => invoke<Settings>("refresh_models", { providerId }),
  listPlugins: () => invoke<PluginInfo[]>("list_plugins"),
  setPluginEnabled: (id: string, enabled: boolean) => invoke("set_plugin_enabled", { id, enabled }),
  setPluginAutoApprove: (id: string, on: boolean) => invoke<Settings>("set_plugin_auto_approve", { id, on }),
  restartPlugin: (id: string) => invoke("restart_plugin", { id }),
  createMcpPlugin: (
    name: string,
    command: string,
    args: string[],
    env: Record<string, string> = {},
    secrets: Record<string, string> = {},
    description?: string,
  ) => invoke<string>("create_mcp_plugin", { name, command, args, env, secrets, description }),
  pluginSuggestions: () => invoke<PluginCandidate[]>("plugin_suggestions"),
  pluginSearch: (query: string) => invoke<PluginCandidate[]>("plugin_search", { query }),
  pluginRuntimes: () => invoke<{ npx: string | null; uvx: string | null }>("plugin_runtimes"),
  pluginCommand: (runtime: string, pkg: string, args: string[]) => invoke<[string, string[]]>("plugin_command", { runtime, package: pkg, args }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  openUrl: (url: string) => invoke("open_url", { url }),
  openPluginsFolder: () => invoke("open_plugins_folder"),
  answerToolConfirm: (token: string, allow: boolean) => invoke("answer_tool_confirm", { token, allow }),
  quit: () => invoke("quit_app"),
  setApiKey: (providerId: string, key: string) => invoke<boolean>("set_api_key", { providerId, key }),
  webKeyStatus: () => invoke<boolean>("web_key_status"),
  apiKeyStatus: () => invoke<Record<string, boolean>>("api_key_status"),
  listModels: (provider: ProviderConfig) => invoke<string[]>("list_models", { provider }),
  testProvider: (provider: ProviderConfig) => invoke<string>("test_provider", { provider }),
  chatSend: (text: string, files?: string[]) => invoke("chat_send", { text, files }),
  /** Native file picker; the chosen files are granted read access in Rust. */
  pickAttachments: () => invoke<Attachment[]>("pick_attachments"),
  chatHistory: (limit: number) => invoke<{ entries: ChatEntry[]; more: boolean }>("chat_history", { limit }),
  storageInfo: () => invoke<StorageInfo>("storage_info"),
  chatLogSaid: (text: string, notify: boolean) => invoke("chat_log_said", { text, notify }),
  clearChatHistory: () => invoke<number>("clear_chat_history"),
  openOutput: (path: string, reveal: boolean) => invoke("open_output", { path, reveal }),
  openDocumentsFolder: () => invoke("open_documents_folder"),
  chatReset: () => invoke("chat_reset"),
  getProfile: () => invoke<Profile>("get_profile"),
  saveProfile: (profile: Profile) => invoke<Profile>("save_profile", { profile }),
  openMemoryFolder: () => invoke("open_memory_folder"),
  quickNote: (text: string) => invoke<{ saved: boolean; eventAt: string | null; remindAt: string | null }>("quick_note", { text }),
  /** Log something Hina says without the AI (kept in the chat history). */
  notifyUser: (text: string) => invoke("notify_user", { text }),
  chatSay: (text: string) => invoke("chat_say", { text }),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  /** Downloads, installs and restarts Hina (resolves only on failure). */
  updateInstall: () => invoke("update_install"),
  updateJustUpdated: () => invoke<string | null>("update_just_updated"),
  listTimers: () => invoke<Timer[]>("list_timers"),
  cancelTimer: (id: string) => invoke("cancel_timer", { id }),
  startCountdown: (seconds: number, label: string) => invoke<Timer>("start_countdown", { seconds, label }),
  tasksList: () => invoke<Task[]>("tasks_list"),
  taskSave: (task: Task) => invoke<Task>("task_save", { task }),
  taskDelete: (id: string) => invoke("task_delete", { id }),
  taskStart: (id: string) => invoke<Task>("task_start", { id }),
  taskStop: (id: string) => invoke<Task>("task_stop", { id }),
  getRhythm: () => invoke<Rhythm>("get_rhythm"),
  applyPlan: (planId: string) => invoke<{ batch: string; moved: number }>("apply_plan", { planId }),
  discardPlan: (planId: string) => invoke("discard_plan", { planId }),
  undoBatch: (batch?: string) => invoke<number>("undo_batch", { batch }),
  confirmDelete: (token: string) => invoke<number>("confirm_delete", { token }),
  cancelDelete: (token: string) => invoke("cancel_delete", { token }),
  listSkins: () => invoke<{ id: string; name: string; persona: string }[]>("list_skins"),
  openSkinsFolder: () => invoke("open_skins_folder"),
  saveHitbox: (skinId: string, image: string, head: number[], body: number[]) =>
    invoke("save_hitbox", { skinId, image, head, body }),
};

/** Subscribe to a backend event for the component's lifetime. */
export function useEvent<T>(name: string, handler: (payload: T) => void) {
  const ref = useRef(handler);
  ref.current = handler; // always call the latest closure
  useEffect(() => {
    let un: UnlistenFn | undefined;
    let dead = false;
    listen<T>(name, (e) => ref.current(e.payload)).then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  }, [name]);
}

/** Live settings shared across windows. */
/** A newer version on GitHub. */
export interface UpdateInfo {
  version: string;
  current: string;
  notes: string | null;
  date: string | null;
}

/** Download progress while installing an update. */
export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export function useSettings(): Settings | null {
  const [s, setS] = useState<Settings | null>(null);
  useEffect(() => {
    api.getSettings().then(setS);
  }, []);
  useEvent<Settings>("settings://changed", setS);
  return s;
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
