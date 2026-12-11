import { useMemo, useState } from "react";
import { Check, ChevronDown, Settings2 } from "lucide-react";
import { ENGINES, engineName, engineReady } from "../lib/engines";
import { useStore, useT } from "../lib/store";

/**
 * The services, the chosen one ticked. One that needs a key, address or model
 * first opens its settings instead. `onlyReady` (the popup): only services
 * that are set up, and the chosen one; picking never leaves the popup.
 */
export function EngineList({
  onDone,
  openSettings,
  onlyReady,
}: {
  onDone(): void;
  openSettings(): void;
  onlyReady?: boolean;
}) {
  const t = useT();
  const s = useStore((st) => st.settings);
  const keys = useStore((st) => st.keys);
  const setEngine = useStore((st) => st.setEngine);
  const list = ENGINES.filter((e) => !onlyReady || e.id === s.engine || engineReady(e, s, keys));

  return (
    <div className="engine-list" role="menu">
      {list.map((e) => {
        const ready = engineReady(e, s, keys);
        return (
          <button
            key={e.id}
            role="menuitem"
            className={"engine-item" + (e.id === s.engine ? " sel" : "") + (ready ? "" : " unready")}
            onClick={() => {
              void setEngine(e.id);
              onDone();
              if (!ready && !onlyReady) openSettings();
            }}
          >
            <span className="tick">{e.id === s.engine && <Check size={14} />}</span>
            <span className="grow">{e.name}</span>
            {!ready && <span className="setup">{t("tr.needSetup")}</span>}
          </button>
        );
      })}
      <div className="engine-sep" />
      <button
        role="menuitem"
        className="engine-item"
        onClick={() => {
          onDone();
          openSettings();
        }}
      >
        <span className="tick">
          <Settings2 size={14} />
        </span>
        <span className="grow">{t("tr.engineSettings")}</span>
      </button>
    </div>
  );
}

/**
 * "Google Translate ▾" under the translation. In the main window the list
 * opens above the button; in the popup (`inline`) it is drawn by the caller
 * with <EngineList>, so the small window grows to hold it.
 */
export function EngineButton({ open, onToggle }: { open: boolean; onToggle(): void }) {
  const t = useT();
  const engine = useStore((st) => st.settings.engine);
  return (
    <button className={"engine-btn" + (open ? " open" : "")} title={t("tr.engineMenu")} onClick={onToggle}>
      {engineName(engine)}
      <ChevronDown size={13} />
    </button>
  );
}

/** The button with its list above it: the main window. */
export function EngineMenu({ openSettings }: { openSettings(): void }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="engine-menu">
      <EngineButton open={open} onToggle={() => setOpen(!open)} />
      {open && (
        <>
          <div className="menu-backdrop" onMouseDown={() => setOpen(false)} />
          <div className="engine-pop">
            <EngineList onDone={() => setOpen(false)} openSettings={openSettings} />
          </div>
        </>
      )}
    </div>
  );
}

/**
 * Under an error: the other services that are set up, one click each. The
 * pick becomes the chosen service and the text is translated again.
 */
export function TryOther({ failed, openSettings }: { failed?: string; openSettings(): void }) {
  const t = useT();
  const s = useStore((st) => st.settings);
  const keys = useStore((st) => st.keys);
  const setEngine = useStore((st) => st.setEngine);
  const others = useMemo(
    () => ENGINES.filter((e) => e.id !== s.engine && e.id !== failed && engineReady(e, s, keys)),
    [s, keys, failed],
  );

  return (
    <div className="try-other">
      {others.length > 0 && <span>{t("tr.tryOther")}</span>}
      {others.map((e) => (
        <button key={e.id} className="chip" onClick={() => void setEngine(e.id)}>
          {e.name}
        </button>
      ))}
      <button className="chip ghost" onClick={openSettings}>
        <Settings2 size={13} />
        {t("tr.engineSettings")}
      </button>
    </div>
  );
}
