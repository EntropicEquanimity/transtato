import Modal, { ModalActions } from "@/components/Modal";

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
    <Modal ariaLabel="Please confirm" onCancel={onCancel} width="w-[420px] max-w-[92vw] gap-[16px]">
      <p className="text-[14px]">{message}</p>
      <ModalActions onCancel={onCancel} cancelAutoFocus primaryLabel={confirmLabel} onPrimary={onConfirm} />
    </Modal>
  );
}
