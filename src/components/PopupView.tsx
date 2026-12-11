import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { AppWindow, ChevronDown, Pin, PinOff, X } from "lucide-react";
import { api, on } from "../lib/api";
import { langName } from "../lib/langs";
import { errorText, secondOf, settingsSaved, targetOf, useStore, useT } from "../lib/store";
import type { Translation } from "../lib/types";
import { engineName } from "../lib/engines";
import { CopyButton, Dict, Elapsed, Logo, Progress, useDuration, Working } from "./common";
import { EngineButton, EngineList, TryOther } from "./EngineMenu";
import { LangList } from "./LangPicker";

/** The small window next to the mouse with the translation of the selected text. */
export function PopupView() {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const settings = useStore((s) => s.settings);
  const setTarget = useStore((s) => s.setTarget);
  const to = targetOf(settings, lang);
  const second = secondOf(settings, to);
  const engine = settings.engine;
  const [text, setText] = useState("");
  /** Bumped by every hotkey press: the same text is translated again. */
  const [nonce, setNonce] = useState(0);
  const [res, setRes] = useState<Translation | null>(null);
  const [error, setError] = useState("");
  const [pinned, setPinned] = useState(false);
  const [picking, setPicking] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [since, setSince] = useState(0);
  const [took, setTook] = useState(0);
  const duration = useDuration();
  const [fullOriginal, setFullOriginal] = useState(false);
  /** Bumped when text was copied without its button: the button shows it. */
  const [flashTr, setFlashTr] = useState(0);
  const [flashOrig, setFlashOrig] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const seq = useRef(0);
  /** This text's history entry: another language or service replaces it. */
  const entryId = useRef<number | null>(null);

  const start = useCallback((s: string) => {
    setText(s);
    setNonce((n) => n + 1);
    setRes(null);
    setError("");
    setPicking(false);
    setChoosing(false);
    setFullOriginal(false);
    entryId.current = null;
  }, []);

  useEffect(() => {
    void api.popupText().then((s) => s && start(s));
    const a = on<string>("popup-text", start);
    // Hidden: forget the text, and drop an answer still on its way.
    const b = on("popup-hidden", () => {
      seq.current++;
      setText("");
      setRes(null);
      setError("");
      setBusy(false);
      setPicking(false);
      setChoosing(false);
      setPinned(false);
    });
    return () => {
      a();
      b();
    };
  }, [start]);

  useEffect(() => {
    if (!text) return;
    const id = ++seq.current;
    const start = Date.now();
    setSince(start);
    setBusy(true);
    settingsSaved()
      .then(() => api.translate(text, "auto", to, second))
      .then(
        (r) => {
          if (id !== seq.current) return;
          setRes(r);
          setError("");
          setTook(Date.now() - start);
          if (useStore.getState().settings.autoCopy && r.text) {
            void api.copyText(r.text).then(() => setFlashTr((n) => n + 1));
          }
          void api
            .historyAdd(
              { text, translation: r.text, source: r.source, target: r.target, engine: r.engine },
              entryId.current,
            )
            .then(
              (n) => {
                if (n != null && id === seq.current) entryId.current = n;
              },
              () => {},
            );
        },
        (e) => {
          if (id === seq.current) setError(errorText(lang, e));
        },
      )
      .finally(() => id === seq.current && setBusy(false));
  }, [text, nonce, to, second, engine, lang]);

  // The window takes the height of what it shows.
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    const fit = () => void api.popupFit(Math.ceil(el.getBoundingClientRect().height));
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const close = useCallback(() => {
    setPinned(false);
    void api.popupHide();
  }, []);

  // Settings open in the main window, and the text goes with them: the popup
  // hides, but nothing is lost.
  const openSettings = () => {
    void api.openSettings(text);
    close();
  };

  const copyTranslation = useCallback(async () => {
    if (!res) return;
    await api.copyText(res.text);
    setFlashTr((n) => n + 1);
  }, [res]);

  const copyOriginal = useCallback(async () => {
    if (!text) return;
    await api.copyText(text);
    setFlashOrig((n) => n + 1);
  }, [text]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (picking) setPicking(false);
        else if (choosing) setChoosing(false);
        else close();
      } else if ((e.ctrlKey || e.metaKey) && e.code === "KeyC" && !window.getSelection()?.toString()) {
        // Nothing selected in the popup: Ctrl+C copies the translation, Ctrl+Shift+C the original.
        e.preventDefault();
        void (e.shiftKey ? copyOriginal() : copyTranslation());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [picking, choosing, close, copyTranslation, copyOriginal]);

  const togglePin = () => {
    setPinned(!pinned);
    void api.popupPin(!pinned);
  };

  const langs = res ? `${langName(res.source, lang)} → ${langName(res.target, lang)}` : `→ ${langName(to, lang)}`;

  return (
    <div className="popup-root" ref={root}>
      <div className="popup-head" data-tauri-drag-region>
        <Logo size={15} />
        <button
          className="lang-btn small"
          title={t("popup.target")}
          onClick={() => {
            setChoosing(false);
            setPicking(!picking);
          }}
        >
          {langs}
          <ChevronDown size={13} />
        </button>
        <div className="drag" data-tauri-drag-region />
        <button
          className={"btn icon" + (pinned ? " on" : "")}
          title={pinned ? t("popup.unpin") : t("popup.pin")}
          onClick={togglePin}
        >
          {pinned ? <PinOff size={15} /> : <Pin size={15} />}
        </button>
        <button
          className="btn icon"
          title={t("popup.openWindow")}
          onClick={() => {
            void api.openMain(text);
            close();
          }}
        >
          <AppWindow size={15} />
        </button>
        <button className="btn icon" title={t("common.close")} onClick={close}>
          <X size={16} />
        </button>
      </div>

      {busy && <Progress />}

      {picking && (
        <LangList
          inline
          value={to}
          onPick={(c) => {
            setPicking(false);
            void setTarget(c);
          }}
          onClose={() => setPicking(false)}
        />
      )}

      <div className={"popup-body" + (busy && (res || error) ? " stale" : "")}>
        {error ? (
          <>
            <div className="error">{error}</div>
            <TryOther openSettings={openSettings} />
          </>
        ) : res ? (
          <>
            <div className="popup-text">{res.text}</div>
            <Dict entries={res.dict} />
            {res.fallbackError && (
              <div className="popup-note">
                {t("tr.viaFallback", { engine: engineName(res.engine) })}. {errorText(lang, res.fallbackError)}
              </div>
            )}
          </>
        ) : (
          <Working engine={engine} since={since} />
        )}
        {text && (
          <div
            className={"popup-orig" + (fullOriginal ? " full" : "")}
            title={fullOriginal ? undefined : t("popup.original")}
            onClick={() => setFullOriginal(true)}
          >
            {text}
          </div>
        )}
      </div>

      <div className="popup-foot">
        <CopyButton
          text={res && !error ? res.text : ""}
          title={t("tr.copy") + " (Ctrl+C)"}
          label={t("popup.copyTr")}
          size={13}
          flash={flashTr}
        />
        <CopyButton
          text={text}
          title={t("tr.copyOriginal") + " (Ctrl+Shift+C)"}
          label={t("popup.copyOrig")}
          size={13}
          flash={flashOrig}
        />
        <span className="grow" />
        {busy && (res || error) && <Elapsed since={since} />}
        {!busy && res && !error && took >= 1000 && (
          <span className="engine-tag" title={t("tr.took", { time: duration(took) })}>
            {duration(took)}
          </span>
        )}
        <EngineButton
          open={choosing}
          onToggle={() => {
            setPicking(false);
            setChoosing(!choosing);
          }}
        />
      </div>
      {choosing && (
        <div className="popup-engines">
          <EngineList onlyReady onDone={() => setChoosing(false)} openSettings={openSettings} />
        </div>
      )}
    </div>
  );
}
