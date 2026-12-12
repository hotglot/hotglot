import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AiPrompt,
  HistoryEntry,
  HotkeyError,
  HotkeyMode,
  KeysStatus,
  Model,
  Settings,
  Translation,
  UpdateInfo,
} from "./types";

export const isTauri = "__TAURI_INTERNALS__" in window;

/** Which window this page is: in a browser preview, `?popup` shows the popup. */
export function windowKind(): "main" | "popup" {
  if (isTauri) return getCurrentWindow().label === "popup" ? "popup" : "main";
  return new URLSearchParams(location.search).has("popup") ? "popup" : "main";
}

export const DEFAULT_SETTINGS: Settings = {
  language: "auto",
  theme: "system",
  target: "",
  second: "en",
  hotkeySelection: "Ctrl+Alt+H",
  hotkeyWindow: "Ctrl+Alt+Shift+H",
  closeToTray: true,
  hardwareAcceleration: false,
  autoCopy: false,
  history: true,
  updates: "daily",
  updateInstall: "ask",
  recentLangs: [],
  engine: "google",
  fallback: "",
  microsoftRegion: "",
  libreUrl: "https://libretranslate.com",
  claudeUrl: "https://api.anthropic.com",
  claudeModel: "claude-opus-5-5",
  openaiUrl: "https://api.openai.com/v1",
  openaiModel: "",
  ollamaUrl: "http://localhost:11434",
  ollamaModel: "",
  aiPrompt: "",
};

// Browser preview (`npm run dev` without Tauri): settings in localStorage, a fake translator.
const mock = {
  settings(): Settings {
    try {
      return { ...DEFAULT_SETTINGS, ...JSON.parse(localStorage.getItem("hotglot.settings") ?? "{}") };
    } catch {
      return { ...DEFAULT_SETTINGS };
    }
  },
  save(s: Settings) {
    localStorage.setItem("hotglot.settings", JSON.stringify(s));
  },
  async translate(text: string, from: string, to: string, engine?: string): Promise<Translation> {
    await new Promise((r) => setTimeout(r, 250));
    const word = !/\s/.test(text.trim());
    return {
      text: `[${to}] ${text}`,
      source: from === "auto" ? "en" : from,
      target: to,
      dict: word ? [{ pos: "noun", terms: ["variant one", "variant two"] }] : [],
      engine: engine ?? mock.settings().engine,
      fallbackError: null,
    };
  },
};

function platformGuess(): string {
  const ua = navigator.userAgent;
  return /Windows/.test(ua) ? "windows" : /Mac/.test(ua) ? "macos" : "linux";
}

export const api = {
  platform: () => (isTauri ? invoke<string>("platform") : Promise.resolve(platformGuess())),
  settingsGet: () => (isTauri ? invoke<Settings>("settings_get") : Promise.resolve(mock.settings())),
  settingsSet: (settings: Settings) => {
    if (isTauri) return invoke<HotkeyError[]>("settings_set", { settings });
    mock.save(settings);
    return Promise.resolve([] as HotkeyError[]);
  },
  hotkeyErrors: () => (isTauri ? invoke<HotkeyError[]>("hotkey_errors") : Promise.resolve([] as HotkeyError[])),
  hotkeysSuspend: (on: boolean) => (isTauri ? invoke<void>("hotkeys_suspend", { on }) : Promise.resolve()),
  hotkeyMode: () => (isTauri ? invoke<HotkeyMode>("hotkey_mode") : Promise.resolve<HotkeyMode>({ kind: "own" })),
  /** Wayland: the desktop's own dialog for Hotglot's hotkeys. */
  hotkeysConfigure: () => (isTauri ? invoke<void>("hotkeys_configure") : Promise.resolve()),
  setUiLanguage: (lang: string) => (isTauri ? invoke<void>("set_ui_language", { lang }) : Promise.resolve()),
  /** `engine`: only this service, without the fallback (the "Check" button). */
  translate: (text: string, from: string, to: string, second: string, engine?: string) =>
    isTauri
      ? invoke<Translation>("translate", { text, from, to, second, engine: engine ?? null })
      : mock.translate(text, from, to, engine),
  engineModels: (engine: string) =>
    isTauri ? invoke<Model[]>("engine_models", { engine }) : Promise.resolve<Model[]>([]),
  aiPrompt: (to: string, second: string) =>
    isTauri
      ? invoke<AiPrompt>("ai_prompt", { to, second })
      : Promise.resolve<AiPrompt>({ defaultRules: "You are a professional translator…", full: "(the whole prompt)" }),
  keysStatus: () => (isTauri ? invoke<KeysStatus>("keys_status") : Promise.resolve<KeysStatus>({})),
  /** Saves a service's API key in the system keychain; empty removes it. */
  keySet: (engine: string, key: string) => (isTauri ? invoke<void>("key_set", { engine, key }) : Promise.resolve()),
  openUrl: (url: string) => (isTauri ? invoke<void>("open_url", { url }) : Promise.resolve(void window.open(url))),
  /** The main window with Settings open; `text` goes into its input. */
  openSettings: (text?: string) =>
    isTauri ? invoke<void>("open_settings", { text: text ?? null }) : Promise.resolve(),
  historyList: () => (isTauri ? invoke<HistoryEntry[]>("history_list") : Promise.resolve<HistoryEntry[]>([])),
  /**
   * Kept only if history is on: then gives the entry's id. `replace`: the id
   * of the entry this one replaces (the same text being edited).
   */
  historyAdd: (entry: Omit<HistoryEntry, "id" | "time">, replace: number | null) =>
    isTauri ? invoke<number | null>("history_add", { entry, replace }) : Promise.resolve(null),
  historyRemove: (id: number) => (isTauri ? invoke<void>("history_remove", { id }) : Promise.resolve()),
  historyClear: () => (isTauri ? invoke<void>("history_clear") : Promise.resolve()),
  /** Asks GitHub now; null: this is the latest version. */
  updateCheck: () => (isTauri ? invoke<UpdateInfo | null>("update_check") : Promise.resolve(null)),
  /** What the background check has found so far. */
  updateFound: () => (isTauri ? invoke<UpdateInfo | null>("update_found") : Promise.resolve(null)),
  /** Downloads, installs and restarts Hotglot. */
  updateInstall: () => (isTauri ? invoke<void>("update_install") : Promise.resolve()),
  /** The version this run was updated to, if it was. */
  updateInstalled: () => (isTauri ? invoke<string | null>("update_installed") : Promise.resolve(null)),
  copyText: (text: string) => (isTauri ? invoke<void>("copy_text", { text }) : navigator.clipboard.writeText(text)),
  mainReady: () => (isTauri ? invoke<void>("main_ready") : Promise.resolve()),
  openMain: (text?: string) => (isTauri ? invoke<void>("open_main", { text: text ?? null }) : Promise.resolve()),
  autostartGet: () =>
    isTauri ? invoke<boolean>("autostart_get") : Promise.resolve(localStorage.getItem("hotglot.autostart") === "1"),
  autostartSet: (on: boolean) =>
    isTauri
      ? invoke<void>("autostart_set", { on })
      : Promise.resolve(localStorage.setItem("hotglot.autostart", on ? "1" : "")),
  appQuit: () => (isTauri ? invoke<void>("app_quit") : Promise.resolve()),
  popupText: () =>
    isTauri
      ? invoke<string | null>("popup_text")
      : Promise.resolve<string | null>("The quick brown fox jumps over the lazy dog."),
  popupFit: (height: number) => (isTauri ? invoke<void>("popup_fit", { height }) : Promise.resolve()),
  popupPin: (pinned: boolean) => (isTauri ? invoke<void>("popup_pin", { pinned }) : Promise.resolve()),
  popupHide: () => (isTauri ? invoke<void>("popup_hide") : Promise.resolve()),
};

/** Listens to an event from the backend; returns the function that stops listening. */
export function on<T>(event: string, fn: (payload: T) => void): () => void {
  if (!isTauri) return () => {};
  const un = listen<T>(event, (e) => fn(e.payload));
  return () => void un.then((f) => f());
}
