// Thin helpers around `@tauri-apps/api/event`'s `listen` that:
//   - bind to the named event constants from `types/ipc.ts`
//   - unwrap `msg.payload` so handlers receive plain payloads
//   - return an `UnlistenFn` that callers MUST invoke on unmount

import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import {
  EVENTS,
  type AppErrorEvent,
  type PanelColorUpdateEvent,
  type PanelStatusChangedEvent,
  type ScanResultEvent,
} from '@/types/ipc';

export function onPanelStatusChanged(
  handler: (e: PanelStatusChangedEvent) => void,
): Promise<UnlistenFn> {
  return listen<PanelStatusChangedEvent>(
    EVENTS.PANEL_STATUS_CHANGED,
    (msg) => handler(msg.payload),
  );
}

export function onPanelColorUpdate(
  handler: (e: PanelColorUpdateEvent) => void,
): Promise<UnlistenFn> {
  return listen<PanelColorUpdateEvent>(
    EVENTS.PANEL_COLOR_UPDATE,
    (msg) => handler(msg.payload),
  );
}

export function onScanResult(
  handler: (e: ScanResultEvent) => void,
): Promise<UnlistenFn> {
  return listen<ScanResultEvent>(EVENTS.SCAN_RESULT, (msg) =>
    handler(msg.payload),
  );
}

export function onAppError(
  handler: (e: AppErrorEvent) => void,
): Promise<UnlistenFn> {
  return listen<AppErrorEvent>(EVENTS.APP_ERROR, (msg) =>
    handler(msg.payload),
  );
}

/**
 * Combine multiple `Promise<UnlistenFn>` into a single cleanup function.
 * Convenient for `useEffect` that subscribes to several events.
 */
export async function combineUnlisten(
  ...subs: Promise<UnlistenFn>[]
): Promise<UnlistenFn> {
  const fns = await Promise.all(subs);
  return () => fns.forEach((fn) => fn());
}
