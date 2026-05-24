// Typed wrappers around all Tauri `invoke` calls.
// Every call into the Rust backend should go through this module so we keep
// the IPC surface honest with the contract in `src/types/ipc.ts`.

import { invoke } from '@tauri-apps/api/core';
import type {
  DisplayInfo,
  LightType,
  ModeConfig,
  Panel,
  PickRegionResult,
  Rect,
} from '@/types/ipc';

export const api = {
  // ---- panels ----------------------------------------------------------
  listPanels: () => invoke<Panel[]>('list_panels'),

  pairPanel: (
    address: string,
    name: string,
    lightType: LightType = 'neewer-ble',
  ) => invoke<Panel>('pair_panel', { address, name, lightType }),

  unpairPanel: (panelId: string) =>
    invoke<void>('unpair_panel', { panelId }),

  renamePanel: (panelId: string, name: string) =>
    invoke<void>('rename_panel', { panelId, name }),

  connectPanel: (panelId: string) =>
    invoke<void>('connect_panel', { panelId }),

  disconnectPanel: (panelId: string) =>
    invoke<void>('disconnect_panel', { panelId }),

  setPanelMode: (panelId: string, mode: ModeConfig) =>
    invoke<void>('set_panel_mode', { panelId, mode }),

  setPanelBrightness: (panelId: string, brightness: number) =>
    invoke<void>('set_panel_brightness', { panelId, brightness }),

  startPanel: (panelId: string) =>
    invoke<void>('start_panel', { panelId }),

  stopPanel: (panelId: string) =>
    invoke<void>('stop_panel', { panelId }),

  startAll: () => invoke<void>('start_all'),
  stopAll: () => invoke<void>('stop_all'),

  // ---- discovery -------------------------------------------------------
  startScan: (timeoutMs = 8000) =>
    invoke<void>('start_scan', { timeoutMs }),
  stopScan: () => invoke<void>('stop_scan'),

  // ---- pickers ---------------------------------------------------------
  listDisplays: () => invoke<DisplayInfo[]>('list_displays'),

  pickScreenRegion: (displayId?: number | null) =>
    invoke<PickRegionResult>('pick_screen_region', {
      displayId: displayId ?? null,
    }),

  /**
   * Internal use only — called by the region-picker overlay window to deliver
   * its result back to the awaiting `pickScreenRegion` call. The main UI
   * should never invoke this directly.
   */
  reportRegionPick: (rect: Rect | null) =>
    invoke<void>('report_region_pick', { rect }),
};

export type Api = typeof api;
