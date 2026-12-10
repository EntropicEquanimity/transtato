import { useEffect, useState } from "react";
import { getSetting, setSetting } from "@/lib/ipc";
import { DEFAULT_WP_SITE } from "@/features/wordpress/post";

export default function WordPressTab() {
  const [site, setSite] = useState(DEFAULT_WP_SITE);

  useEffect(() => {
    getSetting<string>("wpSite", DEFAULT_WP_SITE)
      .then(setSite)
      .catch(() => {});
  }, []);

  function change(v: string) {
    setSite(v);
    setSetting("wpSite", v.trim()).catch(() => {});
  }

  return (
    <div className="max-w-[760px] flex flex-col gap-[16px]">
      <p className="text-[13px] text-[var(--tt-muted)]">
        "Create new post" on the translate page opens a new post on this site and fills it in.
      </p>
      <label className="flex flex-col gap-[4px] text-[13px]">
        Site address
        <input
          value={site}
          onChange={(e) => change(e.target.value)}
          className="w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]"
        />
      </label>
    </div>
  );
}
