import { useEffect, useLayoutEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, isTauri, on, windowKind } from "./lib/api";
import { useStore } from "./lib/store";
import { MainView } from "./components/MainView";
import { PopupView } from "./components/PopupView";
import { HistoryPanel } from "./components/HistoryPanel";
import { SettingsDialog } from "./components/SettingsDialog";
import { TitleBar } from "./components/TitleBar";
import { useUpdateEvents } from "./components/Updates";

function MainWindow() {
  const settingsOpen = useStore((s) => s.settingsOpen);
  const historyOpen = useStore((s) => s.historyOpen);
  useUpdateEvents();

  // Drawn: show the window (unless the system started the app into the tray).
  useLayoutEffect(() => void api.mainReady(), []);

  useEffect(() => on("open-settings", () => useStore.getState().openSettings(true)), []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useStore.getState();
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.code === "KeyH") {
        e.preventDefault();
        if (!s.settingsOpen) s.openHistory(!s.historyOpen);
        return;
      }
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (s.settingsOpen) s.openSettings(false);
      else if (s.historyOpen) s.openHistory(false);
      else if (isTauri && s.settings.closeToTray) void getCurrentWindow().hide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="app">
      <TitleBar />
      <div className="main-area">
        <MainView />
        {historyOpen && <HistoryPanel />}
      </div>
      {settingsOpen && <SettingsDialog />}
    </div>
  );
}

export default function App() {
  const ready = useStore((s) => s.ready);
  useEffect(() => void useStore.getState().init(), []);
  if (!ready) return null;
  return windowKind() === "popup" ? <PopupView /> : <MainWindow />;
}
