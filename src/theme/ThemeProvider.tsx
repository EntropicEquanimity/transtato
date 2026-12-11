import React, { createContext, useState, useEffect, useCallback } from "react";
import { ThemeName, ButtonColorName, palettes, DEFAULT_THEME, applyTheme, applyButtonColor, isButtonColor } from "./palettes";
import { getSetting, setSetting } from "../lib/ipc";

const ThemeContext = createContext<{
  theme: ThemeName;
  setTheme: (t: ThemeName) => void;
  buttonColor: ButtonColorName | null;
  setButtonColor: (c: ButtonColorName | null) => void;
} | null>(null);

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [theme, setThemeState] = useState<ThemeName>(DEFAULT_THEME);

  const [buttonColor, setButtonColorState] = useState<ButtonColorName | null>(null);

  useEffect(() => {
    Promise.all([
      getSetting<ThemeName>("theme", DEFAULT_THEME),
      getSetting<string>("buttonColor", "match"),
    ])
      .then(([savedTheme, savedColor]) => {
        if (savedTheme in palettes) setThemeState(savedTheme);
        if (isButtonColor(savedColor)) setButtonColorState(savedColor);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    applyTheme(theme);
    applyButtonColor(buttonColor, theme);
  }, [theme, buttonColor]);

  const setButtonColor = useCallback((c: ButtonColorName | null) => {
    setButtonColorState(c);
    Promise.resolve(setSetting("buttonColor", c ?? "match")).catch(() => {});
  }, []);

  const setTheme = useCallback((t: ThemeName) => {
    setThemeState(t);
    setSetting("theme", t);
  }, []);

  return (
    <ThemeContext.Provider value={{ theme, setTheme, buttonColor, setButtonColor }}>
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme() {
  const ctx = React.useContext(ThemeContext);
  if (!ctx) {
    throw new Error("useTheme must be used inside ThemeProvider");
  }
  return ctx;
}
