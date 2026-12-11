/** Languages Google Translate knows, by its codes. Names come from the browser (Intl). */
// prettier-ignore
export const LANG_CODES = [
  "af", "sq", "am", "ar", "hy", "as", "ay", "az", "bm", "eu", "be", "bn", "bho", "bs", "bg", "ca", "ceb",
  "ny", "zh-CN", "zh-TW", "co", "hr", "cs", "da", "dv", "doi", "nl", "en", "eo", "et", "ee", "tl", "fi",
  "fr", "fy", "gl", "ka", "de", "el", "gn", "gu", "ht", "ha", "haw", "he", "hi", "hmn", "hu", "is", "ig",
  "ilo", "id", "ga", "it", "ja", "jv", "kn", "kk", "km", "rw", "gom", "ko", "kri", "ku", "ckb", "ky",
  "lo", "la", "lv", "ln", "lt", "lg", "lb", "mk", "mai", "mg", "ms", "ml", "mt", "mi", "mr", "lus", "mn",
  "my", "ne", "no", "or", "om", "ps", "fa", "pl", "pt", "pa", "qu", "ro", "ru", "sm", "sa", "gd", "nso",
  "sr", "st", "sn", "sd", "si", "sk", "sl", "so", "es", "su", "sw", "sv", "tg", "ta", "tt", "te", "th",
  "ti", "ts", "tr", "tk", "ak", "uk", "ur", "ug", "uz", "vi", "cy", "xh", "yi", "yo", "zu",
];

/** Old codes Google still answers with. */
const ALIASES: Record<string, string> = { iw: "he", jw: "jv" };

const names = new Map<string, Intl.DisplayNames | null>();

/** "en" → "English" / "Английский" / "Англійська", in the interface language. */
export function langName(code: string, ui: string): string {
  const fixed = ALIASES[code] ?? code;
  if (!names.has(ui)) {
    try {
      names.set(ui, new Intl.DisplayNames([ui], { type: "language" }));
    } catch {
      names.set(ui, null);
    }
  }
  let name: string | undefined;
  try {
    name = names.get(ui)?.of(fixed);
  } catch {
    name = undefined;
  }
  if (!name || name === fixed) return code;
  return name.charAt(0).toLocaleUpperCase(ui) + name.slice(1);
}

export function langList(ui: string): { code: string; name: string }[] {
  return LANG_CODES.map((code) => ({ code, name: langName(code, ui) })).sort((a, b) =>
    a.name.localeCompare(b.name, ui),
  );
}
