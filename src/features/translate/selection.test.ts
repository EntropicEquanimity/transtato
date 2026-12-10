import { selectionReducer } from "./selection";

describe("selectionReducer", () => {
  it("click selects one", () => {
    expect(selectionReducer([4, 5], { type: "click", index: 1 })).toEqual([1]);
  });
  it("shift-click from 2 to 5 selects the range", () => {
    expect(selectionReducer([2], { type: "shiftClick", index: 5 })).toEqual([2, 3, 4, 5]);
  });
  it("shift-click backwards", () => {
    expect(selectionReducer([5], { type: "shiftClick", index: 2 })).toEqual([2, 3, 4, 5]);
  });
  it("shift-click with nothing selected selects one", () => {
    expect(selectionReducer([], { type: "shiftClick", index: 3 })).toEqual([3]);
  });
});
