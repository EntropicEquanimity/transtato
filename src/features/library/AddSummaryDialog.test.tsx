import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import AddSummaryDialog from "./AddSummaryDialog";

vi.mock("@/lib/ipc", () => ({
  saveSummary: vi.fn(),
}));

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

  it("says saving replaces the text when a summary exists", () => {
    render(<AddSummaryDialog novelId={7} hasSummary onDone={() => {}} onCancel={() => {}} />);
    expect(screen.getByText(/replaces the text/)).toBeInTheDocument();
  });
});
