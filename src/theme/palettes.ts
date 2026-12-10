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
  light: { bg: "#F6F7F9", panel: "#FFFFFF", nav: "#EEF0F3", border: "#D5D9E0", text: "#15181D", muted: "#555C68", accent: "#F2B544", onAccent: "#1A1408", ink: "#8A5A00", sel: "#E2E5EA" },
  dark: { bg: "#0F1115", panel: "#161920", nav: "#13161C", border: "#2A2F38", text: "#E6E8EC", muted: "#AEB4BF", accent: "#F2B544", onAccent: "#1A1408", ink: "#F2C66B", sel: "#20242C" },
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
}
