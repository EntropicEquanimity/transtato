import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  onToastState,
  toastAction,
  toastCurrent,
  toastResize,
  type ToastPayload,
} from "@/lib/ipc";
import { applyTheme, palettes, type ThemeName } from "@/theme/palettes";
import GrabToast, { type ToastState } from "./GrabToast";

/**
 * The whole page of the pop-up webview (`index.html?view=toast`), which Rust places over
 * the browser's page view at the bottom-right. Shows the Browse page's pop-up, reports
 * the card's size so the webview fits it, and sends button presses back to the Browse
 * page, which owns the pop-up. The page background is transparent so only the card shows.
 */
export default function ToastView() {
  const [payload, setPayload] = useState<ToastPayload<ToastState> | null>(null);
  const card = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    for (const el of [document.documentElement, document.body, document.getElementById("root")]) {
      if (el) el.style.background = "transparent";
    }
    document.body.style.overflow = "hidden";
    document.body.style.margin = "0";
  }, []);

  useEffect(() => {
    let live = true;
    toastCurrent<ToastState>()
      .then((p) => live && setPayload(p))
      .catch(() => {});
    const unlisten = onToastState<ToastState>(setPayload);
    return () => {
      live = false;
      unlisten.then((f) => f()).catch(() => {});
    };
  }, []);

  const theme = payload?.theme;
  const accent = JSON.stringify(payload?.accent ?? {});
  useEffect(() => {
    if (theme && theme in palettes) applyTheme(theme as ThemeName);
    // The Button colour setting overrides the scheme's accent (sent from the main window).
    for (const [k, v] of Object.entries(JSON.parse(accent) as Record<string, string>)) {
      document.documentElement.style.setProperty(k, v);
    }
  }, [theme, accent]);

  const toast = payload?.toast ?? null;
  useLayoutEffect(() => {
    const el = card.current;
    if (!toast || !el) return;
    const report = () => {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        toastResize(Math.ceil(r.width), Math.ceil(r.height)).catch(() => {});
      }
    };
    report();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(report);
    ro.observe(el);
    return () => ro.disconnect();
  }, [toast]);

  if (!toast) return null;
  return (
    <div ref={card} className="inline-block align-top">
      <GrabToast
        embedded
        toast={toast}
        onClose={() => toastAction({ kind: "close" }).catch(() => {})}
        onTranslate={(chapterId) => toastAction({ kind: "translate", chapterId }).catch(() => {})}
      />
    </div>
  );
}
