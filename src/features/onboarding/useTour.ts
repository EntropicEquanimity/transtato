import { useCallback, useEffect } from "react";
import { useLocation, useNavigate, type NavigateFunction } from "react-router-dom";
import { driver, type Driver } from "driver.js";
import "driver.js/dist/driver.css";
import "./tour.css";
import { getSetting, listChapters, setSetting, showView } from "@/lib/ipc";
import { tours, type TourId, type TourStep } from "./tours";

const ignore = () => {};

/** True when `path` is on the page a step belongs to. */
function onRoute(path: string, route: string) {
  return path === route || path.startsWith(route + "/");
}

/** The Translate page needs a chapter open; pick the most recent one if there is one. */
async function resolveRoute(route: string, path: string): Promise<string> {
  if (route !== "/translate" || onRoute(path, "/translate")) return route;
  try {
    const rows = await listChapters();
    const row = rows.find((r) => r.kind === "chapter") ?? rows[0];
    return row ? `/translate/${row.id}` : route;
  } catch {
    return route;
  }
}

function waitFor(selector: string | undefined, ms = 3000): Promise<boolean> {
  if (!selector) return new Promise((r) => setTimeout(() => r(false), 150));
  return new Promise((resolve) => {
    const start = Date.now();
    const tick = () => {
      if (document.querySelector(selector)) return resolve(true);
      if (Date.now() - start > ms) return resolve(false);
      setTimeout(tick, 60);
    };
    tick();
  });
}

let active: Driver | null = null;

/** Starts a tour, moving between pages as the steps need. */
export async function startTour(id: TourId, navigate: NavigateFunction, currentPath: string) {
  active?.destroy();
  const steps: TourStep[] = tours[id];
  let path = currentPath;

  async function goTo(index: number) {
    const step = steps[index];
    if (!onRoute(path, step.route)) {
      const target = await resolveRoute(step.route, path);
      navigate(target);
      path = target;
      await waitFor(typeof step.element === "string" ? step.element : undefined);
    }
  }

  // The native browser view would cover pop-ups under the toolbar, so hide it.
  const prepare = (index: number) => {
    if (steps[index].route === "/browse") showView("app").catch(ignore);
  };

  await goTo(0);
  prepare(0);

  const d = driver({
    showProgress: true,
    progressText: "{{current}} of {{total}}",
    nextBtnText: "Next",
    prevBtnText: "Back",
    doneBtnText: "Done",
    popoverClass: "tt-tour",
    allowClose: true,
    overlayColor: "#000",
    overlayOpacity: 0.55,
    stagePadding: 6,
    stageRadius: 8,
    steps: steps.map(({ route: _r, optional: _o, ...step }) => step),
    onNextClick: async (_el, _step, { driver: dr }) => {
      const i = dr.getActiveIndex() ?? 0;
      if (i >= steps.length - 1) return dr.destroy();
      await goTo(i + 1);
      prepare(i + 1);
      dr.moveNext();
    },
    onPrevClick: async (_el, _step, { driver: dr }) => {
      const i = dr.getActiveIndex() ?? 0;
      if (i <= 0) return;
      await goTo(i - 1);
      prepare(i - 1);
      dr.movePrevious();
    },
    onDestroyed: () => {
      active = null;
      if (path === "/browse") showView("browse").catch(ignore);
    },
  });
  active = d;
  d.drive();
}

/** Returns a function that starts any tour by id (used by the Help menu). */
export function useTourStarter() {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  return useCallback(
    (id: TourId) => {
      void startTour(id, navigate, pathname);
    },
    [navigate, pathname]
  );
}

/** Returns a function that starts the tour `id`. */
export function useTour(id: TourId) {
  const start = useTourStarter();
  return useCallback(() => start(id), [start, id]);
}

/** Starts the first-run tour once, the first time the app opens. */
export function useFirstRunTour() {
  const start = useTourStarter();
  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    getSetting<boolean>("tourSeen.firstRun", false).then((seen) => {
      if (!live || seen) return;
      // Mark it seen straight away so closing the tour early doesn't bring it back.
      setSetting("tourSeen.firstRun", true).catch(ignore);
      timer = setTimeout(() => live && start("firstRun"), 500);
    });
    return () => {
      live = false;
      if (timer) clearTimeout(timer);
    };
    // Only on first mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}
