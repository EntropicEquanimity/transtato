import { NavLink, Navigate, Routes, Route } from "react-router-dom";
import type { ReactNode } from "react";
import LibraryPage from "@/features/library/LibraryPage";
import TranslatePage from "@/features/translate/TranslatePage";
import BrowsePage from "@/features/browse/BrowsePage";
import SettingsPage from "@/features/settings/SettingsPage";
import UsageMeter from "@/features/settings/UsageMeter";
import UpdateBanner from "@/components/UpdateBanner";
import HelpMenu from "@/features/onboarding/HelpMenu";
import TitleBar from "@/components/TitleBar";
import { useFirstRunTour } from "@/features/onboarding/useTour";

const navLinks: { to: string; label: string; pill?: string }[] = [
  { to: "/library", label: "Library" },
  { to: "/translate", label: "Translate" },
  { to: "/browse", label: "Browse" },
  { to: "/glossary", label: "Glossary", pill: "Coming soon" },
  { to: "/settings", label: "Settings" },
];

export function Sidebar() {
  return (
    <nav
      aria-label="Main"
      data-tour="sidebar"
      className="w-[220px] h-full self-start sticky top-0 flex flex-col gap-[6px] bg-[var(--tt-nav)] border-r border-[var(--tt-border)] px-[12px] py-[20px] shrink-0"
    >
      <div className="flex items-center gap-[10px] mb-[14px] px-[12px]">
        <div
          aria-hidden
          className="w-[30px] h-[30px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-bold flex items-center justify-center text-[16px] shrink-0"
        >
          T
        </div>
        <span className="font-bold text-[16px] text-[var(--tt-text)]">
          Transtato
        </span>
      </div>

      {navLinks.map(({ to, label, pill }) => (
        <NavLink
          key={to}
          to={to}
          data-tour={`nav-${label.toLowerCase()}`}
          className={({ isActive }) =>
            [
              "flex items-center gap-[8px] px-[12px] py-[10px] rounded-lg text-[14px] no-underline transition-colors",
              isActive
                ? "bg-[var(--tt-sel)] text-[var(--tt-text)] font-medium"
                : "text-[var(--tt-muted)] hover:text-[var(--tt-text)]",
            ].join(" ")
          }
        >
          {label}
          {pill && (
            <span className="text-[11px] text-[var(--tt-muted)] bg-[var(--tt-border)] rounded-full px-[6px] py-[1px] leading-[1.4]">
              {pill}
            </span>
          )}
        </NavLink>
      ))}
      <UsageMeter />
      <HelpMenu />
    </nav>
  );
}

function Page({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <main className="flex-1 min-w-0 px-[32px] py-[28px]">
      <h1 className="text-[26px] font-semibold tracking-tight mb-[16px]">
        {title}
      </h1>
      {children}
    </main>
  );
}

export default function App() {
  useFirstRunTour();
  return (
    <div
      className="h-screen flex flex-col bg-[var(--tt-bg)] text-[var(--tt-text)]"
      style={{
        fontFamily: 'Inter, "Noto Sans SC", system-ui, sans-serif',
      }}
    >
      <TitleBar />
      <div className="flex-1 min-h-0 flex overflow-y-auto">
      <Sidebar />
      <UpdateBanner />
      <Routes>
        <Route path="/" element={<Navigate to="/library" replace />} />
        <Route path="/library" element={<LibraryPage />} />
        <Route
          path="/translate/:chapterId?"
          element={<TranslatePage />}
        />
        <Route path="/browse" element={<BrowsePage />} />
        <Route
          path="/glossary"
          element={
            <Page title="Glossary">
              <p className="text-[var(--tt-muted)]">
                The glossary arrives in the next update.
              </p>
            </Page>
          }
        />
        <Route
          path="/settings/:tab?"
          element={<SettingsPage />}
        />
      </Routes>
      </div>
    </div>
  );
}
