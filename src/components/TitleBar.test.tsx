import { render, screen, fireEvent } from "@testing-library/react";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const win = vi.hoisted(() => ({
  minimize: vi.fn().mockResolvedValue(undefined),
  toggleMaximize: vi.fn().mockResolvedValue(undefined),
  close: vi.fn().mockResolvedValue(undefined),
  isMaximized: vi.fn().mockResolvedValue(false),
  onResized: vi.fn().mockResolvedValue(() => {}),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => win }));

import TitleBar from "./TitleBar";

describe("TitleBar", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });
  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("calls the window for minimize, maximize and close", () => {
    render(<TitleBar />);
    fireEvent.click(screen.getByRole("button", { name: "Minimize" }));
    fireEvent.click(screen.getByRole("button", { name: "Maximize" }));
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(win.minimize).toHaveBeenCalledTimes(1);
    expect(win.toggleMaximize).toHaveBeenCalledTimes(1);
    expect(win.close).toHaveBeenCalledTimes(1);
  });

  it("is a drag region", () => {
    const { container } = render(<TitleBar />);
    expect(container.firstElementChild).toHaveAttribute("data-tauri-drag-region");
  });

  it("renders harmlessly outside Tauri", () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    render(<TitleBar />);
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(win.close).not.toHaveBeenCalled();
  });
});
