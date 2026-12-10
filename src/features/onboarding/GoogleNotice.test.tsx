import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import GoogleNotice from "./GoogleNotice";

vi.mock("@/lib/ipc", () => ({ getSetting: vi.fn(), setSetting: vi.fn() }));

describe("GoogleNotice", () => {
  beforeEach(() => {
    vi.mocked(ipc.setSetting).mockResolvedValue(undefined);
  });

  it("shows the first time and remembers it was seen", async () => {
    vi.mocked(ipc.getSetting).mockResolvedValue(false);
    const onContinue = vi.fn();
    render(<MemoryRouter><GoogleNotice onContinue={onContinue} /></MemoryRouter>);
    expect(await screen.findByText(/unofficial/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up DeepL" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up Gemini" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(ipc.setSetting).toHaveBeenCalledWith("googleNoticeSeen", true);
    expect(onContinue).toHaveBeenCalled();
  });

  it("does not show once seen", async () => {
    vi.mocked(ipc.getSetting).mockResolvedValue(true);
    const onContinue = vi.fn();
    render(<MemoryRouter><GoogleNotice onContinue={onContinue} /></MemoryRouter>);
    await vi.waitFor(() => expect(onContinue).toHaveBeenCalled());
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
