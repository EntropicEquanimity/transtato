import { splitParagraphs } from "./split";

describe("splitParagraphs", () => {
  it("splits on blank lines and keeps single newlines inside", () => {
    expect(splitParagraphs("a\nb\n\n\n c \n\n")).toEqual(["a\nb", "c"]);
  });
  it("splits on single newlines when there are no blank lines", () => {
    expect(splitParagraphs("a\r\nb\r\n　c　")).toEqual(["a", "b", "c"]);
  });
  it("drops empty text", () => {
    expect(splitParagraphs(" \n\u3000\n ")).toEqual([]);
  });
});
