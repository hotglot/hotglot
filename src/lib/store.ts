import { create } from "zustand";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, DEFAULT_SETTINGS, isTauri, on, windowKind } from "./api";
import { resolveLang, translate, type Key, type Lang } from "../i18n";
import { engineName } from "./engines";
import type { HistoryEntry, HotkeyError, HotkeyMode, KeysStatus, Settings } from "./types";

type Theme = "dark" | "light";

const media = window.matchMedia("(prefers-color-scheme: dark)");

function resolveTheme(s: Settings): Theme {
  if (s.theme === "dark" || s.theme === "light") return s.theme;
  return media.matches ? "dark" : "light";
}

interface State {
  ready: boolean;
  platform: string;
  settings: Settings;
  lang: Lang;
  theme: Theme;
  hotkeyErrors: HotkeyError[];
  hotkeyMode: HotkeyMode;
  /** Services with an API key. */
  keys: KeysStatus;
  settingsOpen: boolean;
  historyOpen: boolean;
  /** An entry picked in the history: the main window shows it. */
  historyPick: HistoryEntry | null;
  init(): Promise<void>;
  reloadKeys(): Promise<void>;
  /** Translate with another service from now on. */
  setEngine(id: string): Promise<void>;
  openHistory(open: boolean): void;
  pickHistory(entry: HistoryEntry | null): void;
  update(patch: Partial<Settings>): Promise<void>;
  /** A new language to translate into: it also heads the recent ones. */
  setTarget(code: string): Promise<void>;
  toggleTheme(): void;
  openSettings(open: boolean): void;
}

/** The last settings write: a translation waits for it, so it uses the service just picked. */
let saving: Promise<unknown> = Promise.resolve();
export function settingsSaved(): Promise<unknown> {
  return saving;
}

/** Puts settings into effect in this window: language, theme. */
function apply(s: Settings): Lang {
  const lang = resolveLang(s.language);
  const theme = resolveTheme(s);
  useStore.setState({ settings: s, lang, theme });
  document.documentElement.dataset.theme = theme;
  document.documentElement.lang = lang;
  if (isTauri)
    void getCurrentWindow()
      .setTheme(s.theme === "system" ? null : s.theme)
      .catch(() => {});
  return lang;
}

export const useStore = create<State>((set, get) => ({
  ready: false,
  platform: "windows",
  settings: DEFAULT_SETTINGS,
  lang: resolveLang("auto"),
  theme: resolveTheme(DEFAULT_SETTINGS),
  hotkeyErrors: [],
  hotkeyMode: { kind: "own" },
  keys: {},
  settingsOpen: false,
  historyOpen: false,
  historyPick: null,

  async init() {
    const [platform, settings, hotkeyErrors, hotkeyMode, keys] = await Promise.all([
      api.platform(),
      api.settingsGet(),
      api.hotkeyErrors(),
      api.hotkeyMode(),
      api.keysStatus().catch(() => ({})),
    ]);
    const lang = apply(settings);
    set({ platform, hotkeyErrors, hotkeyMode, keys, ready: true });
    if (windowKind() === "main") void api.setUiLanguage(lang);
    media.addEventListener("change", () => apply(get().settings));
    // The other window changed something.
    on<Settings>("settings-changed", (s) => apply(s));
    on("keys-changed", () => void get().reloadKeys());
    // Wayland: the desktop answered, or the user changed the keys there.
    on("hotkeys-changed", () => void api.hotkeyMode().then((hotkeyMode) => set({ hotkeyMode })));
  },

  async reloadKeys() {
    set({ keys: await api.keysStatus().catch(() => get().keys) });
  },

  setEngine(id) {
    const s = get().settings;
    if (s.engine === id) return Promise.resolve();
    return get().update({ engine: id, fallback: s.fallback === id ? "" : s.fallback });
  },

  openHistory(open) {
    set({ historyOpen: open });
  },

  pickHistory(entry) {
    set({ historyPick: entry, historyOpen: entry ? false : get().historyOpen });
  },

  async update(patch) {
    const before = get().lang;
    const settings = { ...get().settings, ...patch };
    const lang = apply(settings);
    const req = api.settingsSet(settings);
    saving = req.catch(() => {});
    const hotkeyErrors = await req;
    set({ hotkeyErrors });
    if (lang !== before) void api.setUiLanguage(lang);
  },

  setTarget(code) {
    const s = get().settings;
    // The language being left stays among the recent ones, even if it was
    // never picked: the default one, the interface language.
    const left = withRecent(s.recentLangs, targetOf(s, get().lang));
    return get().update({ target: code, recentLangs: withRecent(left, code) });
  },

  toggleTheme() {
    void get().update({ theme: get().theme === "dark" ? "light" : "dark" });
  },

  openSettings(open) {
    set({ settingsOpen: open });
  },
}));

/** Translation hook bound to the current language. */
export function useT() {
  const lang = useStore((s) => s.lang);
  return (key: Key, vars?: Record<string, string | number>) => translate(lang, key, vars);
}

/** The language to translate into. */
export function targetOf(s: Settings, lang: Lang): string {
  return s.target || lang;
}

/** How many chosen languages are remembered. */
const RECENT = 5;

/** `code` first among the recent languages. */
export function withRecent(recent: string[], code: string): string[] {
  if (!code || code === "auto") return recent;
  return [code, ...recent.filter((c) => c !== code)].slice(0, RECENT);
}

/** The languages that head the lists: the chosen ones, then the current target and second. */
export function recentLangs(s: Settings, lang: Lang): string[] {
  const all = [...s.recentLangs, targetOf(s, lang), s.second].filter((c) => c && c !== "auto");
  return [...new Set(all)].slice(0, RECENT + 1);
}

/** Where text already in the target language goes; empty: nowhere. */
export function secondOf(s: Settings, target: string): string {
  return s.second && s.second !== target ? s.second : "";
}

const ERROR_KEYS: Record<string, Key> = {
  net: "err.net",
  timeout: "err.timeout",
  rate: "err.rate",
  busy: "err.busy",
  key: "err.key",
  nokey: "err.nokey",
  quota: "err.quota",
  model: "err.model",
  nomodel: "err.nomodel",
  nourl: "err.nourl",
  refusal: "err.refusal",
  parse: "err.parse",
  engine: "err.engine",
};

/** A backend error ("deepl|quota", "google|http:503", "claude|api:…") in words. */
export function errorText(lang: Lang, e: unknown): string {
  const s = String(e);
  const bar = s.indexOf("|");
  if (bar <= 0) return codeText(lang, s);
  return `${engineName(s.slice(0, bar))}: ${codeText(lang, s.slice(bar + 1))}`;
}

function codeText(lang: Lang, code: string): string {
  const key = ERROR_KEYS[code];
  if (key) return translate(lang, key);
  if (code.startsWith("http:")) return translate(lang, "err.http", { code: code.slice(5) });
  if (code.startsWith("api:")) return translate(lang, "err.api", { msg: code.slice(4) });
  return code;
}
