export type ThemeName = "light" | "dark" | "highContrast" | "green" | "blue" | "orange";

export interface Palette {
  bg: string; panel: string; nav: string; border: string; text: string;
  muted: string; accent: string; onAccent: string; ink: string; sel: string;
}

export const themeLabels: Record<ThemeName, string> = {
  light: "Light", dark: "Dark", highContrast: "High contrast", green: "Green", blue: "Blue", orange: "Orange",
};

/** Exactly the palettes approved in the mockup (Settings > Appearance). */
export const palettes: Record<ThemeName, Palette> = {
  light: { bg: "#F6F7F9", panel: "#FFFFFF", nav: "#EEF0F3", border: "#D5D9E0", text: "#15181D", muted: "#555C68", accent: "#5B5BD6", onAccent: "#FFFFFF", ink: "#3E3EB8", sel: "#E2E5EA" },
  dark: { bg: "#0F1115", panel: "#161920", nav: "#13161C", border: "#2A2F38", text: "#E6E8EC", muted: "#AEB4BF", accent: "#8B8CF8", onAccent: "#0B0B24", ink: "#A9AAFF", sel: "#20242C" },
  highContrast: { bg: "#000000", panel: "#000000", nav: "#000000", border: "#FFFFFF", text: "#FFFFFF", muted: "#FFFFFF", accent: "#FFE500", onAccent: "#000000", ink: "#FFE500", sel: "#333333" },
  green: { bg: "#0E1512", panel: "#141D19", nav: "#111915", border: "#2A3B33", text: "#E4EEE9", muted: "#A6B8AF", accent: "#5CD69A", onAccent: "#06150E", ink: "#7EE3B1", sel: "#1B2822" },
  blue: { bg: "#0D1220", panel: "#131A2B", nav: "#101626", border: "#2A3550", text: "#E4E9F3", muted: "#A5B0C6", accent: "#6EA8FE", onAccent: "#06122A", ink: "#8DBBFF", sel: "#1A2338" },
  orange: { bg: "#17110D", panel: "#1F1712", nav: "#1A130F", border: "#3D2E23", text: "#F2E9E2", muted: "#C2B1A4", accent: "#FF9A4D", onAccent: "#1E0E02", ink: "#FFB27A", sel: "#2A1F18" },
};

export const DEFAULT_THEME: ThemeName = "dark";

/** Set --tt-<key> CSS variables on the given element (default: document root). */
export function applyTheme(name: ThemeName, el: HTMLElement = document.documentElement): void {
  const p = palettes[name];
  for (const [k, v] of Object.entries(p)) el.style.setProperty(`--tt-${k}`, v);
  el.dataset.theme = name;
  // Native parts (select pop-ups, scrollbars) follow the palette's lightness.
  const n = parseInt(p.bg.slice(1), 16);
  const lum = 0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255);
  el.style.colorScheme = lum < 128 ? "dark" : "light";
}

export type ButtonColorName = "blue" | "indigo" | "violet" | "pink" | "red" | "teal" | "green" | "slate";

export const buttonColorLabels: Record<ButtonColorName, string> = {
  blue: "Blue", indigo: "Indigo", violet: "Violet", pink: "Pink", red: "Red", teal: "Teal", green: "Green", slate: "Slate",
};

/** Accent (button fill) and ink (accent text) per swatch, for light and dark schemes. */
export const buttonColors: Record<ButtonColorName, { light: { accent: string; ink: string }; dark: { accent: string; ink: string } }> = {
  blue: { light: { accent: "#2563EB", ink: "#1D4ED8" }, dark: { accent: "#6EA8FE", ink: "#8DBBFF" } },
  indigo: { light: { accent: "#4F46E5", ink: "#3730A3" }, dark: { accent: "#8B8CF8", ink: "#A9AAFF" } },
  violet: { light: { accent: "#7C3AED", ink: "#5B21B6" }, dark: { accent: "#A78BFA", ink: "#C4B5FD" } },
  pink: { light: { accent: "#DB2777", ink: "#9D174D" }, dark: { accent: "#F472B6", ink: "#F9A8D4" } },
  red: { light: { accent: "#DC2626", ink: "#991B1B" }, dark: { accent: "#F87171", ink: "#FCA5A5" } },
  teal: { light: { accent: "#0D9488", ink: "#0F766E" }, dark: { accent: "#2DD4BF", ink: "#5EEAD4" } },
  green: { light: { accent: "#16A34A", ink: "#166534" }, dark: { accent: "#4ADE80", ink: "#86EFAC" } },
  slate: { light: { accent: "#475569", ink: "#334155" }, dark: { accent: "#94A3B8", ink: "#CBD5E1" } },
};

export function isButtonColor(v: unknown): v is ButtonColorName {
  return typeof v === "string" && Object.prototype.hasOwnProperty.call(buttonColors, v);
}

function channel(c: number): number {
  const x = c / 255;
  return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
}

/** WCAG relative luminance of a #RRGGBB colour. */
export function luminance(hex: string): number {
  const n = parseInt(hex.slice(1), 16);
  return 0.2126 * channel((n >> 16) & 255) + 0.7152 * channel((n >> 8) & 255) + 0.0722 * channel(n & 255);
}

/** WCAG contrast ratio between two #RRGGBB colours (1 to 21). */
export function contrastRatio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** White or near-black, whichever reads better on the given fill (always at least 4.5:1). */
export function onAccentFor(accent: string): string {
  const white = "#FFFFFF";
  const dark = "#0B0B24";
  return contrastRatio(accent, white) >= contrastRatio(accent, dark) ? white : dark;
}

/** Overrides the accent variables on top of the active scheme; null leaves the scheme's own. Call after applyTheme. */
export function applyButtonColor(
  color: ButtonColorName | null,
  theme: ThemeName,
  el: HTMLElement = document.documentElement
): void {
  const keys = ["accent", "onAccent", "ink"];
  if (!color) {
    for (const k of keys) el.style.setProperty(`--tt-${k}`, palettes[theme][k as keyof Palette]);
    delete el.dataset.buttonColor;
    return;
  }
  const dark = luminance(palettes[theme].bg) < 0.4;
  const pick = buttonColors[color][dark ? "dark" : "light"];
  el.style.setProperty("--tt-accent", pick.accent);
  el.style.setProperty("--tt-onAccent", onAccentFor(pick.accent));
  el.style.setProperty("--tt-ink", pick.ink);
  el.dataset.buttonColor = color;
}
