import { entryView } from "./entry";

describe("entryView", () => {
  it("renders only the pop-up for ?view=toast", () => {
    expect(entryView("?view=toast")).toBe("toast");
    expect(entryView("?x=1&view=toast")).toBe("toast");
  });

  it("renders the app otherwise", () => {
    expect(entryView("")).toBe("app");
    expect(entryView("?view=app")).toBe("app");
    expect(entryView("?view=toasty")).toBe("app");
  });
});
