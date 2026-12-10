import React, { createContext, useState, useEffect, useCallback } from "react";
import { ThemeName, palettes, DEFAULT_THEME, applyTheme } from "./palettes";
import { getSetting, setSetting } from "../lib/ipc";

const ThemeContext = createContext<{
  theme: ThemeName;
  setTheme: (t: ThemeName) => void;
} | null>(null);

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [theme, setThemeState] = useState<ThemeName>(DEFAULT_THEME);

  useEffect(() => {
    getSetting<ThemeName>("theme", DEFAULT_THEME).then((saved) => {
      if (saved in palettes) {
        setThemeState(saved);
      }
    });
  }, []);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  const setTheme = useCallback((t: ThemeName) => {
    setThemeState(t);
    setSetting("theme", t);
  }, []);

  return (
    <ThemeContext.Provider value={{ theme, setTheme }}>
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
