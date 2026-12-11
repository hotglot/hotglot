import { useEffect, useMemo, useRef, useState } from "react";
import { History, Search, Trash2, X } from "lucide-react";
import { api, on } from "../lib/api";
import { engineName } from "../lib/engines";
import { langName } from "../lib/langs";
import { useStore, useT } from "../lib/store";
import type { HistoryEntry } from "../lib/types";
import { CopyButton } from "./common";

/** "14:32" today, "3 Dec, 14:32" before, with the year if not this one. */
function when(ms: number, lang: string): string {
  const d = new Date(ms);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) {
    return d.toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });
  }
  return d.toLocaleString(lang, {
    day: "numeric",
    month: "short",
    year: d.getFullYear() === now.getFullYear() ? undefined : "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Past translations, newest first: a panel on the right of the main window. */
export function HistoryPanel() {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const enabled = useStore((s) => s.settings.history);
  const [list, setList] = useState<HistoryEntry[] | null>(null);
  const [q, setQ] = useState("");
  const [sure, setSure] = useState(false);
  const sureTimer = useRef<number | undefined>(undefined);

  useEffect(() => {
    const load = () => void api.historyList().then(setList, () => setList([]));
    load();
    return on("history-changed", load);
  }, []);
  useEffect(() => () => window.clearTimeout(sureTimer.current), []);

  const query = q.trim().toLowerCase();
  const shown = useMemo(
    () =>
      query && list
        ? list.filter((e) => e.text.toLowerCase().includes(query) || e.translation.toLowerCase().includes(query))
        : (list ?? []),
    [list, query],
  );

  const close = () => useStore.getState().openHistory(false);

  // Deleting everything takes a second click within a few seconds.
  const clear = () => {
    if (!sure) {
      setSure(true);
      window.clearTimeout(sureTimer.current);
      sureTimer.current = window.setTimeout(() => setSure(false), 3000);
      return;
    }
    setSure(false);
    void api.historyClear();
  };

  return (
    <>
      <div className="drawer-backdrop" onMouseDown={close} />
      <aside className="drawer">
        <div className="dialog-head">
          <History size={16} />
          <span>{t("hist.title")}</span>
          <span className="grow" />
          <button className="btn icon" title={t("common.close")} onClick={close}>
            <X size={16} />
          </button>
        </div>

        <div className="drawer-search">
          <Search size={14} />
          <input
            autoFocus
            value={q}
            spellCheck={false}
            placeholder={t("hist.search")}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        {!enabled && <div className="drawer-note">{t("hist.off")}</div>}

        <div className="hist-list">
          {shown.map((e) => (
            <div key={e.id} className="hist-item" onClick={() => useStore.getState().pickHistory(e)}>
              <div className="hist-meta">
                <span title={`${langName(e.source, lang)} → ${langName(e.target, lang)}`}>
                  {e.source.toUpperCase()} → {e.target.toUpperCase()}
                </span>
                <span>·</span>
                <span>{when(e.time, lang)}</span>
                <span>·</span>
                <span className="hist-engine">{engineName(e.engine)}</span>
                <span className="grow" />
                <span className="hist-actions" onClick={(ev) => ev.stopPropagation()}>
                  <CopyButton text={e.translation} title={t("tr.copy")} size={14} />
                  <button className="btn icon" title={t("hist.delete")} onClick={() => void api.historyRemove(e.id)}>
                    <Trash2 size={14} />
                  </button>
                </span>
              </div>
              <div className="hist-text">{e.text}</div>
              <div className="hist-tr">{e.translation}</div>
            </div>
          ))}
          {list && !shown.length && (
            <div className="hist-empty">{query ? t("hist.noMatch") : enabled ? t("hist.empty") : ""}</div>
          )}
        </div>

        <div className="drawer-foot">
          <span>{list?.length ? t("hist.count", { n: list.length }) : ""}</span>
          <span className="grow" />
          {!!list?.length && (
            <button className={"btn small" + (sure ? " danger" : "")} onClick={clear}>
              <Trash2 size={13} />
              {sure ? t("hist.clearSure") : t("hist.clear")}
            </button>
          )}
        </div>
      </aside>
    </>
  );
}
