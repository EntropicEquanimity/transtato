import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import AddSummaryDialog from "./AddSummaryDialog";

vi.mock("@/lib/ipc", () => ({
  saveSummary: vi.fn(),
  getSummary: vi.fn(),
  getChapter: vi.fn(),
}));

function mockExisting() {
  vi.mocked(ipc.getSummary).mockResolvedValue({ id: 50, titleSrc: "简介" } as never);
  vi.mocked(ipc.getChapter).mockResolvedValue({
    chapter: { id: 50, titleSrc: "简介" },
    paragraphs: [{ text: "甲" }, { text: "乙" }],
  } as never);
}

describe("AddSummaryDialog", () => {
  beforeEach(() => {
    vi.mocked(ipc.saveSummary).mockResolvedValue({} as never);
  });

  it("Save is disabled while the text is empty", () => {
    render(<AddSummaryDialog novelId={7} hasSummary={false} onDone={() => {}} onCancel={() => {}} />);
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("saves split paragraphs and the title, then calls onDone", async () => {
    const onDone = vi.fn();
    render(<AddSummaryDialog novelId={7} hasSummary={false} onDone={onDone} onCancel={() => {}} />);
    await userEvent.type(screen.getByLabelText("Summary title (optional)"), "简介");
    await userEvent.type(screen.getByLabelText("Summary text"), "第一段{Enter}{Enter}第二段");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(ipc.saveSummary).toHaveBeenCalledWith(7, "简介", ["第一段", "第二段"]);
  });

  it("says saving replaces the text when a summary exists", async () => {
    mockExisting();
    render(<AddSummaryDialog novelId={7} hasSummary onDone={() => {}} onCancel={() => {}} />);
    expect(screen.getByText(/replaces the text/)).toBeInTheDocument();
    await screen.findByDisplayValue("简介");
  });

  it("prefills title and text from the existing summary and saves them unchanged", async () => {
    mockExisting();
    const onDone = vi.fn();
    render(<AddSummaryDialog novelId={7} hasSummary onDone={onDone} onCancel={() => {}} />);
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    expect(await screen.findByDisplayValue("简介")).toBeInTheDocument();
    expect((screen.getByLabelText("Summary text") as HTMLTextAreaElement).value).toBe("甲\n\n乙");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(ipc.saveSummary).toHaveBeenCalledWith(7, "简介", ["甲", "乙"]);
  });
});
