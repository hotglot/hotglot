export interface Settings {
  /** Interface language: "auto" (the system one if Hotglot has it, else English) or en, uk, ru, de, es, fr, pt. */
  language: string;
  theme: "system" | "dark" | "light";
  /** Translate into; empty: the interface language. */
  target: string;
  /** The text is already in `target`: translate into this one (empty: leave it). */
  second: string;
  hotkeySelection: string;
  hotkeyWindow: string;
  closeToTray: boolean;
  hardwareAcceleration: boolean;
  /** The translation of selected text goes to the clipboard by itself. */
  autoCopy: boolean;
  /** Translations are kept in the history. */
  history: boolean;
  /** How often to look for a new version; "never": only "Check now". */
  updates: "daily" | "weekly" | "never";
  /** A new version: "ask" before installing, or "auto": installed while Hotglot is not in use. */
  updateInstall: "ask" | "auto";
  /** Languages lately chosen to translate into, the last one first. */
  recentLangs: string[];
  /** Translation service: an id from ENGINES. */
  engine: string;
  /** Translates when the main service fails; empty: none. */
  fallback: string;
  /** Azure resource region for Microsoft Translator; empty: global. */
  microsoftRegion: string;
  libreUrl: string;
  /** Anthropic's API, or a proxy / gateway with the same API. */
  claudeUrl: string;
  claudeModel: string;
  openaiUrl: string;
  openaiModel: string;
  ollamaUrl: string;
  ollamaModel: string;
  /** The editable rules of the AI services' instructions; empty: the default ones. */
  aiPrompt: string;
}

export interface DictEntry {
  pos: string;
  terms: string[];
}

export interface Translation {
  text: string;
  /** Language of the original (detected or as asked). */
  source: string;
  /** Language of `text`. */
  target: string;
  dict: DictEntry[];
  /** The service that translated. */
  engine: string;
  /** The main service failed with this "<engine>|<code>"; `engine` is the fallback. */
  fallbackError: string | null;
}

/** A model an AI service offers. */
export interface Model {
  id: string;
  name: string;
}

/** Services with an API key: "saved" in the keychain, or from an environment variable. */
export type KeysStatus = Record<string, "saved" | "env">;

/**
 * Who holds the hotkeys. "own": Hotglot, as set in Settings. On Wayland the
 * desktop holds them ("desktop": its names for the keys, empty when none is
 * set), or, without the portal for that, the user binds these "commands" to
 * keys in the system settings.
 */
export type HotkeyMode =
  | { kind: "own" }
  | { kind: "desktop"; selection: string; window: string }
  | { kind: "commands"; selection: string; window: string };

export interface HotkeyError {
  which: "selection" | "window";
  key: string;
  reason: "invalid" | "busy";
}

/** The AI services' instructions, for Settings. */
export interface AiPrompt {
  defaultRules: string;
  /** Everything the model gets, with the current rules. */
  full: string;
}

/** A translation in the history. */
export interface HistoryEntry {
  id: number;
  /** Milliseconds since 1970. */
  time: number;
  text: string;
  translation: string;
  source: string;
  target: string;
  engine: string;
}

/** A newer version on GitHub. */
export interface UpdateInfo {
  version: string;
  /** Release notes (Markdown). */
  notes: string;
  /** Hotglot installs it by itself when not in use. */
  auto: boolean;
  /** Downloaded and verified ahead. */
  ready: boolean;
}
