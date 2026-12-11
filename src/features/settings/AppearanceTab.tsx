import { useEffect, useState } from "react";
import { palettes, themeLabels, buttonColors, buttonColorLabels, onAccentFor, luminance, type ThemeName, type ButtonColorName } from "@/theme/palettes";
import { useTheme } from "@/theme/ThemeProvider";
import { getSetting, setSetting } from "@/lib/ipc";

const names = Object.keys(palettes) as ThemeName[];

export default function AppearanceTab() {
  const { theme, setTheme, buttonColor, setButtonColor } = useTheme();
  const [highlights, setHighlights] = useState(true);

  useEffect(() => {
    getSetting<boolean>("diffHighlights", true).then(setHighlights).catch(() => {});
  }, []);

  function toggleHighlights(on: boolean) {
    setHighlights(on);
    setSetting("diffHighlights", on).catch(() => {});
  }

  function pick(name: ThemeName) {
    setSetting("theme", name).catch(() => {});
    setTheme(name);
  }

  return (
    <div className="max-w-[760px]">
      <p className="text-[13px] text-[var(--tt-muted)] mb-[14px]">
        Pick a colour scheme. This page previews it as you click.
      </p>
      <div className="grid grid-cols-3 gap-[12px]">
        {names.map((name) => {
          const p = palettes[name];
          const on = theme === name;
          return (
            <button
              key={name}
              type="button"
              aria-pressed={on}
              aria-label={`${themeLabels[name]} theme`}
              onClick={() => pick(name)}
              className="text-left p-[12px] rounded-[12px] flex flex-col gap-[8px]"
              style={{
                background: p.panel,
                color: p.text,
                border: on ? `2px solid ${p.accent}` : `1px solid ${p.border}`,
              }}
            >
              <div
                aria-hidden
                data-testid={`preview-${name}`}
                className="flex h-[64px] rounded-[8px] overflow-hidden"
                style={{ background: p.bg, border: `1px solid ${p.border}` }}
              >
                <div className="w-[28%]" style={{ background: p.nav, borderRight: `1px solid ${p.border}` }} />
                <div className="flex-1 p-[8px] flex flex-col gap-[5px]">
                  <div className="h-[6px] w-[70%] rounded" style={{ background: p.text }} />
                  <div className="h-[6px] w-[50%] rounded" style={{ background: p.muted }} />
                  <div className="h-[10px] w-[34%] rounded-full" style={{ background: p.accent }} />
                </div>
              </div>
              <span className="text-[13px] font-medium">{themeLabels[name]}</span>
            </button>
          );
        })}
      </div>
      <section aria-label="Button colour" className="mt-[18px]">
        <h2 className="text-[15px] font-semibold mb-[4px]">Button colour</h2>
        <p className="text-[13px] text-[var(--tt-muted)] mb-[10px]">
          Changes the colour of buttons and highlights, whichever colour scheme is on.
        </p>
        <div role="group" aria-label="Button colour" className="flex flex-wrap items-center gap-[10px]">
          <button
            type="button"
            aria-pressed={buttonColor === null}
            onClick={() => setButtonColor(null)}
            className="px-[12px] py-[6px] rounded-full border text-[13px] text-[var(--tt-text)]"
            style={{ borderColor: buttonColor === null ? "var(--tt-accent)" : "var(--tt-border)", borderWidth: buttonColor === null ? 2 : 1 }}
          >
            Match the colour scheme
          </button>
          {(Object.keys(buttonColors) as ButtonColorName[]).map((name) => {
            const on = buttonColor === name;
            const fill = buttonColors[name][luminance(palettes[theme].bg) < 0.4 ? "dark" : "light"].accent;
            return (
              <button
                key={name}
                type="button"
                aria-pressed={on}
                aria-label={`${buttonColorLabels[name]} buttons`}
                title={buttonColorLabels[name]}
                onClick={() => setButtonColor(name)}
                className="w-[32px] h-[32px] rounded-full flex items-center justify-center"
                style={{ background: fill, color: onAccentFor(fill), outline: on ? "2px solid var(--tt-text)" : "none", outlineOffset: 2 }}
              >
                {on && (
                  <svg data-testid="check" aria-hidden viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M3 8.5l3.2 3L13 4.5" />
                  </svg>
                )}
              </button>
            );
          })}
        </div>
      </section>
      <label className="mt-[18px] flex items-center gap-[10px] text-[14px]">
        <input
          type="checkbox"
          role="switch"
          checked={highlights}
          onChange={(e) => toggleHighlights(e.target.checked)}
        />
        Highlight where engines disagree
      </label>
    </div>
  );
}
