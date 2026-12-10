import { useEffect, useState } from "react";
import { palettes, themeLabels, type ThemeName } from "@/theme/palettes";
import { useTheme } from "@/theme/ThemeProvider";
import { getSetting, setSetting } from "@/lib/ipc";

const names = Object.keys(palettes) as ThemeName[];

export default function AppearanceTab() {
  const { theme, setTheme } = useTheme();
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
