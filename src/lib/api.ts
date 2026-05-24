// Typed wrappers around all Tauri `invoke` calls.
// Every call into the Rust backend should go through this module so we keep
// the IPC surface honest with the contract in `src/types/ipc.ts`.

import { invoke } from '@tauri-apps/api/core';
import type {
  LightType,
  ModeConfig,
  Panel,
  PickRegionResult,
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
  pickScreenRegion: () =>
    invoke<PickRegionResult>('pick_screen_region'),
};

export type Api = typeof api;
