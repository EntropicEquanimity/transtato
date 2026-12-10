import { NavLink, Navigate, useParams } from "react-router-dom";
import EnginesTab from "./EnginesTab";
import AppearanceTab from "./AppearanceTab";
import ExportTab from "./ExportTab";
import BrowserTab from "./BrowserTab";
import WordPressTab from "./WordPressTab";
import NarrationTab from "./NarrationTab";
import UpdatesTab from "./UpdatesTab";
import AboutTab from "./AboutTab";

const tabs: { slug: string; label: string; Component: () => React.JSX.Element }[] = [
  { slug: "engines", label: "Engines", Component: EnginesTab },
  { slug: "appearance", label: "Appearance", Component: AppearanceTab },
  { slug: "export", label: "Saving and export", Component: ExportTab },
  { slug: "browser", label: "Browser and logins", Component: BrowserTab },
  { slug: "wordpress", label: "WordPress", Component: WordPressTab },
  { slug: "narration", label: "Narration", Component: NarrationTab },
  { slug: "updates", label: "Updates", Component: UpdatesTab },
  { slug: "about", label: "About and credits", Component: AboutTab },
];

export default function SettingsPage() {
  const { tab } = useParams();
  if (!tab) return <Navigate to="/settings/engines" replace />;
  const current = tabs.find((t) => t.slug === tab);
  if (!current) return <Navigate to="/settings/engines" replace />;
  const { Component } = current;

  return (
    <main className="flex-1 min-w-0 px-[32px] py-[28px]">
      <h1 className="text-[26px] font-semibold tracking-tight mb-[16px]">Settings</h1>
      <div role="tablist" aria-label="Settings sections" className="flex gap-[4px] border-b border-[var(--tt-border)] mb-[20px]">
        {tabs.map((t) => (
          <NavLink
            key={t.slug}
            to={`/settings/${t.slug}`}
            role="tab"
            data-tour={`settings-tab-${t.slug}`}
            aria-selected={t.slug === tab}
            className={({ isActive }) =>
              `px-[14px] py-[10px] -mb-px text-[14px] no-underline border-b-2 ${
                isActive
                  ? "border-[var(--tt-accent)] text-[var(--tt-text)] font-semibold"
                  : "border-transparent text-[var(--tt-muted)]"
              }`
            }
          >
            {t.label}
          </NavLink>
        ))}
      </div>
      <Component />
    </main>
  );
}
