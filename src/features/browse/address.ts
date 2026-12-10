export type SearchEngine = "duckduckgo" | "google" | "bing" | "baidu";

export const SEARCH_ENGINES: { id: SearchEngine; label: string }[] = [
  { id: "duckduckgo", label: "DuckDuckGo" },
  { id: "google", label: "Google" },
  { id: "bing", label: "Bing" },
  { id: "baidu", label: "Baidu" },
];

const SEARCH_URL: Record<SearchEngine, string> = {
  duckduckgo: "https://duckduckgo.com/?q=",
  google: "https://www.google.com/search?q=",
  bing: "https://www.bing.com/search?q=",
  baidu: "https://www.baidu.com/s?wd=",
};

export function isSearchEngine(v: unknown): v is SearchEngine {
  return typeof v === "string" && v in SEARCH_URL;
}

const HAS_SCHEME = /^[a-z][a-z0-9+.-]*:\/\//i;
const LOCAL = /^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d+)?([/?#]\S*)?$/i;

const ABOUT = /^about:\S*$/i;
const HOST = /^([\p{L}\p{N}]([\p{L}\p{N}-]*[\p{L}\p{N}])?\.)+\p{L}{2,}(:\d+)?([/?#]\S*)?$/iu;

/** Turns what was typed in the address bar into a web address, or a search for it. */
export function resolveAddress(input: string, engine: SearchEngine): string {
  const text = input.trim();
  if (HAS_SCHEME.test(text)) return text;
  if (ABOUT.test(text)) return text;
  if (LOCAL.test(text)) return `http://${text}`;
  if (HOST.test(text)) return `https://${text}`;
  return SEARCH_URL[engine] + encodeURIComponent(text);
}
