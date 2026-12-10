import { describe, it, expect } from "vitest";
import { palettes, applyTheme } from "./palettes";

const EXPECTED_KEYS = [
  "bg",
  "panel",
  "nav",
  "border",
  "text",
  "muted",
  "accent",
  "onAccent",
  "ink",
  "sel",
] as const;

const EXPECTED_THEME_NAMES = [
  "light",
  "dark",
  "highContrast",
  "green",
  "blue",
  "orange",
] as const;

/** Parse "#RRGGBB" (or "#RGB") into 0..1 channel values. */
function hexToRgb01(hex: string): [number, number, number] {
  const h = hex.trim().replace(/^#/, "");
  const full =
    h.length === 3
      ? h
          .split("")
          .map((c) => c + c)
          .join("")
      : h;
  if (!/^[0-9a-fA-F]{6}$/.test(full)) {
    throw new Error(`Invalid hex color: ${hex}`);
  }
  return [
    parseInt(full.slice(0, 2), 16) / 255,
    parseInt(full.slice(2, 4), 16) / 255,
    parseInt(full.slice(4, 6), 16) / 255,
  ];
}

/** WCAG relative luminance of a #RRGGBB color. */
function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb01(hex).map((c) =>
    c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4),
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio between two #RRGGBB colors (1..21). */
function contrastRatio(a: string, b: string): number {
  const la = relativeLuminance(a);
  const lb = relativeLuminance(b);
  const lighter = Math.max(la, lb);
  const darker = Math.min(la, lb);
  return (lighter + 0.05) / (darker + 0.05);
}

describe("palettes", () => {
  it("has exactly the 6 approved palettes, each with exactly the 10 expected keys", () => {
    const names = Object.keys(palettes);
    expect(names).toHaveLength(6);
    expect([...names].sort()).toEqual([...EXPECTED_THEME_NAMES].sort());

    for (const name of EXPECTED_THEME_NAMES) {
      const palette = palettes[name];
      expect(palette, `palette "${name}" is defined`).toBeDefined();
      expect(Object.keys(palette).sort()).toEqual([...EXPECTED_KEYS].sort());
      for (const key of EXPECTED_KEYS) {
        expect(palette[key], `${name}.${key}`).toMatch(/^#[0-9a-fA-F]{6}$/);
      }
    }
  });

  it("light and dark accents are not orange", () => {
    for (const name of ["light", "dark"] as const) {
      const [r, g, b] = hexToRgb01(palettes[name].accent);
      const max = Math.max(r, g, b);
      const d = max - Math.min(r, g, b);
      let hue = 0;
      if (d > 0) {
        if (max === r) hue = ((g - b) / d) % 6;
        else if (max === g) hue = (b - r) / d + 2;
        else hue = (r - g) / d + 4;
        hue = ((hue * 60) + 360) % 360;
      }
      const orange = hue >= 15 && hue <= 50;
      expect(orange, `${name} accent hue ${hue.toFixed(0)}`).toBe(false);
    }
  });

  it("keeps the high-contrast background value", () => {
    expect(palettes.highContrast.bg).toBe("#000000");
  });

  it("meets WCAG AA (>= 4.5) for text/muted/onAccent pairings", () => {
    for (const name of EXPECTED_THEME_NAMES) {
      const p = palettes[name];

      const textOnBg = contrastRatio(p.text, p.bg);
      expect(
        textOnBg,
        `${name}: text on bg (${p.text} on ${p.bg}) = ${textOnBg.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(4.5);

      const mutedOnPanel = contrastRatio(p.muted, p.panel);
      expect(
        mutedOnPanel,
        `${name}: muted on panel (${p.muted} on ${p.panel}) = ${mutedOnPanel.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(4.5);

      const onAccentOnAccent = contrastRatio(p.onAccent, p.accent);
      expect(
        onAccentOnAccent,
        `${name}: onAccent on accent (${p.onAccent} on ${p.accent}) = ${onAccentOnAccent.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe("applyTheme", () => {
  it("sets --tt-accent and data-theme on the given element", () => {
    const el = document.createElement("div");

    applyTheme("green", el);

    expect(el.style.getPropertyValue("--tt-accent")).toBe("#5CD69A");
    expect(el.dataset.theme).toBe("green");
  });
});
