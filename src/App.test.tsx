import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import App from "./App";

function renderApp() {
  return render(
    <MemoryRouter initialEntries={["/"]}>
      <App />
    </MemoryRouter>
  );
}

describe("App", () => {
  it("nav contains links in the correct order", () => {
    renderApp();
    const nav = screen.getByRole("navigation", { name: "Main" });
    const links = within(nav).getAllByRole("link");

    expect(links).toHaveLength(5);
    expect(links[0].textContent).toMatch(/^Library/);
    expect(links[1].textContent).toMatch(/^Translate/);
    expect(links[2].textContent).toMatch(/^Browse/);
    expect(links[3].textContent).toMatch(/^Glossary/);
    expect(links[4].textContent).toMatch(/^Settings/);
  });

  it("initial route / redirects to Library heading", () => {
    renderApp();
    expect(
      screen.getByRole("heading", { level: 1, name: "Library" })
    ).toBeInTheDocument();
  });

  it("clicking Settings shows Settings heading and sets aria-current", async () => {
    const user = userEvent.setup();
    renderApp();

    const nav = screen.getByRole("navigation", { name: "Main" });
    const settingsLink = within(nav).getByRole("link", { name: /^Settings/ });
    await user.click(settingsLink);

    expect(
      screen.getByRole("heading", { level: 1, name: "Settings" })
    ).toBeInTheDocument();
    expect(settingsLink).toHaveAttribute("aria-current", "page");
  });

  it("Glossary link contains 'Coming soon' and navigating shows placeholder text", async () => {
    const user = userEvent.setup();
    renderApp();

    const nav = screen.getByRole("navigation", { name: "Main" });
    const glossaryLink = within(nav).getByRole("link", { name: /^Glossary/ });
    expect(glossaryLink).toHaveTextContent("Coming soon");

    await user.click(glossaryLink);

    expect(
      screen.getByText("The glossary arrives in the next update.")
    ).toBeInTheDocument();
  });
});
