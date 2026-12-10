import { resolveAddress } from "./address";

describe("resolveAddress", () => {
  const r = (s: string, e: Parameters<typeof resolveAddress>[1] = "duckduckgo") => resolveAddress(s, e);

  it("adds https to a bare domain", () => expect(r("example.com")).toBe("https://example.com"));
  it("keeps an address with a scheme", () => expect(r("http://a.b")).toBe("http://a.b"));
  it("uses http for localhost with a port", () => expect(r("localhost:1420")).toBe("http://localhost:1420"));
  it("uses http for an IP address", () => expect(r("192.168.1.5")).toBe("http://192.168.1.5"));
  it("searches for words with spaces", () =>
    expect(r("reborn chapter 5")).toBe("https://duckduckgo.com/?q=reborn%20chapter%205"));
  it("searches for Chinese text", () => expect(r("重生")).toBe("https://duckduckgo.com/?q=%E9%87%8D%E7%94%9F"));
  it("keeps an address with a scheme even with a space", () =>
    expect(r("https://x.com/a b")).toBe("https://x.com/a b"));
  it("searches for a single word", () => expect(r("reborn")).toBe("https://duckduckgo.com/?q=reborn"));
  it("uses the chosen engine", () => {
    expect(r("重生", "baidu")).toBe("https://www.baidu.com/s?wd=%E9%87%8D%E7%94%9F");
    expect(r("a b", "google")).toBe("https://www.google.com/search?q=a%20b");
    expect(r("a b", "bing")).toBe("https://www.bing.com/search?q=a%20b");
  });
  it("trims the input", () => expect(r("  example.com  ")).toBe("https://example.com"));
});
