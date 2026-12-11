import type { Lang } from "@/lib/ipc";

const LABELS: Record<Lang, string> = {
  zh: "Chinese (Simplified)",
  zhHant: "Chinese (Traditional)",
  ja: "Japanese",
  ko: "Korean",
  en: "English",
};

/** The languages a novel can be written in, for a language picker. */
export const SOURCE_LANG_OPTIONS: { value: Lang; label: string }[] = (
  ["zh", "zhHant", "ja", "ko"] as const
).map((value) => ({ value, label: LABELS[value] }));

export function langLabel(lang: Lang): string {
  return LABELS[lang];
}
