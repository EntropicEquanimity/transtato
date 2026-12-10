import { useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  openUrl,
  setEngineConfig,
  setEngineEnabled,
  setEngineKey,
  showView,
  testEngine,
  type AppError,
  type EngineInfo,
} from "@/lib/ipc";
import { engineGuides, type GuideField } from "./engineGuides";

const labels: Record<GuideField, string> = {
  key: "Key",
  region: "Region",
  model: "Model name",
  baseUrl: "Address",
};

function plainError(e: unknown): string {
  const m = (e as Partial<AppError> | null)?.message;
  if (typeof m === "string" && m) return m;
  if (typeof e === "string" && e) return e;
  return "Something went wrong. Check what you entered and try again.";
}

const inputCls =
  "w-full px-[10px] py-[8px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-bg)] text-[var(--tt-text)] text-[13px]";
const btnCls =
  "px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px] text-[var(--tt-text)] disabled:opacity-40";

export default function EngineSetupGuide({
  engine,
  onClose,
  onSaved,
}: {
  engine: EngineInfo;
  onClose: () => void;
  onSaved: () => void;
}) {
  const navigate = useNavigate();
  const guide = engineGuides[engine.id];
  const [values, setValues] = useState<Record<GuideField, string>>({
    key: "",
    region: "",
    model: guide?.defaults?.model ?? "",
    baseUrl: guide?.defaults?.baseUrl ?? "",
  });
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);

  if (!guide) return null;
  const hasKeyField = guide.fields.includes("key");

  async function persist() {
    if (hasKeyField && values.key.trim()) {
      await setEngineKey(engine.id, values.key.trim());
    }
    const config: Record<string, string> = {};
    for (const f of guide.fields) {
      if (f !== "key" && values[f].trim()) config[f] = values[f].trim();
    }
    if (Object.keys(config).length > 0) await setEngineConfig(engine.id, config);
  }

  async function onTest() {
    setBusy(true);
    setResult(null);
    try {
      await persist();
      await testEngine(engine.id);
      setResult({ ok: true, text: "It works. Connected." });
    } catch (e) {
      setResult({ ok: false, text: plainError(e) });
    } finally {
      setBusy(false);
    }
  }

  async function onSave() {
    setBusy(true);
    setResult(null);
    try {
      await persist();
      await setEngineEnabled(engine.id, true);
      setValues((v) => ({ ...v, key: "" }));
      onSaved();
      onClose();
    } catch (e) {
      setResult({ ok: false, text: plainError(e) });
    } finally {
      setBusy(false);
    }
  }

  async function openSignup() {
    try {
      await openUrl(guide.signupUrl);
      await showView("browse");
    } catch {
      /* the browser may be unavailable; still go to the Browse page */
    }
    navigate("/browse");
  }

  return (
    <section
      aria-label={`Set up ${engine.name}`}
      className="mt-[8px] mb-[4px] p-[16px] rounded-[10px] border border-[var(--tt-accent)] bg-[var(--tt-panel)] flex flex-col gap-[12px]"
    >
      <div className="flex items-center">
        <h3 className="text-[15px] font-semibold">Set up {engine.name}</h3>
        <button type="button" onClick={onClose} className={`${btnCls} ml-auto`}>
          Close
        </button>
      </div>
      <p className="text-[13px] text-[var(--tt-muted)]">{guide.cost}</p>
      {guide.warning && (
        <p role="note" className="text-[13px] p-[10px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-sel)]">
          {guide.warning}
        </p>
      )}
      <ol className="list-decimal pl-[20px] text-[13px] flex flex-col gap-[4px]">
        {guide.steps.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
      {guide.signupUrl && (
        <div className="flex items-center gap-[10px] text-[13px]">
          <button type="button" onClick={openSignup} className={btnCls}>
            Open sign-up page
          </button>
          <span className="text-[var(--tt-muted)] break-all">{guide.signupUrl}</span>
        </div>
      )}
      {guide.fields.map((f) => (
        <label key={f} className="flex flex-col gap-[4px] text-[13px]">
          <span className="text-[var(--tt-muted)]">{labels[f]}</span>
          <input
            type={f === "key" ? "password" : "text"}
            autoComplete="off"
            aria-label={labels[f]}
            value={values[f]}
            placeholder={f === "key" && engine.hasKey ? "A key is saved. Paste a new one to replace it." : ""}
            onChange={(e) => setValues((v) => ({ ...v, [f]: e.target.value }))}
            className={inputCls}
          />
        </label>
      ))}
      <div className="flex items-center gap-[10px]">
        <button type="button" onClick={onTest} disabled={busy} className={btnCls}>
          {hasKeyField ? "Test key" : "Test connection"}
        </button>
        <button
          type="button"
          onClick={onSave}
          disabled={busy}
          className="px-[12px] py-[7px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] text-[13px] font-semibold disabled:opacity-40"
        >
          Save and turn on
        </button>
      </div>
      {result && (
        <p role="status" className={`text-[13px] ${result.ok ? "text-[var(--tt-ink)]" : "text-[var(--tt-text)]"}`}>
          {result.text}
        </p>
      )}
    </section>
  );
}
