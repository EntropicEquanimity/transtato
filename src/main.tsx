import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import App from "./App";
import { entryView } from "./entry";
import ToastView from "./features/browse/ToastView";
import { applyTheme, DEFAULT_THEME } from "./theme/palettes";
import { ThemeProvider } from "./theme/ThemeProvider";
import "./index.css";

applyTheme(DEFAULT_THEME);

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

if (entryView(window.location.search) === "toast") {
  // The Browse pop-up's own webview: just the card. No router or ThemeProvider (the theme
  // comes with the pop-up, and this webview may only call the pop-up's commands).
  root.render(
    <React.StrictMode>
      <ToastView />
    </React.StrictMode>,
  );
} else {
  root.render(
    <React.StrictMode>
      <HashRouter>
        <ThemeProvider>
          <App />
        </ThemeProvider>
      </HashRouter>
    </React.StrictMode>,
  );
}
