import { useCallback, useEffect, useState } from "react";
import { ExternalLink, List, Loader2, RefreshCw, RotateCcw } from "lucide-react";
import type { Key } from "../i18n";
import { api, DEFAULT_SETTINGS } from "../lib/api";
import { ENGINES, engineInfo, type EngineInfo } from "../lib/engines";
import { errorText, secondOf, targetOf, useStore, useT } from "../lib/store";
import type { AiPrompt, KeysStatus, Model, Settings } from "../lib/types";

/** Settings → Translation: the service, its key and options, the fallback one. */
export function EngineSettings() {
  const t = useT();
  const s = useStore((st) => st.settings);
  const update = useStore((st) => st.update);
  const [keys, setKeys] = useState<KeysStatus>({});
  const reloadKeys = useCallback(() => void api.keysStatus().then(setKeys, () => {}), []);
  useEffect(reloadKeys, [reloadKeys]);
  const engine = engineInfo(s.engine) ?? ENGINES[0];

  return (
    <>
      <div className="row">
        <label>{t("set.engine")}</label>
        <select
          value={engine.id}
          onChange={(e) => {
            const id = e.target.value;
            void update({ engine: id, fallback: s.fallback === id ? "" : s.fallback });
          }}
        >
          {ENGINES.map((e) => (
            <option key={e.id} value={e.id}>
              {e.name}
            </option>
          ))}
        </select>
      </div>

      <EnginePanel key={engine.id} engine={engine} keyStatus={keys[engine.id]} onKeyChange={reloadKeys} />

      <div className="row">
        <label>{t("set.fallback")}</label>
        <select value={s.fallback} onChange={(e) => void update({ fallback: e.target.value })}>
          <option value="">{t("set.fallbackNone")}</option>
          {ENGINES.filter((e) => e.id !== engine.id).map((e) => (
            <option key={e.id} value={e.id}>
              {e.name}
            </option>
          ))}
        </select>
      </div>
    </>
  );
}

function EnginePanel(props: { engine: EngineInfo; keyStatus?: "saved" | "env"; onKeyChange(): void }) {
  const { engine } = props;
  const t = useT();
  const s = useStore((st) => st.settings);
  const update = useStore((st) => st.update);
  const set = (patch: Partial<Settings>) => void update(patch);

  return (
    <div className="engine-panel">
      <p className="note">
        {t(`eng.${engine.id}` as Key)}{" "}
        {engine.site && (
          <button className="link" onClick={() => void api.openUrl(engine.site!)}>
            {engine.key ? t("set.getKey") : t("set.download")}
            <ExternalLink size={11} />
          </button>
        )}
      </p>

      {engine.url && <UrlField field={engine.url} />}
      {engine.key && <KeyField engine={engine} status={props.keyStatus} onChange={props.onKeyChange} />}
      {engine.region && (
        <div className="row">
          <label>{t("set.region")}</label>
          <div className="field">
            <TextField
              value={s.microsoftRegion}
              placeholder={t("set.regionHint")}
              onCommit={(v) => set({ microsoftRegion: v })}
            />
          </div>
        </div>
      )}
      {engine.model && <ModelField engine={engine} />}
      <CheckRow engine={engine.id} />
      {engine.ai && <PromptField />}
    </div>
  );
}

/** A text setting saved when the field loses focus or on Enter, not on every key. */
/**
 * Saved on Enter or when it loses focus. `onDone` follows either, changed or
 * not, and Esc: it puts the old value back and is done too.
 */
function TextField(props: {
  value: string;
  placeholder?: string;
  autoFocus?: boolean;
  onCommit(v: string): void;
  onDone?(): void;
}) {
  const [v, setV] = useState(props.value);
  useEffect(() => setV(props.value), [props.value]);
  const commit = () => {
    const x = v.trim();
    if (x !== props.value) props.onCommit(x);
    props.onDone?.();
  };
  return (
    <input
      className="input"
      value={v}
      placeholder={props.placeholder}
      spellCheck={false}
      autoComplete="off"
      autoFocus={props.autoFocus}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        else if (e.key === "Escape" && props.onDone) {
          // Esc here leaves the field, not Settings.
          e.preventDefault();
          e.stopPropagation();
          setV(props.value);
          props.onDone();
        }
      }}
    />
  );
}

/** The server address; ↺ puts the service's own address back. Left empty, it is put back too. */
function UrlField({ field }: { field: NonNullable<EngineInfo["url"]> }) {
  const t = useT();
  const value = useStore((st) => st.settings[field]);
  const update = useStore((st) => st.update);
  const fallback = DEFAULT_SETTINGS[field];
  const set = (v: string) => void update({ [field]: v || fallback } as Partial<Settings>);
  return (
    <div className="row">
      <label>{t("set.url")}</label>
      <div className="field">
        <TextField value={value} placeholder={fallback} onCommit={set} />
        {value !== fallback && (
          <button className="btn icon" title={t("set.urlReset", { url: fallback })} onClick={() => set(fallback)}>
            <RotateCcw size={15} />
          </button>
        )}
      </div>
    </div>
  );
}

/** The key goes to the system keychain; the page only learns whether there is one. */
function KeyField(props: { engine: EngineInfo; status?: "saved" | "env"; onChange(): void }) {
  const t = useT();
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const save = async (key: string) => {
    setBusy(true);
    setError("");
    try {
      await api.keySet(props.engine.id, key);
      setValue("");
      props.onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const placeholder =
    props.status === "saved"
      ? t("set.keySaved")
      : props.status === "env"
        ? t("set.keyEnv")
        : props.engine.key === "optional"
          ? t("set.keyOptional")
          : t("set.keyPaste");

  return (
    <>
      <div className="row">
        <label>{t("set.key")}</label>
        <div className="field">
          <input
            className={"input" + (props.status ? " has-key" : "")}
            type="password"
            value={value}
            placeholder={placeholder}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => setValue(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && value.trim() && void save(value)}
          />
          {value.trim() ? (
            <button className="btn" disabled={busy} onClick={() => void save(value)}>
              {t("set.keySave")}
            </button>
          ) : props.status === "saved" ? (
            <button className="btn" disabled={busy} onClick={() => void save("")}>
              {t("set.keyRemove")}
            </button>
          ) : null}
        </div>
      </div>
      {error && <p className="warn">{error}</p>}
    </>
  );
}

const OTHER = "\u0000other";

/** A list of the service's models, or a name typed by hand. */
function ModelField({ engine }: { engine: EngineInfo }) {
  const t = useT();
  const lang = useStore((st) => st.lang);
  const s = useStore((st) => st.settings);
  const update = useStore((st) => st.update);
  const field = engine.model!;
  const value = s[field];
  const [models, setModels] = useState<Model[]>(() => (engine.models ?? []).map((id) => ({ id, name: id })));
  const [typing, setTyping] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  const load = async () => {
    setLoading(true);
    setError("");
    try {
      const list = await api.engineModels(engine.id);
      if (list.length) setModels(list);
      else setError(t("set.noModels"));
    } catch (e) {
      setError(errorText(lang, e));
    } finally {
      setLoading(false);
    }
  };

  // Ollama is on this computer: its list costs nothing. (The panel is made
  // anew for every service, so this runs once per service shown.)
  useEffect(() => {
    if (engine.id === "ollama") void load();
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const set = (v: string) => void update({ [field]: v } as Partial<Settings>);
  const options = value && !models.some((m) => m.id === value) ? [{ id: value, name: value }, ...models] : models;
  const asList = options.length > 0 && !typing;

  return (
    <>
      <div className="row">
        <label>{t("set.model")}</label>
        <div className="field">
          {asList ? (
            <select value={value} onChange={(e) => (e.target.value === OTHER ? setTyping(true) : set(e.target.value))}>
              {!value && <option value="">—</option>}
              {options.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
              <option value={OTHER}>{t("set.modelOther")}</option>
            </select>
          ) : (
            <TextField
              value={value}
              placeholder={t("set.modelHint")}
              autoFocus={typing}
              onCommit={set}
              onDone={() => setTyping(false)}
            />
          )}
          {typing && (
            <button
              className="btn icon"
              title={t("set.modelList")}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setTyping(false)}
            >
              <List size={15} />
            </button>
          )}
          <button className="btn icon" title={t("set.loadModels")} disabled={loading} onClick={() => void load()}>
            {loading ? <Loader2 size={15} className="spin" /> : <RefreshCw size={15} />}
          </button>
        </div>
      </div>
      {error && <p className="warn">{error}</p>}
    </>
  );
}

/** Translates a sample with this service alone: does the key, address, model work? */
function CheckRow({ engine }: { engine: string }) {
  const t = useT();
  const lang = useStore((st) => st.lang);
  const s = useStore((st) => st.settings);
  const [busy, setBusy] = useState(false);
  const [ok, setOk] = useState("");
  const [error, setError] = useState("");

  const run = async () => {
    setBusy(true);
    setOk("");
    setError("");
    const target = targetOf(s, lang);
    const to = target === "en" ? (lang === "en" ? "de" : lang) : target;
    try {
      const r = await api.translate("Hello! How are you today?", "en", to, "", engine);
      setOk(r.text);
    } catch (e) {
      setError(errorText(lang, e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <div className="row check-row">
        {ok ? <span className="ok">✓ {t("set.checkOk", { text: ok })}</span> : <span className="grow" />}
        <button className="btn" disabled={busy} onClick={() => void run()}>
          {busy && <Loader2 size={14} className="spin" />}
          {busy ? t("set.checking") : t("set.check")}
        </button>
      </div>
      {error && <p className="warn">{error}</p>}
    </>
  );
}

/** The editable rules of the AI instructions: the default text until changed. */
function PromptField() {
  const t = useT();
  const lang = useStore((st) => st.lang);
  const s = useStore((st) => st.settings);
  const update = useStore((st) => st.update);
  const [info, setInfo] = useState<AiPrompt | null>(null);
  const [text, setText] = useState("");
  const [showAll, setShowAll] = useState(false);
  const to = targetOf(s, lang);
  const second = secondOf(s, to);

  useEffect(() => {
    void api.aiPrompt(to, second).then(setInfo, () => {});
  }, [to, second, s.aiPrompt]);

  const defaults = info?.defaultRules ?? "";
  useEffect(() => setText(s.aiPrompt || defaults), [s.aiPrompt, defaults]);

  // Text equal to the default one is stored as "default": later versions may improve it.
  const commit = () => {
    const v = text.trim();
    const stored = v === defaults.trim() || !v ? "" : v;
    if (stored !== s.aiPrompt) void update({ aiPrompt: stored });
  };

  return (
    <div className="prompt">
      <div className="prompt-head">
        <span>{t("set.prompt")}</span>
        <span className="grow" />
        <button className="link" disabled={!s.aiPrompt} onClick={() => void update({ aiPrompt: "" })}>
          <RotateCcw size={11} />
          {t("set.promptReset")}
        </button>
      </div>
      <textarea
        className="input"
        rows={6}
        value={text}
        spellCheck={false}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
      />
      <p className="note">
        {t("set.promptNote")}{" "}
        <button className="link" onClick={() => setShowAll(!showAll)}>
          {showAll ? t("set.promptHide") : t("set.promptShow")}
        </button>
      </p>
      {showAll && info && <pre className="prompt-full">{info.full}</pre>}
      <p className="note">{t("set.aiNote")}</p>
    </div>
  );
}
