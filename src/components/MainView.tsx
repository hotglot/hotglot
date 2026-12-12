import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowLeftRight, X } from "lucide-react";
import { api, on } from "../lib/api";
import { engineInfo, engineName } from "../lib/engines";
import { langName } from "../lib/langs";
import { errorText, secondOf, settingsSaved, targetOf, useStore, useT } from "../lib/store";
import type { Translation } from "../lib/types";
import { CopyButton, Dict, Elapsed, Progress, useDuration, Working } from "./common";
import { EngineMenu, TryOther } from "./EngineMenu";
import { UpdateNotice } from "./Updates";
import { LangPicker } from "./LangPicker";

/** Typing pause before translating; AI services are slower and paid by use. */
const DEBOUNCE = 450;
const DEBOUNCE_AI = 1500;

/** What a translation was asked for: the same again is not asked twice. */
const ask = (...parts: string[]) => parts.join("\u0000");

const openSettings = () => useStore.getState().openSettings(true);

/** The translator: languages on top, the text on the left, the translation on the right. */
export function MainView() {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const settings = useStore((s) => s.settings);
  const hotkeyErrors = useStore((s) => s.hotkeyErrors);
  const hotkeyMode = useStore((s) => s.hotkeyMode);
  const setTarget = useStore((s) => s.setTarget);
  const pick = useStore((s) => s.historyPick);
  const engine = settings.engine;
  const to = targetOf(settings, lang);
  const [from, setFrom] = useState("auto");
  const second = from === "auto" ? secondOf(settings, to) : "";
  const [text, setText] = useState("");
  const [res, setRes] = useState<Translation | null>(null);
  const [busy, setBusy] = useState(false);
  /** When the request went out, and how long the shown translation took. */
  const [since, setSince] = useState(0);
  const [took, setTook] = useState(0);
  const duration = useDuration();
  const [error, setError] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  const seq = useRef(0);
  /** The request shown, and the one on its way. */
  const shown = useRef("");
  const pending = useRef("");
  /**
   * One text being edited is one history entry: its id, once there is one.
   * `session` changes when a new text starts, so a late answer of the old
   * one does not claim the new text's entry.
   */
  const entryId = useRef<number | null>(null);
  const session = useRef(0);
  const newText = () => {
    session.current++;
    entryId.current = null;
  };

  const run = useCallback(
    async (src: string) => {
      const id = ++seq.current;
      if (!src.trim()) {
        setRes(null);
        setError("");
        setBusy(false);
        shown.current = pending.current = "";
        newText();
        return;
      }
      const key = ask(src, from, to, second, engine);
      pending.current = key;
      const start = Date.now();
      setSince(start);
      setBusy(true);
      try {
        await settingsSaved();
        const r = await api.translate(src, from, to, second);
        if (id !== seq.current) return;
        setRes(r);
        setError("");
        setTook(Date.now() - start);
        shown.current = key;
        const mine = session.current;
        void api
          .historyAdd(
            { text: src, translation: r.text, source: r.source, target: r.target, engine: r.engine },
            entryId.current,
          )
          .then(
            (n) => {
              if (n != null && mine === session.current) entryId.current = n;
            },
            () => {},
          );
      } catch (e) {
        if (id === seq.current) {
          setError(errorText(lang, e));
          shown.current = "";
        }
      } finally {
        if (pending.current === key) pending.current = "";
        if (id === seq.current) setBusy(false);
      }
    },
    [from, to, second, engine, lang],
  );

  // Typing: wait for a pause. Another service picked: at once.
  const pause = engineInfo(engine)?.ai ? DEBOUNCE_AI : DEBOUNCE;
  const lastEngine = useRef(engine);
  useEffect(() => {
    const now = lastEngine.current !== engine;
    lastEngine.current = engine;
    const key = ask(text, from, to, second, engine);
    if (text.trim() && (key === shown.current || key === pending.current)) return;
    const h = setTimeout(() => void run(text), now ? 0 : pause);
    return () => clearTimeout(h);
  }, [text, run, pause, from, to, second, engine]);

  // An entry picked in the history: its text and translation, not asked again.
  useEffect(() => {
    if (!pick) return;
    useStore.getState().pickHistory(null);
    const s = useStore.getState().settings;
    const cur = targetOf(s, lang);
    // Into the second language: the current settings give the same.
    const same = pick.target === cur || (pick.target === secondOf(s, cur) && pick.source === cur);
    const target = same ? cur : pick.target;
    if (!same) void setTarget(pick.target);
    newText();
    seq.current++;
    setFrom("auto");
    setText(pick.text);
    setError("");
    setBusy(false);
    setTook(0);
    setRes({
      text: pick.translation,
      source: pick.source,
      target: pick.target,
      dict: [],
      engine: pick.engine,
      fallbackError: null,
    });
    shown.current = ask(pick.text, "auto", target, secondOf(s, target), s.engine);
    input.current?.focus();
    // Once per picked entry: the language and settings are read as they are now.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [pick]);

  useEffect(() => {
    const focus = () => {
      input.current?.focus();
      input.current?.select();
    };
    const a = on<string>("main-text", (s) => {
      newText();
      setText(s);
      input.current?.focus();
    });
    const b = on("focus-input", focus);
    return () => {
      a();
      b();
    };
  }, []);

  const swap = () => {
    const src = from === "auto" ? res?.source : from;
    if (!src || src === "auto") return;
    setFrom(res?.target ?? to);
    void setTarget(src);
    if (res) {
      newText();
      setText(res.text);
    }
  };

  const selErr = hotkeyErrors.find((e) => e.which === "selection");
  const hint =
    hotkeyMode.kind === "desktop"
      ? hotkeyMode.selection
        ? t("tr.hint", { key: hotkeyMode.selection })
        : t("tr.hintNone")
      : hotkeyMode.kind === "commands"
        ? t("tr.hintNone")
        : !settings.hotkeySelection
          ? t("tr.hintOff")
          : selErr
            ? t("tr.hintBroken", { key: settings.hotkeySelection })
            : t("tr.hint", { key: settings.hotkeySelection });

  return (
    <>
      <div className="langbar">
        <div className="side">
          <LangPicker value={from} auto detected={from === "auto" ? res?.source : undefined} onChange={setFrom} />
        </div>
        <button className="btn icon" title={t("tr.swap")} onClick={swap}>
          <ArrowLeftRight size={17} />
        </button>
        <div className="side">
          <LangPicker value={to} onChange={(c) => void setTarget(c)} />
        </div>
      </div>

      <div className="panes">
        <div className="pane src">
          <textarea
            ref={input}
            value={text}
            autoFocus
            spellCheck={false}
            placeholder={t("tr.placeholder")}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                e.preventDefault();
                void run(text);
              }
            }}
          />
          <div className="pane-foot">
            <span>{text ? t("tr.chars", { n: text.length }) : ""}</span>
            <span className="grow" />
            {text && <CopyButton text={text} title={t("tr.copyOriginal")} />}
            {text && (
              <button
                className="btn icon"
                title={t("tr.clear")}
                onClick={() => {
                  setText("");
                  input.current?.focus();
                }}
              >
                <X size={16} />
              </button>
            )}
          </div>
        </div>

        <div className="pane dst">
          {busy && <Progress />}
          <div className={"result" + (busy && (res || error) ? " stale" : "")}>
            {error ? (
              <>
                <span className="error">{error}</span>
                <TryOther openSettings={openSettings} />
              </>
            ) : res ? (
              <>
                {res.text}
                <Dict entries={res.dict} />
              </>
            ) : busy ? (
              <Working engine={engine} since={since} />
            ) : (
              <span className="placeholder">{t("tr.result")}</span>
            )}
          </div>
          <div className="pane-foot dst-foot">
            <EngineMenu openSettings={openSettings} />
            {res && !error && res.fallbackError && (
              <span className="engine-tag failed" title={errorText(lang, res.fallbackError)}>
                {t("tr.viaFallback", { engine: engineName(res.engine) })}
              </span>
            )}
            {res && !error && res.target !== to && (
              <span className="engine-tag">{t("tr.intoSecond", { lang: langName(res.target, lang) })}</span>
            )}
            {busy && (res || error) && <Elapsed since={since} />}
            {!busy && res && !error && took >= 1000 && (
              <span className="engine-tag" title={t("tr.took", { time: duration(took) })}>
                {duration(took)}
              </span>
            )}
            <span className="grow" />
            {res && !error && <CopyButton text={res.text} title={t("tr.copy")} />}
          </div>
        </div>
      </div>

      <UpdateNotice>
        <div className={"statusbar" + (selErr ? " warn" : "")}>{hint}</div>
      </UpdateNotice>
    </>
  );
}
