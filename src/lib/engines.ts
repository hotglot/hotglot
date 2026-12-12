import type { KeysStatus, Settings } from "./types";

type TextField = "libreUrl" | "claudeUrl" | "openaiUrl" | "ollamaUrl";
type ModelField = "claudeModel" | "openaiModel" | "ollamaModel";

export interface EngineInfo {
  id: string;
  name: string;
  /** API key: needed, optional, or none at all. */
  key: "required" | "optional" | null;
  /** Server address setting. */
  url?: TextField;
  /** Model setting. */
  model?: ModelField;
  /** Azure region setting (Microsoft). */
  region?: boolean;
  /** Offered before the service's own list is loaded. */
  models?: string[];
  /** Where to get a key (or the program). */
  site?: string;
  /** AI: slower and paid by use, so the window waits longer before translating. */
  ai?: boolean;
}

export const ENGINES: EngineInfo[] = [
  { id: "google", name: "Google Translate", key: null },
  {
    id: "gcloud",
    name: "Google Cloud Translation",
    key: "required",
    site: "https://console.cloud.google.com/apis/library/translate.googleapis.com",
  },
  {
    id: "microsoft",
    name: "Microsoft Translator",
    key: "required",
    region: true,
    site: "https://portal.azure.com/#create/Microsoft.CognitiveServicesTextTranslation",
  },
  { id: "deepl", name: "DeepL", key: "required", site: "https://www.deepl.com/your-account/keys" },
  {
    id: "libre",
    name: "LibreTranslate",
    key: "optional",
    url: "libreUrl",
    site: "https://portal.libretranslate.com",
  },
  {
    id: "claude",
    name: "Claude (Anthropic)",
    key: "required",
    url: "claudeUrl",
    model: "claudeModel",
    models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
    site: "https://platform.claude.com/settings/keys",
    ai: true,
  },
  {
    id: "openai",
    name: "OpenAI / compatible",
    key: "optional",
    url: "openaiUrl",
    model: "openaiModel",
    site: "https://platform.openai.com/api-keys",
    ai: true,
  },
  {
    id: "ollama",
    name: "Ollama",
    key: null,
    url: "ollamaUrl",
    model: "ollamaModel",
    site: "https://ollama.com/download",
    ai: true,
  },
];

export function engineInfo(id: string): EngineInfo | undefined {
  return ENGINES.find((e) => e.id === id);
}

export function engineName(id: string): string {
  return engineInfo(id)?.name ?? id;
}

/**
 * The address is on `domain` or a subdomain of it ("eu.api.openai.com"). A match anywhere in the text would
 * also take one's own "libretranslate.company.org" for the public server. The address may lack "https://".
 */
function onHost(url: string, domain: string): boolean {
  const u = url.trim();
  if (!u) return false;
  try {
    const host = new URL(u.includes("://") ? u : `http://${u}`).hostname.toLowerCase().replace(/\.$/, "");
    return host === domain || host.endsWith(`.${domain}`);
  } catch {
    return false;
  }
}

/** Set up enough to try: the key, address and model it needs are there. */
export function engineReady(e: EngineInfo, s: Settings, keys: KeysStatus): boolean {
  if (e.id === "claude") {
    // A proxy may work without a key; Anthropic's own server does not.
    const official = /^(https:\/\/)?api\.anthropic\.com(\/v1)?\/?$/.test(s.claudeUrl.trim()) || !s.claudeUrl.trim();
    if (official && !keys.claude) return false;
  } else if (e.id === "openai") {
    if (onHost(s.openaiUrl, "api.openai.com") && !keys.openai) return false;
  } else if (e.id === "libre") {
    // The public server wants a key; one's own does not.
    if (onHost(s.libreUrl, "libretranslate.com") && !keys.libre) return false;
  } else if (e.key === "required" && !keys[e.id]) {
    return false;
  }
  if (e.url && !s[e.url].trim()) return false;
  if (e.model && !s[e.model].trim()) return false;
  return true;
}
