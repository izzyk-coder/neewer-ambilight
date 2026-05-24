// Zustand store for the paired-panel list.
//
// Owns:
//   - the canonical Panel[] (hydrated from the backend)
//   - a derived map of liveColor by panelId (updated at ~20 Hz from events)
//   - mutations that update the cache optimistically when commands succeed
//
// The store is intentionally light: nothing here talks to Tauri directly.
// Subscriptions and command calls live in components / App.

import { create } from 'zustand';
import type { ColorRgb, ModeConfig, Panel, PanelStatus } from '@/types/ipc';

type PanelsState = {
  panels: Panel[];
  liveColors: Record<string, ColorRgb>;
  loading: boolean;
  loaded: boolean;

  setPanels: (panels: Panel[]) => void;
  setLoading: (loading: boolean) => void;

  upsertPanel: (panel: Panel) => void;
  removePanel: (panelId: string) => void;

  updateStatus: (panelId: string, status: PanelStatus) => void;
  updateMode: (panelId: string, mode: ModeConfig) => void;
  updateName: (panelId: string, name: string) => void;
  updateColor: (panelId: string, color: ColorRgb) => void;
  updateBrightness: (panelId: string, brightness: number) => void;
};

export const usePanels = create<PanelsState>((set) => ({
  panels: [],
  liveColors: {},
  loading: false,
  loaded: false,

  setPanels: (panels) =>
    set({ panels, loading: false, loaded: true }),

  setLoading: (loading) => set({ loading }),

  upsertPanel: (panel) =>
    set((state) => {
      const idx = state.panels.findIndex((p) => p.id === panel.id);
      if (idx === -1) return { panels: [...state.panels, panel] };
      const next = state.panels.slice();
      next[idx] = panel;
      return { panels: next };
    }),

  removePanel: (panelId) =>
    set((state) => {
      const { [panelId]: _, ...restColors } = state.liveColors;
      void _;
      return {
        panels: state.panels.filter((p) => p.id !== panelId),
        liveColors: restColors,
      };
    }),

  updateStatus: (panelId, status) =>
    set((state) => ({
      panels: state.panels.map((p) =>
        p.id === panelId ? { ...p, status } : p,
      ),
    })),

  updateMode: (panelId, mode) =>
    set((state) => ({
      panels: state.panels.map((p) =>
        p.id === panelId ? { ...p, mode } : p,
      ),
    })),

  updateName: (panelId, name) =>
    set((state) => ({
      panels: state.panels.map((p) =>
        p.id === panelId ? { ...p, name } : p,
      ),
    })),

  updateColor: (panelId, color) =>
    set((state) => ({
      liveColors: { ...state.liveColors, [panelId]: color },
    })),

  updateBrightness: (panelId, brightness) =>
    set((state) => ({
      panels: state.panels.map((p) =>
        p.id === panelId ? { ...p, brightness } : p,
      ),
    })),
}));
