import Modal from "@/components/Modal";
import { buttonClass, primaryButtonClass } from "@/lib/ui";

/** Asked when a grabbed chapter is longer than the split limit. Cancel means don't save. */
export default function SplitChapterDialog({
  chars,
  parts,
  onChoose,
  onCancel,
}: {
  chars: number;
  parts: number;
  onChoose: (split: boolean) => void;
  onCancel: () => void;
}) {
  return (
    <Modal ariaLabel="Split this chapter?" onCancel={onCancel}>
      <p className="m-0 text-[14px]">
        This chapter is long ({chars.toLocaleString("en-US")} characters). Split it into {parts} parts?
      </p>
      <div className="flex flex-wrap justify-end gap-[10px]">
        <button type="button" className={buttonClass} onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className={buttonClass} onClick={() => onChoose(false)}>
          Keep as one chapter
        </button>
        <button type="button" autoFocus className={primaryButtonClass} onClick={() => onChoose(true)}>
          Split into {parts} parts
        </button>
      </div>
    </Modal>
  );
}
