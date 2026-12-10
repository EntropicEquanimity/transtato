import { bookPrefixFromUrl, guessLang, novelTitleFromPage, siteFromUrl } from "./pageInfo";

describe("pageInfo", () => {
  it("book prefix drops the chapter part of the address", () => {
    expect(bookPrefixFromUrl("https://www.qidian.com/chapter/1036370336/745555034/")).toBe(
      "https://www.qidian.com/chapter/1036370336/"
    );
    expect(bookPrefixFromUrl("https://example-novels.test/book/2041/chapter/13")).toBe(
      "https://example-novels.test/book/2041/chapter/"
    );
    expect(bookPrefixFromUrl("https://www.jjwxc.net/onebook.php?novelid=123&chapterid=5")).toBe(
      "https://www.jjwxc.net/onebook.php?novelid=123"
    );
    expect(bookPrefixFromUrl("not a url")).toBe("");
  });

  it("site name drops www", () => {
    expect(siteFromUrl("https://www.qidian.com/x")).toBe("qidian.com");
  });

  it("novel title comes from the tab title without chapter or site", () => {
    expect(novelTitleFromPage("第十三章 山门_问道无声_起点中文网", "第十三章 山门")).toBe("问道无声");
    expect(novelTitleFromPage("问道无声")).toBe("问道无声");
  });

  it("guesses the language from the text", () => {
    expect(guessLang("雪の積もった石段を登っていった。")).toBe("ja");
    expect(guessLang("눈 덮인 돌계단을 올라갔다.")).toBe("ko");
    expect(guessLang("山门前落满了雪。")).toBe("zh");
  });
});
