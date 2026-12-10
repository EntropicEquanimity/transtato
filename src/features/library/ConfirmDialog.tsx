export default function ConfirmDialog({
  message,
  confirmLabel = "Delete",
  onConfirm,
  onCancel,
}: {
  message: string;
  confirmLabel?: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Please confirm"
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[420px] max-w-[92vw] flex flex-col gap-[16px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <p className="text-[14px]">{message}</p>
        <div className="flex justify-end gap-[10px]">
          <button type="button" autoFocus onClick={onCancel} className="px-[16px] py-[9px] rounded-[9px] border border-[var(--tt-border)]">
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className="px-[16px] py-[9px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
