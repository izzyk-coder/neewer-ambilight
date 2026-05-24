// IPC types — mirrors src-tauri/src/ipc.rs exactly. Keep these in sync.
// Naming: Rust enums serialize as kebab-case for variant tags; structs use camelCase fields.

// ---------------------------------------------------------------------------
// Core
// ---------------------------------------------------------------------------

export interface ColorRgb {
  r: number;
  g: number;
  b: number;
}

export interface ColorHsi {
  h: number; // 0..=360
  s: number; // 0..=100
  v: number; // 0..=100
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

// ---------------------------------------------------------------------------
// Lights
// ---------------------------------------------------------------------------

export type LightType = 'neewer-ble' | 'wled';

export type PanelStatus =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'error';

// ---------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------

export type SourceConfig =
  | { type: 'screen'; region: Rect; displayId?: number | null }
  | { type: 'image'; path: string; crop?: Rect | null }
  | { type: 'video'; path: string };

export type SourceKind = SourceConfig['type'];

// ---------------------------------------------------------------------------
// Modes
// ---------------------------------------------------------------------------

export type ModeConfig =
  | { type: 'mirror'; source: SourceConfig }
  | { type: 'solid'; color: ColorRgb }
  | { type: 'scene'; preset: number }
  | { type: 'off' };

export type ModeKind = ModeConfig['type'];

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

export interface Panel {
  id: string;
  name: string;
  lightType: LightType;
  address: string;
  mode: ModeConfig;
  autoStart: boolean;
  status: PanelStatus;
  /// Per-panel master brightness gain (0..=100). Affects Mirror and Solid;
  /// Scene presets and Off are unaffected.
  brightness: number;
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

export interface DiscoveredDevice {
  address: string;
  name: string | null;
  rssi: number | null;
  looksLikeNeewer: boolean;
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

export interface PanelStatusChangedEvent {
  panelId: string;
  status: PanelStatus;
  message: string | null;
}

export interface PanelColorUpdateEvent {
  panelId: string;
  color: ColorRgb;
}

export interface ScanResultEvent extends DiscoveredDevice {}

export interface AppErrorEvent {
  message: string;
  kind: string;
}

// ---------------------------------------------------------------------------
// Command return types
// ---------------------------------------------------------------------------

export interface PickRegionResult {
  region: Rect | null;
}

// One attached display (monitor). Bounds are in absolute, top-left-origin
// screen coordinates.
export interface DisplayInfo {
  id: number;
  name: string;
  bounds: Rect;
  primary: boolean;
}

// ---------------------------------------------------------------------------
// Event name constants — single source of truth for emit/listen pairing
// ---------------------------------------------------------------------------

export const EVENTS = {
  PANEL_STATUS_CHANGED: 'panel-status-changed',
  PANEL_COLOR_UPDATE: 'panel-color-update',
  SCAN_RESULT: 'scan-result',
  APP_ERROR: 'app-error',
} as const;
