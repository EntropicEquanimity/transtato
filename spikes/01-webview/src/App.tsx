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

function App() {
  const [url, setUrl] = useState("https://www.qidian.com");
  const [grab, setGrab] = useState<GrabDone | null>(null);
  const [title, setTitle] = useState("Spike test");
  const [body, setBody] = useState("<p>First paragraph.</p><p>Second paragraph.</p>");
  const [error, setError] = useState("");

  useEffect(() => {
    const un = listen<GrabDone>("grab-done", (e) => setGrab(e.payload));
    return () => {
      un.then((f) => f());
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
    <main className="container">
      <h1>Transtato spike</h1>

      <section>
        <input value={url} onChange={(e) => setUrl(e.target.value)} style={{ width: "28em" }} />
        <button onClick={() => run("open_browser", { url })}>Open browser</button>
        <button onClick={() => run("forget_logins")}>Forget logins</button>
      </section>

      <section>
        <button onClick={() => run("grab")}>Grab chapter</button>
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
  );
}

export default App;
