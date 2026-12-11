import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";
import { applyButtonColor, applyTheme, buttonColors, contrastRatio, onAccentFor, palettes, type ThemeName } from "./palettes";
import { ThemeProvider } from "./ThemeProvider";
import AppearanceTab from "@/features/settings/AppearanceTab";
import { getSetting, setSetting } from "@/lib/ipc";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(async (_k: string, d: unknown) => d),
  setSetting: vi.fn(async () => undefined),
}));

const root = () => document.documentElement;

describe("contrast", () => {
  it("rates black on white 21 and picks readable text for every swatch", () => {
    expect(contrastRatio("#000000", "#FFFFFF")).toBeCloseTo(21, 0);
    for (const c of Object.values(buttonColors))
      for (const v of [c.light, c.dark]) expect(contrastRatio(v.accent, onAccentFor(v.accent))).toBeGreaterThanOrEqual(4.5);
  });
});

describe("applyButtonColor", () => {
  it("overrides the accent on both light and dark schemes and clears back to the scheme", () => {
    for (const t of ["light", "dark"] as ThemeName[]) {
      applyTheme(t);
      applyButtonColor("pink", t);
      const k = t === "light" ? "light" : "dark";
      expect(root().style.getPropertyValue("--tt-accent").toLowerCase()).toBe(buttonColors.pink[k].accent.toLowerCase());
      expect(root().dataset.buttonColor).toBe("pink");
      applyButtonColor(null, t);
      expect(root().style.getPropertyValue("--tt-accent").toLowerCase()).toBe(palettes[t].accent.toLowerCase());
      expect(root().dataset.buttonColor).toBeUndefined();
    }
  });
});

describe("Button colour swatches", () => {
  it("marks the saved swatch, applies a click and persists it", async () => {
    vi.mocked(getSetting).mockImplementation(async (k: string, d: unknown) => (k === "buttonColor" ? ("teal" as never) : d) as never);
    render(
      <ThemeProvider>
        <AppearanceTab />
      </ThemeProvider>
    );
    const teal = await screen.findByRole("button", { name: "Teal buttons" });
    await waitFor(() => expect(teal).toHaveAttribute("aria-pressed", "true"));
    expect(screen.getByRole("button", { name: "Blue buttons" })).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(screen.getByRole("button", { name: "Violet buttons" }));
    expect(setSetting).toHaveBeenCalledWith("buttonColor", "violet");
    expect(root().dataset.buttonColor).toBe("violet");
    await userEvent.click(screen.getByRole("button", { name: "Match the colour scheme" }));
    expect(setSetting).toHaveBeenCalledWith("buttonColor", "match");
    expect(root().dataset.buttonColor).toBeUndefined();
  });
});
