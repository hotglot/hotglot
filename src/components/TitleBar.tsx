import { useEffect, useState } from "react";
import { Copy, History, Minus, Moon, Settings, Square, Sun, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../lib/api";
import { useStore, useT } from "../lib/store";
import { Logo } from "./common";

/** Windows has no frame around the window: these are its buttons. */
function WindowControls() {
  const t = useT();
  const [max, setMax] = useState(false);
  useEffect(() => {
    const w = getCurrentWindow();
    void w.isMaximized().then(setMax);
    const un = w.onResized(() => void w.isMaximized().then(setMax));
    return () => void un.then((f) => f());
  }, []);
  const w = getCurrentWindow();
  return (
    <div className="winctl">
      <button title={t("win.minimize")} onClick={() => void w.minimize()}>
        <Minus size={16} />
      </button>
      <button title={t("win.maximize")} onClick={() => void w.toggleMaximize()}>
        {max ? <Copy size={13} style={{ transform: "scaleX(-1)" }} /> : <Square size={13} />}
      </button>
      <button className="close" title={t("win.close")} onClick={() => void w.close()}>
        <X size={17} />
      </button>
    </div>
  );
}

export function TitleBar() {
  const t = useT();
  const platform = useStore((s) => s.platform);
  const theme = useStore((s) => s.theme);
  const historyOpen = useStore((s) => s.historyOpen);

  return (
    <div className={`titlebar ${platform}`} data-tauri-drag-region>
      {/* Linux keeps the system frame, whose title bar already shows the icon and the name. */}
      {platform !== "linux" && (
        <div className="logo" data-tauri-drag-region>
          <Logo size={18} />
          Hotglot
        </div>
      )}
      <div className="drag" data-tauri-drag-region />
      <button
        className={"btn icon" + (historyOpen ? " on" : "")}
        title={t("hist.open")}
        onClick={() => useStore.getState().openHistory(!historyOpen)}
      >
        <History size={17} />
      </button>
      <button
        className="btn icon"
        title={theme === "dark" ? t("theme.toLight") : t("theme.toDark")}
        onClick={() => useStore.getState().toggleTheme()}
      >
        {theme === "dark" ? <Sun size={17} /> : <Moon size={17} />}
      </button>
      <button className="btn icon" title={t("menu.settings")} onClick={() => useStore.getState().openSettings(true)}>
        <Settings size={17} />
      </button>
      {isTauri && platform === "windows" ? <WindowControls /> : <div style={{ width: 6 }} />}
    </div>
  );
}
