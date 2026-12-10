import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";
import { ThemeProvider, useTheme } from "./ThemeProvider";
import { getSetting, setSetting } from "../lib/ipc";

vi.mock("../lib/ipc", () => ({
  getSetting: vi.fn(),
  setSetting: vi.fn(),
}));

const mockedGetSetting = vi.mocked(getSetting);
const mockedSetSetting = vi.mocked(setSetting);

beforeEach(() => {
  vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
});

describe("ThemeProvider", () => {
  it("applies the saved theme from getSetting to document.documentElement.dataset.theme", async () => {
    mockedGetSetting.mockResolvedValue("green" as any);

    render(
      <ThemeProvider>
        <div />
      </ThemeProvider>
    );

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("green");
    });
  });

  it("falls back to 'dark' when getSetting returns an invalid theme name", async () => {
    mockedGetSetting.mockResolvedValue("nonsense" as any);

    render(
      <ThemeProvider>
        <div />
      </ThemeProvider>
    );

    await waitFor(() => {
      expect(mockedGetSetting).toHaveBeenCalled();
    });

    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("useTheme().setTheme updates dataset.theme and calls setSetting", async () => {
    mockedGetSetting.mockResolvedValue("dark" as any);
    const user = userEvent.setup();

    function Child() {
      const { setTheme } = useTheme();
      return <button onClick={() => setTheme("blue" as any)}>switch</button>;
    }

    render(
      <ThemeProvider>
        <Child />
      </ThemeProvider>
    );

    await user.click(screen.getByText("switch"));

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("blue");
    });

    expect(mockedSetSetting).toHaveBeenCalledWith("theme", "blue");
  });

  it("throws when useTheme is called outside ThemeProvider", () => {
    const consoleSpy = vi.spyOn(console, "error").mockImplementation(() => {});

    function Bad() {
      useTheme();
      return null;
    }

    expect(() => render(<Bad />)).toThrow(
      "useTheme must be used inside ThemeProvider"
    );

    consoleSpy.mockRestore();
  });
});
