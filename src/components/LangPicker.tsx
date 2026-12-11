import { useMemo, useState } from "react";
import { ChevronDown } from "lucide-react";
import { langList, langName } from "../lib/langs";
import { recentLangs, useStore, useT } from "../lib/store";

/**
 * Searchable language list. Not a native <select>: its drop-down would take
 * the focus from the popup, and the popup closes when it loses focus.
 */
export function LangList({
  value,
  auto,
  inline,
  onPick,
  onClose,
}: {
  value: string;
  /** Offer "Detect language" first. */
  auto?: boolean;
  /** Part of the page flow (popup) instead of a floating panel. */
  inline?: boolean;
  onPick: (code: string) => void;
  onClose: () => void;
}) {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const settings = useStore((s) => s.settings);
  const [q, setQ] = useState("");
  const all = useMemo(() => langList(lang), [lang]);
  const recent = useMemo(
    () => recentLangs(settings, lang).map((code) => ({ code, name: langName(code, lang) })),
    [settings, lang],
  );
  const query = q.trim().toLowerCase();
  const items = query
    ? all.filter((l) => l.name.toLowerCase().includes(query) || l.code.toLowerCase().startsWith(query))
    : all;
  const showAuto = auto && !query;
  const showRecent = !query && recent.length > 0;
  const item = (l: { code: string; name: string }) => (
    <div key={l.code} className={"lang-item" + (l.code === value ? " sel" : "")} onClick={() => onPick(l.code)}>
      {l.name}
    </div>
  );

  return (
    <div className={"lang-panel" + (inline ? " inline" : "")}>
      <input
        autoFocus
        value={q}
        placeholder={t("tr.searchLang")}
        spellCheck={false}
        onChange={(e) => setQ(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            onClose();
          } else if (e.key === "Enter") {
            e.preventDefault();
            const first = showRecent ? recent[0] : items[0];
            if (first) onPick(first.code);
          }
        }}
      />
      <div className="lang-list">
        {showAuto && (
          <div className={"lang-item" + (value === "auto" ? " sel" : "")} onClick={() => onPick("auto")}>
            {t("tr.auto")}
          </div>
        )}
        {showRecent && (
          <>
            <div className="lang-group">{t("tr.recent")}</div>
            {recent.map(item)}
            <div className="lang-group">{t("tr.allLangs")}</div>
          </>
        )}
        {items.map(item)}
        {!items.length && <div className="lang-empty">{t("tr.noLang")}</div>}
      </div>
    </div>
  );
}

/** A language button with its list floating below (main window). */
export function LangPicker({
  value,
  onChange,
  auto,
  detected,
}: {
  value: string;
  onChange: (code: string) => void;
  auto?: boolean;
  /** With "auto": what was detected, shown in the button. */
  detected?: string;
}) {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const [open, setOpen] = useState(false);
  const label =
    value === "auto"
      ? detected
        ? t("tr.detected", { lang: langName(detected, lang) })
        : t("tr.auto")
      : langName(value, lang);

  return (
    <div className="lang-picker">
      <button className="lang-btn" onClick={() => setOpen(!open)}>
        {label}
        <ChevronDown size={15} />
      </button>
      {open && (
        <>
          <div className="backdrop" onMouseDown={() => setOpen(false)} />
          <LangList
            value={value}
            auto={auto}
            onPick={(c) => {
              setOpen(false);
              onChange(c);
            }}
            onClose={() => setOpen(false)}
          />
        </>
      )}
    </div>
  );
}
