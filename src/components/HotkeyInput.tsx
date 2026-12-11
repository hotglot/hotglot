import { useState } from "react";
import { api } from "../lib/api";
import { useStore, useT } from "../lib/store";

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta", "AltGraph", "OS"]);

/**
 * A pressed combination in the form the backend parses: "Ctrl+Alt+H".
 * `null`: only modifiers so far; `""`: a key without a modifier.
 */
function comboOf(e: KeyboardEvent, mac: boolean): string | null {
  if (MODIFIER_KEYS.has(e.key)) return null;
  // e.code is the physical key: the same in every keyboard layout.
  const code = e.code;
  const key = /^Key[A-Z]$/.test(code) ? code.slice(3) : /^Digit\d$/.test(code) ? code.slice(5) : code;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push(mac ? "Cmd" : "Super");
  if (!mods.length && !/^F\d{1,2}$/.test(key)) return "";
  return [...mods, key].join("+");
}

/** A field that records a key combination. The current hotkeys are off meanwhile. */
export function HotkeyInput({ value, onChange }: { value: string; onChange: (combo: string) => void }) {
  const t = useT();
  const mac = useStore((s) => s.platform === "macos");
  const [rec, setRec] = useState(false);
  const [msg, setMsg] = useState("");

  const record = (on: boolean) => {
    if (on === rec) return;
    setRec(on);
    setMsg("");
    void api.hotkeysSuspend(on);
  };

  return (
    <div className="hotkey-wrap">
      <button
        className={"hotkey" + (rec ? " rec" : "")}
        onClick={() => record(true)}
        onBlur={() => record(false)}
        onKeyDown={(e) => {
          if (!rec) {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              record(true);
            }
            return;
          }
          e.preventDefault();
          e.stopPropagation();
          const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
          if (bare && e.key === "Escape") return record(false);
          if (bare && (e.key === "Backspace" || e.key === "Delete")) {
            record(false);
            onChange("");
            return;
          }
          const combo = comboOf(e.nativeEvent, mac);
          if (combo === null) return;
          if (combo === "") {
            setMsg(t("set.hkNeedMod"));
            return;
          }
          record(false);
          onChange(combo);
        }}
      >
        {rec ? t("set.hkPress") : value || t("set.hkOff")}
      </button>
      {msg && <div className="warn">{msg}</div>}
    </div>
  );
}
