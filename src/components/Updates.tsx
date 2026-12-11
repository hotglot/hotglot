import { useEffect, type ReactNode } from "react";
import { create } from "zustand";
import { ArrowUpCircle, CheckCircle2, X } from "lucide-react";
import { api, on } from "../lib/api";
import { useStore, useT } from "../lib/store";
import type { Settings, UpdateInfo } from "../lib/types";

const RELEASES = "https://github.com/hotglot/hotglot/releases";
const notesOf = (version: string) => void api.openUrl(`${RELEASES}/tag/v${version}`);

type Phase = "idle" | "checking" | "latest" | "error" | "installing" | "failed";

interface Updates {
  /** A newer version, found by the background check or by "Check now". */
  found: UpdateInfo | null;
  phase: Phase;
  /** Download progress in percent, when the size is known. */
  progress: number | null;
  error: string;
  /** "Later": hidden until the next check finds it again. */
  later: boolean;
  /** This run was updated to this version: said once in the status bar. */
  installed: string | null;
  check(): Promise<void>;
  install(): Promise<void>;
}

export const useUpdates = create<Updates>((set) => ({
  found: null,
  phase: "idle",
  progress: null,
  error: "",
  later: false,
  installed: null,
  async check() {
    set({ phase: "checking", error: "" });
    try {
      const found = await api.updateCheck();
      set({ found, phase: found ? "idle" : "latest" });
    } catch (e) {
      set({ phase: "error", error: String(e) });
    }
  },
  async install() {
    set({ phase: "installing", progress: null, error: "", later: false });
    try {
      // Hotglot restarts into the new version: nothing comes back on success.
      await api.updateInstall();
    } catch (e) {
      set({ phase: "failed", error: String(e) });
    }
  },
}));

/** Main window: hears what the background check finds and how a download goes. */
export function useUpdateEvents() {
  useEffect(() => {
    void api.updateFound().then((found) => found && useUpdates.setState({ found }));
    void api.updateInstalled().then((installed) => useUpdates.setState({ installed }));
    const offFound = on<UpdateInfo>("update-available", (found) => useUpdates.setState({ found, later: false }));
    const offProgress = on<[number, number | null]>("update-progress", ([got, total]) =>
      useUpdates.setState({ progress: total ? Math.min(100, Math.round((got / total) * 100)) : null }),
    );
    return () => {
      offFound();
      offProgress();
    };
  }, []);
}

function useDownloading() {
  const t = useT();
  const progress = useUpdates((u) => u.progress);
  return t("upd.downloading") + (progress === null ? "" : ` ${progress}%`);
}

/**
 * The status bar of the main window: a new version to install, one that was
 * just installed, or `children` when there is nothing to say. A version that
 * installs itself ("auto") is not announced: Settings shows how it goes.
 */
export function UpdateNotice({ children }: { children: ReactNode }) {
  const t = useT();
  const { found, phase, error, later, installed, install } = useUpdates();
  const downloading = useDownloading();

  if (phase === "installing" || phase === "failed")
    return (
      <div className="statusbar update-bar">
        <ArrowUpCircle size={14} />
        {phase === "installing" ? (
          <span>{downloading}</span>
        ) : (
          <>
            <span className="update-error" title={error}>
              {t("upd.failed")}
            </span>
            <button className="link" onClick={() => void api.openUrl(`${RELEASES}/latest`)}>
              {t("upd.download")}
            </button>
          </>
        )}
      </div>
    );

  if (found && !found.auto && !later)
    return (
      <div className="statusbar update-bar">
        <ArrowUpCircle size={14} />
        <span>{t("upd.available", { v: found.version })}</span>
        <button className="link" onClick={() => notesOf(found.version)}>
          {t("upd.notes")}
        </button>
        <span className="grow" />
        <button className="btn small accent" onClick={() => void install()}>
          {t("upd.install")}
        </button>
        <button className="btn small" onClick={() => useUpdates.setState({ later: true })}>
          {t("upd.later")}
        </button>
      </div>
    );

  if (installed)
    return (
      <div className="statusbar update-bar">
        <CheckCircle2 size={14} />
        <span>{t("upd.done", { v: installed })}</span>
        <button className="link" onClick={() => notesOf(installed)}>
          {t("upd.notes")}
        </button>
        <span className="grow" />
        <button className="btn icon" title={t("common.close")} onClick={() => useUpdates.setState({ installed: null })}>
          <X size={13} />
        </button>
      </div>
    );

  return children;
}

/** Settings: how often to check, ask or install by itself, "Check now", and the result. */
export function UpdatesRow() {
  const t = useT();
  const s = useStore((st) => st.settings);
  const update = useStore((st) => st.update);
  const { found, phase, error, check, install } = useUpdates();
  const downloading = useDownloading();

  const setMode = async (updateInstall: Settings["updateInstall"]) => {
    await update({ updateInstall });
    // Asked again, so an update already found starts installing by itself (or stops).
    if (useUpdates.getState().found) await check();
  };

  const status =
    phase === "checking"
      ? t("set.updChecking")
      : phase === "installing"
        ? downloading
        : phase === "failed"
          ? t("upd.failed")
          : phase === "error"
            ? t("set.updError")
            : found?.auto
              ? found.ready
                ? t("set.updReady", { v: found.version })
                : downloading
              : found
                ? t("upd.available", { v: found.version })
                : phase === "latest"
                  ? t("set.updLatest")
                  : "";
  const bad = phase === "error" || phase === "failed";

  return (
    <>
      <div className="row">
        <label>{t("set.updates")}</label>
        <select value={s.updates} onChange={(e) => void update({ updates: e.target.value as Settings["updates"] })}>
          <option value="daily">{t("set.updDaily")}</option>
          <option value="weekly">{t("set.updWeekly")}</option>
          <option value="never">{t("set.updNever")}</option>
        </select>
      </div>
      <div className="row">
        <label>{t("set.updMode")}</label>
        <select value={s.updateInstall} onChange={(e) => void setMode(e.target.value as Settings["updateInstall"])}>
          <option value="ask">{t("set.updAsk")}</option>
          <option value="auto">{t("set.updAuto")}</option>
        </select>
      </div>
      <div className="check-line update-line">
        <span className={bad ? "update-error" : ""} title={bad ? error : undefined}>
          {status}
        </span>
        <span className="grow" />
        {found && phase !== "installing" && phase !== "checking" ? (
          <button className="btn small accent" onClick={() => void install()}>
            {t("upd.install")}
          </button>
        ) : (
          <button
            className="btn small"
            disabled={phase === "checking" || phase === "installing"}
            onClick={() => void check()}
          >
            {t("set.updNow")}
          </button>
        )}
      </div>
    </>
  );
}
