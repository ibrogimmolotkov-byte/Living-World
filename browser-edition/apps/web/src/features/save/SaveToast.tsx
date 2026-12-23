import { useUiStore } from "../../stores/uiStore";

export function SaveToast() {
  const toastMessage = useUiStore((s) => s.toastMessage);
  if (!toastMessage) return null;
  return (
    <div className="toast-banner" role="status" data-testid="save-toast">
      {toastMessage}
    </div>
  );
}
