/**
 * Thin wrapper over Tauri v2 global IPC (`withGlobalTauri: true`) with safe browser fallback.
 */
export async function listenEvent(eventName, handler) {
  const listen = window.__TAURI__?.event?.listen;
  if (typeof listen !== "function") {
    return () => {};
  }
  return listen(eventName, (event) => handler(event.payload));
}

export async function invokeCommand(command, args = {}) {
  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  return invoke(command, args);
}
