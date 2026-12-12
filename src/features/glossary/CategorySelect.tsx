import { useCallback, useEffect, useMemo, useState } from "react";
import { getSetting, setSetting } from "@/lib/ipc";
import { buttonClass, inputClass } from "@/lib/ui";

export const BUILT_IN_CATEGORIES = [
  "Character",
  "Location",
  "Organization",
  "Title/Rank",
  "Concept",
  "Object",
  "Monster",
  "System Message",
  "Story Title",
];
const SETTING = "glossaryCategories";
const ADD = "__add__";
const NONE = "__none__";

/**
 * The category list: built-ins, then the user's custom ones (setting "glossaryCategories"),
 * then any other category already used in the glossary shown.
 */
export function useCategories(used: string[] = []) {
  const [custom, setCustom] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    getSetting<unknown>(SETTING, null)
      .then((v) => {
        let list: unknown = v;
        if (typeof v === "string") {
          try {
            list = JSON.parse(v);
          } catch {
            list = [];
          }
        }
        if (live && Array.isArray(list)) setCustom(list.filter((x): x is string => typeof x === "string"));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);
  const usedKey = used.join("\n");
  const options = useMemo(() => {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const c of [...BUILT_IN_CATEGORIES, ...custom, ...usedKey.split("\n")]) {
      const name = c.trim();
      if (name && !seen.has(name.toLowerCase())) {
        seen.add(name.toLowerCase());
        out.push(name);
      }
    }
    return out;
  }, [custom, usedKey]);
  /** Saves a custom category; resolves to the name as listed (an existing spelling wins). */
  const add = useCallback(
    async (raw: string) => {
      const name = raw.trim();
      const known = options.find((o) => o.toLowerCase() === name.toLowerCase());
      if (!name || known) return known ?? name;
      const next = [...custom, name];
      setCustom(next);
      try {
        await setSetting(SETTING, JSON.stringify(next));
      } catch {
        /* the category still works for this session */
      }
      return name;
    },
    [custom, options],
  );
  return { options, add };
}

/** A category dropdown with "(none)" and an "Add category…" option. */
export default function CategorySelect({
  value,
  onChange,
  options,
  onAdd,
  label = "Category",
  placeholder,
  className = inputClass,
}: {
  value: string;
  onChange: (category: string) => void;
  options: string[];
  onAdd: (name: string) => Promise<string>;
  label?: string;
  /** When set, the empty choice reads like this and "(none)" is a separate choice that clears. */
  placeholder?: string;
  className?: string;
}) {
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const listed = value && !options.includes(value) ? [...options, value] : options;

  async function commit() {
    if (!name.trim()) return;
    const added = await onAdd(name);
    setName("");
    setAdding(false);
    onChange(added);
  }

  return (
    <>
      <select
        aria-label={label}
        className={className}
        value={adding ? ADD : value}
        onChange={(e) => {
          const v = e.target.value;
          if (v === ADD) setAdding(true);
          else {
            setAdding(false);
            onChange(v === NONE ? "" : v);
          }
        }}
      >
        <option value="">{placeholder ?? "(none)"}</option>
        {placeholder && <option value={NONE}>(none)</option>}
        {listed.map((c) => (
          <option key={c} value={c}>
            {c}
          </option>
        ))}
        <option value={ADD}>Add category…</option>
      </select>
      {adding && (
        <div className="flex gap-[6px] mt-[4px]">
          <input
            aria-label="New category"
            className={inputClass}
            value={name}
            autoFocus
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                e.stopPropagation();
                void commit();
              }
            }}
          />
          <button type="button" className={buttonClass} disabled={!name.trim()} onClick={() => void commit()}>
            Add
          </button>
        </div>
      )}
    </>
  );
}
