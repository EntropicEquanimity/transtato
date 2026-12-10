import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

interface GrabDone {
  url: string;
  title: string;
  paragraphs: string[];
  nextUrl: string | null;
  puaRatio: number;
}

type View = "translate" | "browse";

function App() {
  const [view, setView] = useState<View>("translate");
  const [url, setUrl] = useState("https://www.qidian.com");
  const [grab, setGrab] = useState<GrabDone | null>(null);
  const [title, setTitle] = useState("Spike test");
  const [body, setBody] = useState("<p>First paragraph.</p><p>Second paragraph.</p>");
  const [error, setError] = useState("");

  useEffect(() => {
    const subs = [
      listen<GrabDone>("grab-done", (e) => setGrab(e.payload)),
      listen<string>("browser-url", (e) => setUrl(e.payload)),
      listen<View>("view-changed", (e) => setView(e.payload)),
    ];
    return () => {
      subs.forEach((s) => s.then((f) => f()));
    };
  }, []);

  async function run(cmd: string, args?: Record<string, unknown>) {
    setError("");
    try {
      await invoke(cmd, args);
    } catch (e) {
      setError(`${cmd}: ${String(e)}`);
    }
  }

  const paras = grab?.paragraphs ?? [];

  return (
    <div className="app">
      <header className="toolbar">
        <div className="seg">
          <button className={view === "translate" ? "on" : ""} onClick={() => run("show_view", { view: "translate" })}>
            Translate
          </button>
          <button className={view === "browse" ? "on" : ""} onClick={() => run("show_view", { view: "browse" })}>
            Browse
          </button>
        </div>
        <button onClick={() => run("browser_nav", { action: "back" })}>&larr;</button>
        <button onClick={() => run("browser_nav", { action: "forward" })}>&rarr;</button>
        <button onClick={() => run("browser_nav", { action: "reload" })}>&#8635;</button>
        <input
          className="addr"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") run("open_browser", { url });
          }}
        />
        <button onClick={() => run("grab")}>Grab</button>
        <button onClick={() => run("open_devtools")}>Devtools</button>
      </header>

      {view === "translate" && (
        <main className="container">
          <section>
            <button onClick={() => run("forget_logins")}>Forget logins</button>
            {grab && (
              <div>
                <p>
                  {paras.length} paragraphs, puaRatio {grab.puaRatio.toFixed(4)}, next: {grab.nextUrl ?? "none"}
                </p>
                <p>First: {paras[0] ?? ""}</p>
                <p>Last: {paras[paras.length - 1] ?? ""}</p>
                <textarea readOnly rows={12} style={{ width: "100%" }} value={paras.join("\n\n")} />
              </div>
            )}
          </section>

          <section>
            <input value={title} onChange={(e) => setTitle(e.target.value)} />
            <br />
            <textarea rows={4} style={{ width: "100%" }} value={body} onChange={(e) => setBody(e.target.value)} />
            <button onClick={() => run("fill_post", { title, bodyHtml: body })}>Fill Patreon</button>
          </section>

          {error && <p style={{ color: "crimson" }}>{error}</p>}
        </main>
      )}
      {view === "browse" && error && <p className="err">{error}</p>}
    </div>
  );
}

export default App;
