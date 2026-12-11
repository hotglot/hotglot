import de from "./de";
import en, { type Dict } from "./en";
import es from "./es";
import fr from "./fr";
import pt from "./pt";
import ru from "./ru";
import uk from "./uk";

export type Lang = "en" | "uk" | "ru" | "de" | "es" | "fr" | "pt";
export type Key = keyof Dict;

const dicts: Record<Lang, Dict> = { en, uk, ru, de, es, fr, pt };

/** The list in Settings: each language under its own name, in alphabetical order. */
export const LANGUAGES: { code: Lang; name: string }[] = (["de", "en", "es", "fr", "pt", "ru", "uk"] as Lang[]).map(
  (code) => ({ code, name: dicts[code]["lang.name"] }),
);

function isLang(code: string): code is Lang {
  return Object.hasOwn(dicts, code);
}

/**
 * The language chosen in Settings; "auto": the first system language Hotglot
 * has, otherwise English. ("pt-PT" gets the Brazilian one: there is no other.)
 */
export function resolveLang(setting: string | undefined): Lang {
  if (setting && isLang(setting)) return setting;
  for (const l of navigator.languages ?? [navigator.language]) {
    const code = l.toLowerCase().slice(0, 2);
    if (isLang(code)) return code;
  }
  return "en";
}

export function translate(lang: Lang, key: Key, vars?: Record<string, string | number>): string {
  let s = dicts[lang][key] ?? en[key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}
