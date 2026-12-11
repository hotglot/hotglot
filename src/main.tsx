import ReactDOM from "react-dom/client";
import App from "./App";
import { windowKind } from "./lib/api";
import "./styles.css";

// The popup's page is as tall as its content: the window follows it.
if (windowKind() === "popup") document.documentElement.classList.add("popup");

// The WebView's own right-click menu (Back, Reload, Print…) only where it
// helps: text fields and selected text.
document.addEventListener("contextmenu", (e) => {
  const el = e.target as HTMLElement;
  if (el.closest("textarea, input") || window.getSelection()?.toString()) return;
  e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
