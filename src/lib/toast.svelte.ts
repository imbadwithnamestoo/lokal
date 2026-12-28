export type ToastKind = "info" | "success" | "error";

export interface ToastItem {
  id: number;
  message: string;
  kind: ToastKind;
}

export const toastState = $state({
  items: [] as ToastItem[],
});

let nextId = 1;

export function dismissToast(id: number) {
  toastState.items = toastState.items.filter((t) => t.id !== id);
}

export function notify(message: string, kind: ToastKind = "info", timeout = 4000) {
  const id = nextId++;
  toastState.items = [...toastState.items, { id, message, kind }].slice(-4);
  if (timeout > 0) {
    setTimeout(() => dismissToast(id), timeout);
  }
}

export function notifyError(prefix: string, error?: unknown) {
  const detail =
    error == null
      ? ""
      : typeof error === "string"
        ? error
        : error instanceof Error
          ? error.message
          : String(error);
  notify(detail ? `${prefix}: ${detail}` : prefix, "error", 6000);
}
