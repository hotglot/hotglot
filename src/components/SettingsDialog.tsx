import { useEffect, useMemo, useState } from "react";
import { Settings as SettingsIcon, Trash2, X } from "lucide-react";
import { version } from "../../package.json";
import { LANGUAGES } from "../i18n";
import { api } from "../lib/api";
import { langList, langName } from "../lib/langs";
import { recentLangs, useStore, useT } from "../lib/store";
import type { HotkeyError, Settings } from "../lib/types";
import { CopyButton } from "./common";
import { EngineSettings } from "./EngineSettings";
import { HotkeyInput } from "./HotkeyInput";
import { UpdatesRow } from "./Updates";

export function SettingsDialog() {
  const t = useT();
  const s = useStore((st) => st.settings);
  const lang = useStore((st) => st.lang);
  const update = useStore((st) => st.update);
  const setTarget = useStore((st) => st.setTarget);
  const langs = useMemo(() => langList(lang), [lang]);
  const recent = useMemo(() => recentLangs(s, lang), [s, lang]);
  /** The language list of a select: recent ones first. */
  const langOptions = (
    <>
      {recent.length > 0 && (
        <optgroup label={t("tr.recent")}>
          {recent.map((code) => (
            <option key={"r" + code} value={code}>
              {langName(code, lang)}
            </option>
          ))}
        </optgroup>
      )}
      <optgroup label={t("tr.allLangs")}>
        {langs.map((l) => (
          <option key={l.code} value={l.code}>
            {l.name}
          </option>
        ))}
      </optgroup>
    </>
  );
  const close = () => useStore.getState().openSettings(false);
  const set = (patch: Partial<Settings>) => void update(patch);

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="dialog">
        <div className="dialog-head">
          <SettingsIcon size={16} />
          <span>{t("set.title")}</span>
          <span className="grow" />
          <button className="btn icon" title={t("common.close")} onClick={close}>
            <X size={16} />
          </button>
        </div>

        <div className="dialog-body">
          <section className="section">
            <h3>{t("set.translation")}</h3>
            <div className="row">
              <label>{t("set.target")}</label>
              <select value={s.target} onChange={(e) => void setTarget(e.target.value)}>
                <option value="">{t("set.targetAuto", { lang: langName(lang, lang) })}</option>
                {langOptions}
              </select>
            </div>
            <div className="row">
              <label>{t("set.second")}</label>
              <select value={s.second} onChange={(e) => set({ second: e.target.value })}>
                <option value="">{t("set.secondNone")}</option>
                {langOptions}
              </select>
            </div>
            <EngineSettings />
          </section>

          <section className="section">
            <h3>{t("set.hotkeys")}</h3>
            <Hotkeys />
          </section>

          <section className="section">
            <h3>{t("set.look")}</h3>
            <div className="row">
              <label>{t("set.uiLang")}</label>
              <select value={s.language} onChange={(e) => set({ language: e.target.value })}>
                <option value="auto">{t("set.uiAuto")}</option>
                {LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.name}
                  </option>
                ))}
              </select>
            </div>
            <div className="row">
              <label>{t("set.theme")}</label>
              <select value={s.theme} onChange={(e) => set({ theme: e.target.value as Settings["theme"] })}>
                <option value="system">{t("set.themeSystem")}</option>
                <option value="dark">{t("set.themeDark")}</option>
                <option value="light">{t("set.themeLight")}</option>
              </select>
            </div>
          </section>

          <section className="section">
            <h3>{t("set.behavior")}</h3>
            <AutostartRow />
            <label className="check">
              <input type="checkbox" checked={s.closeToTray} onChange={(e) => set({ closeToTray: e.target.checked })} />
              <span>{t("set.closeToTray")}</span>
            </label>
            <label className="check">
              <input type="checkbox" checked={s.autoCopy} onChange={(e) => set({ autoCopy: e.target.checked })} />
              <span>{t("set.autoCopy")}</span>
            </label>
            <HistoryRow on={s.history} onChange={(history) => set({ history })} />
            <label className="check">
              <input
                type="checkbox"
                checked={s.hardwareAcceleration}
                onChange={(e) => set({ hardwareAcceleration: e.target.checked })}
              />
              <span>{t("set.gpu")}</span>
            </label>
            <UpdatesRow />
          </section>

          <p className="about">
            Hotglot · {t("set.version", { v: version })} · {t("app.tagline")}
          </p>
        </div>
      </div>
    </div>
  );
}

/** Starting with the system: read from the system each time, where it can also be turned off. */
function AutostartRow() {
  const t = useT();
  const [on, setOn] = useState<boolean | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    void api.autostartGet().then(setOn);
  }, []);
  const change = async (value: boolean) => {
    setError("");
    try {
      await api.autostartSet(value);
    } catch (e) {
      setError(String(e));
    }
    setOn(await api.autostartGet());
  };
  return (
    <>
      <label className="check">
        <input
          type="checkbox"
          checked={on ?? false}
          disabled={on === null}
          onChange={(e) => void change(e.target.checked)}
        />
        <span>{t("set.autostart")}</span>
      </label>
      {error && <p className="warn">{error}</p>}
    </>
  );
}

/** Keep history or not; clearing it takes a second click. */
function HistoryRow({ on, onChange }: { on: boolean; onChange(v: boolean): void }) {
  const t = useT();
  const [sure, setSure] = useState(false);
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!sure && !done) return;
    const h = setTimeout(() => {
      setSure(false);
      setDone(false);
    }, 3000);
    return () => clearTimeout(h);
  }, [sure, done]);

  return (
    <div className="check-line">
      <label className="check">
        <input type="checkbox" checked={on} onChange={(e) => onChange(e.target.checked)} />
        <span>{t("set.history")}</span>
      </label>
      <button
        className={"btn small" + (sure ? " danger" : "")}
        disabled={done}
        onClick={() => {
          if (!sure) return setSure(true);
          setSure(false);
          void api.historyClear().then(() => setDone(true));
        }}
      >
        <Trash2 size={13} />
        {done ? t("hist.cleared") : sure ? t("hist.clearSure") : t("hist.clear")}
      </button>
    </div>
  );
}

/** Recorded here, or on Wayland held by the desktop. */
function Hotkeys() {
  const t = useT();
  const s = useStore((st) => st.settings);
  const mode = useStore((st) => st.hotkeyMode);
  const errors = useStore((st) => st.hotkeyErrors);
  const update = useStore((st) => st.update);
  const [failed, setFailed] = useState("");

  if (mode.kind === "desktop") {
    const change = () => {
      setFailed("");
      api.hotkeysConfigure().catch((e: unknown) => setFailed(String(e)));
    };
    const key = (label: string, value: string) => (
      <div className="row">
        <label>{label}</label>
        <div className="hotkey-wrap">
          <button className="hotkey" onClick={change}>
            {value || t("set.hkNone")}
          </button>
        </div>
      </div>
    );
    return (
      <>
        {key(t("set.hkSelection"), mode.selection)}
        {key(t("set.hkWindow"), mode.window)}
        {failed && <p className="warn">{failed}</p>}
        <p className="note">{t("set.hkDesktop")}</p>
      </>
    );
  }

  if (mode.kind === "commands") {
    const command = (label: string, value: string) => (
      <div className="row">
        <label>{label}</label>
        <div className="field">
          <input className="input" readOnly value={value} onFocus={(e) => e.currentTarget.select()} />
          <CopyButton text={value} title={t("set.hkCopy")} size={14} />
        </div>
      </div>
    );
    return (
      <>
        <p className="note">{t("set.hkCommands")}</p>
        {command(t("set.hkSelection"), mode.selection)}
        {command(t("set.hkWindow"), mode.window)}
      </>
    );
  }

  const errorFor = (which: HotkeyError["which"]) => {
    const e = errors.find((x) => x.which === which);
    if (!e) return null;
    return <p className="warn">{t(e.reason === "busy" ? "set.hkBusy" : "set.hkInvalid", { key: e.key })}</p>;
  };
  return (
    <>
      <div className="row">
        <label>{t("set.hkSelection")}</label>
        <HotkeyInput value={s.hotkeySelection} onChange={(v) => void update({ hotkeySelection: v })} />
      </div>
      {errorFor("selection")}
      <div className="row">
        <label>{t("set.hkWindow")}</label>
        <HotkeyInput value={s.hotkeyWindow} onChange={(v) => void update({ hotkeyWindow: v })} />
      </div>
      {errorFor("window")}
      <p className="note">{t("set.hkHint")}</p>
    </>
  );
}
