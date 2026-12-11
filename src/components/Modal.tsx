import type { FormEvent, ReactNode } from "react";
import { buttonClass, primaryButtonClass } from "@/lib/ui";

const PANEL =
  "flex flex-col p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]";

interface ModalProps {
  /** Id of the heading inside, for aria-labelledby. */
  labelledBy?: string;
  /** Used when there is no visible heading. */
  ariaLabel?: string;
  onCancel?: () => void;
  /** Tailwind width and spacing classes for the panel, for example "w-[420px] max-w-[92vw] gap-[14px]". */
  width?: string;
  /** Renders the panel as a form. */
  as?: "div" | "form";
  onSubmit?: (e: FormEvent) => void;
  children: ReactNode;
}

/** A centred dialog over a dimmed backdrop. Escape (with focus inside) cancels. */
export default function Modal({
  labelledBy,
  ariaLabel,
  onCancel,
  width = "w-[420px] max-w-[92vw] gap-[14px]",
  as = "div",
  onSubmit,
  children,
}: ModalProps) {
  const props = {
    role: "dialog",
    "aria-modal": true as const,
    "aria-labelledby": labelledBy,
    "aria-label": ariaLabel,
    onKeyDown: onCancel ? (e: React.KeyboardEvent) => e.key === "Escape" && onCancel() : undefined,
    className: `${width} ${PANEL}`,
  };
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      {as === "form" ? (
        <form {...props} onSubmit={onSubmit}>
          {children}
        </form>
      ) : (
        <div {...props}>{children}</div>
      )}
    </div>
  );
}

/** A label wrapping a control (and an optional hint). */
export function Field({
  label,
  className = "flex flex-col gap-[4px] text-[13px]",
  children,
}: {
  label: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <label className={className}>
      {label}
      {children}
    </label>
  );
}

/** The Cancel / primary button row at the bottom of a dialog. */
export function ModalActions({
  onCancel,
  cancelLabel = "Cancel",
  cancelDisabled,
  cancelAutoFocus,
  primaryLabel,
  onPrimary,
  primaryDisabled,
  className = "flex justify-end gap-[10px]",
  cancelClass = buttonClass,
  primaryClass = primaryButtonClass,
  children,
}: {
  onCancel: () => void;
  cancelLabel?: string;
  cancelDisabled?: boolean;
  cancelAutoFocus?: boolean;
  primaryLabel: ReactNode;
  /** Omit for a submit button (inside a form). */
  onPrimary?: () => void;
  primaryDisabled?: boolean;
  className?: string;
  cancelClass?: string;
  primaryClass?: string;
  /** Extra buttons placed before Cancel. */
  children?: ReactNode;
}) {
  return (
    <div className={className}>
      {children}
      <button
        type="button"
        autoFocus={cancelAutoFocus}
        disabled={cancelDisabled}
        onClick={onCancel}
        className={cancelClass}
      >
        {cancelLabel}
      </button>
      <button
        type={onPrimary ? "button" : "submit"}
        onClick={onPrimary}
        disabled={primaryDisabled}
        className={primaryClass}
      >
        {primaryLabel}
      </button>
    </div>
  );
}
