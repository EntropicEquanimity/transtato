import type { DriveStep } from "driver.js";

export type TourId =
  | "firstRun"
  | "engineSetup"
  | "batchGrab"
  | "compareEngines"
  | "exportModes"
  | "bookmarkFolders";

/**
 * A walkthrough step. `route` is the page the step lives on (the tour moves there
 * first). `optional` marks a step whose target only exists after the user does
 * something (like opening the translation panel); without it the pop-up is
 * simply shown in the middle of the screen.
 */
export type TourStep = DriveStep & { route: string; optional?: boolean };

const sel = (name: string) => `[data-tour="${name}"]`;

export const tours: Record<TourId, TourStep[]> = {
  firstRun: [
    {
      route: "/library",
      element: sel("sidebar"),
      popover: {
        title: "Welcome to Transtato",
        description:
          "This bar takes you around the app. Your Library keeps your novels and chapters, Translate is where you work on a chapter, and Settings holds your options.",
        side: "right",
      },
    },
    {
      route: "/library",
      element: sel("nav-browse"),
      popover: {
        title: "Browse",
        description:
          "Open the website where you read your novel here, inside Transtato. Let's take a look.",
        side: "right",
      },
    },
    {
      route: "/browse",
      element: sel("browse-address"),
      popover: {
        title: "Go to your novel",
        description:
          "Type a web address and press Enter. Log in to the site as you normally would; this works just like any web browser.",
        side: "bottom",
      },
    },
    {
      route: "/browse",
      element: sel("grab-button"),
      popover: {
        title: "Grab a page",
        description:
          "When a chapter or a novel's summary page is open, press this, say which it is, and its text is copied into your Library. Nothing leaves your computer.",
        side: "bottom",
      },
    },
    {
      route: "/translate",
      element: sel("translate-selection"),
      popover: {
        title: "Translate selection",
        description:
          "Click a paragraph to select it (Shift-click to pick several), then press this button to see translations.",
        side: "bottom",
      },
    },
    {
      route: "/translate",
      element: sel("translate-panel"),
      optional: true,
      popover: {
        title: "The translation panel",
        description:
          "Translations show up here. Pick the one you like, tidy it up in the draft box, and press Insert into chapter.",
        side: "left",
      },
    },
    {
      route: "/settings/engines",
      element: sel("engine-list"),
      popover: {
        title: "Your translation engines",
        description:
          "Google Translate works right away with nothing to set up. Add more engines here to compare how each one words things.",
        side: "top",
      },
    },
  ],

  engineSetup: [
    {
      route: "/settings/engines",
      element: sel("engine-list"),
      popover: {
        title: "Translation engines",
        description:
          "Each row is a translation service. Turn a row on to use it, and drag the handle to change the order.",
        side: "top",
      },
    },
    {
      route: "/settings/engines",
      element: sel("engine-setup"),
      popover: {
        title: "Set up an engine",
        description:
          "Press Set up to see where to get a key for that service and paste it in. Your key stays safely on this computer.",
        side: "left",
      },
    },
    {
      route: "/settings/engines",
      element: sel("engines-shown"),
      popover: {
        title: "How many to show",
        description:
          "Choose how many engines appear side by side when you translate. Start with 1; pick more to compare.",
        side: "bottom",
      },
    },
  ],

  batchGrab: [
    {
      route: "/browse",
      element: sel("browse-address"),
      popover: {
        title: "Open the first chapter",
        description:
          "Go to the first chapter you want. The page needs to show the chapter text.",
        side: "bottom",
      },
    },
    {
      route: "/browse",
      element: sel("grab-next"),
      popover: {
        title: "Grab several chapters",
        description:
          "Press Grab next and choose 5, 10 or 20. Transtato saves this chapter, then follows each page's next-chapter link and saves those too.",
        side: "bottom",
      },
    },
    {
      route: "/browse",
      element: sel("grab-button"),
      popover: {
        title: "Stopping early",
        description:
          "While it runs, the button turns into Stop. It also stops by itself if a page looks scrambled or asks you to log in.",
        side: "bottom",
      },
    },
  ],

  compareEngines: [
    {
      route: "/translate",
      element: sel("translate-selection"),
      popover: {
        title: "Select, then translate",
        description:
          "Select one or more paragraphs and press Translate selection to open the translation panel.",
        side: "bottom",
      },
    },
    {
      route: "/settings/engines",
      element: sel("engines-shown"),
      optional: true,
      popover: {
        title: "Show more engines",
        description:
          "Choose 2, 3 or 4 here to see several translations at once in the translation panel.",
        side: "bottom",
      },
    },
    {
      route: "/translate",
      element: sel("engine-cards"),
      optional: true,
      popover: {
        title: "Spot the differences",
        description:
          "When two or more engines are showing, words that only one engine used are highlighted, so you can see where they disagree. Press Use this on the one you prefer.",
        side: "left",
      },
    },
  ],

  exportModes: [
    {
      route: "/settings/export",
      element: sel("export-modes"),
      popover: {
        title: "One file or many",
        description:
          "Choose whether Export saves a chapter as one file, or splits it into several smaller files. The examples show the file names you will get.",
        side: "bottom",
      },
    },
    {
      route: "/settings/export",
      element: sel("export-format"),
      popover: {
        title: "File type",
        description:
          "Pick Word, plain text or Markdown, depending on where the chapter is going next.",
        side: "bottom",
      },
    },
    {
      route: "/translate",
      element: sel("export-button"),
      popover: {
        title: "Export a chapter",
        description:
          "Open a chapter and press Export. You choose a folder, and the files are saved there.",
        side: "bottom",
      },
    },
  ],

  bookmarkFolders: [
    {
      route: "/browse",
      element: sel("bookmark-star"),
      popover: {
        title: "Bookmark a page",
        description:
          "Press the star to save the page you're on, so you can come back to it in one click.",
        side: "bottom",
      },
    },
    {
      route: "/browse",
      element: sel("bookmarks-bar"),
      popover: {
        title: "Your bookmarks bar",
        description:
          "Saved pages show up here. Make a folder to keep one novel's pages together, and drag bookmarks into it.",
        side: "bottom",
      },
    },
  ],
};

/** Plain-language names for the Help menu. */
export const tourNames: Record<TourId, string> = {
  firstRun: "A quick tour of Transtato",
  engineSetup: "Set up a translation engine",
  batchGrab: "Grab many chapters at once",
  compareEngines: "Compare translations side by side",
  exportModes: "Save chapters as files",
  bookmarkFolders: "Bookmark pages in folders",
};

export const tourIds = Object.keys(tours) as TourId[];

/** Selectors that exist only in the bookmarks bar, which another part of the app provides. */
export const bookmarkBarSelector = sel("bookmarks-bar");
