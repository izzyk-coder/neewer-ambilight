// One card per paired panel. Owns:
//   - name (inline editable)
//   - status dot (subscribed via the store)
//   - mode selector + mode-specific settings widget
//   - live color swatch (subscribed via the store)
//   - per-panel start/stop + overflow menu (rename, unpair, disconnect)

import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  Crosshair,
  MoreHorizontal,
  Palette,
  Pause,
  Play,
  Power,
  Sparkles,
  Sun,
  Trash2,
  Unplug,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Slider } from '@/components/ui/slider';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
import { StatusDot } from '@/components/StatusDot';
import { ColorSwatch } from '@/components/ColorSwatch';
import { MirrorSettings } from '@/components/mode-settings/MirrorSettings';
import { SolidSettings } from '@/components/mode-settings/SolidSettings';
import { SceneSettings } from '@/components/mode-settings/SceneSettings';
import { api } from '@/lib/api';
import { usePanels } from '@/stores/panels';
import type { ModeConfig, ModeKind, Panel, SourceConfig } from '@/types/ipc';
import { toast } from 'sonner';

const MODE_META: Record<
  ModeKind,
  { label: string; description: string; Icon: typeof Palette }
> = {
  mirror: {
    label: 'Mirror',
    description: 'Drive color from a screen, image, or video',
    Icon: Crosshair,
  },
  solid: {
    label: 'Solid',
    description: 'Hold a single color',
    Icon: Palette,
  },
  scene: {
    label: 'Scene',
    description: 'Built-in firmware effects',
    Icon: Sparkles,
  },
  off: {
    label: 'Off',
    description: 'Idle — no updates sent',
    Icon: Power,
  },
};

// Default mode bodies used when the user switches the mode dropdown. The
// Mirror default is a Screen source with `displayId: null` (meaning "primary,
// resolve when displays load") and a placeholder region — MirrorSettings will
// snap it to the actual display's bounds as soon as `listDisplays()` resolves.
// Switching to Mirror MUST NOT open the region picker overlay on its own; the
// picker is only opened when the user explicitly clicks "Pick region…".
const DEFAULT_FOR_KIND: Record<ModeKind, ModeConfig> = {
  mirror: {
    type: 'mirror',
    source: {
      type: 'screen',
      region: { x: 0, y: 0, w: 1280, h: 720 },
      displayId: null,
    },
  },
  solid: { type: 'solid', color: { r: 200, g: 140, b: 80 } },
  scene: { type: 'scene', preset: 1 },
  off: { type: 'off' },
};

interface Props {
  panel: Panel;
  index: number;
}

export function PanelCard({ panel, index }: Props) {
  const liveColor = usePanels((s) => s.liveColors[panel.id]);
  const updateMode = usePanels((s) => s.updateMode);
  const updateName = usePanels((s) => s.updateName);
  const updateBrightness = usePanels((s) => s.updateBrightness);
  const removePanel = usePanels((s) => s.removePanel);

  const [editingName, setEditingName] = useState(false);
  const [running, setRunning] = useState(false);

  // Brightness — local state for snappy slider, debounced backend writes.
  // We track the last value the user dragged to so the on-release commit can
  // bypass the debounce timer.
  const [brightnessDraft, setBrightnessDraft] = useState<number>(
    panel.brightness ?? 100,
  );
  const debounceTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingBrightness = useRef<number>(brightnessDraft);
  // Sync local draft if the panel's brightness changes from outside (e.g.
  // backend hydration or a second window updating the same panel).
  useEffect(() => {
    setBrightnessDraft(panel.brightness ?? 100);
    pendingBrightness.current = panel.brightness ?? 100;
  }, [panel.brightness]);
  // Clean up any pending debounce timer on unmount so we don't fire stale
  // updates against an unmounted card.
  useEffect(
    () => () => {
      if (debounceTimer.current) clearTimeout(debounceTimer.current);
    },
    [],
  );

  async function commitBrightness(value: number) {
    try {
      await api.setPanelBrightness(panel.id, value);
      updateBrightness(panel.id, value);
    } catch (err) {
      toast.error('Could not update brightness', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  function handleBrightnessChange(values: number[]) {
    const value = values[0] ?? 100;
    setBrightnessDraft(value);
    pendingBrightness.current = value;
    if (debounceTimer.current) clearTimeout(debounceTimer.current);
    debounceTimer.current = setTimeout(() => {
      debounceTimer.current = null;
      void commitBrightness(pendingBrightness.current);
    }, 150);
  }

  function handleBrightnessCommit(values: number[]) {
    // Release: flush the pending debounced call so the final value
    // commits immediately even if the 150ms timer hasn't fired yet.
    const value = values[0] ?? pendingBrightness.current;
    if (debounceTimer.current) {
      clearTimeout(debounceTimer.current);
      debounceTimer.current = null;
    }
    pendingBrightness.current = value;
    void commitBrightness(value);
  }
  // "Adjust state when a prop changes" pattern: store the last canonical
  // name we've seen as state, and reset the draft whenever it changes.
  const [seenName, setSeenName] = useState(panel.name);
  const [nameDraft, setNameDraft] = useState(panel.name);
  if (!editingName && seenName !== panel.name) {
    setSeenName(panel.name);
    setNameDraft(panel.name);
  }

  async function commitName() {
    setEditingName(false);
    const trimmed = nameDraft.trim();
    if (!trimmed || trimmed === panel.name) {
      setNameDraft(panel.name);
      return;
    }
    try {
      await api.renamePanel(panel.id, trimmed);
      updateName(panel.id, trimmed);
    } catch (err) {
      toast.error('Could not rename panel', {
        description: err instanceof Error ? err.message : String(err),
      });
      setNameDraft(panel.name);
    }
  }

  async function changeModeKind(next: ModeKind) {
    if (next === panel.mode.type) return;
    const config = DEFAULT_FOR_KIND[next];
    updateMode(panel.id, config);
    try {
      await api.setPanelMode(panel.id, config);
    } catch (err) {
      toast.error('Could not change mode', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async function updateModeConfig(next: ModeConfig) {
    updateMode(panel.id, next);
    try {
      await api.setPanelMode(panel.id, next);
    } catch (err) {
      toast.error('Could not update mode', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async function toggleRun() {
    try {
      if (running) {
        await api.stopPanel(panel.id);
      } else {
        await api.startPanel(panel.id);
      }
      setRunning(!running);
    } catch (err) {
      toast.error(running ? 'Could not stop panel' : 'Could not start panel', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async function disconnect() {
    try {
      await api.disconnectPanel(panel.id);
    } catch (err) {
      toast.error('Could not disconnect', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async function unpair() {
    try {
      await api.unpairPanel(panel.id);
      removePanel(panel.id);
    } catch (err) {
      toast.error('Could not unpair', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  function handleSourceChange(source: SourceConfig) {
    void updateModeConfig({ type: 'mirror', source });
  }

  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ duration: 0.28, ease: 'easeOut', delay: index * 0.04 }}
    >
      <Card className="overflow-hidden border-border/80 bg-card/60 backdrop-blur-sm">
        {/* ---- header ------------------------------------------------ */}
        <div className="flex items-center justify-between gap-3 px-5 pt-4 pb-3">
          <div className="flex min-w-0 items-center gap-3">
            <StatusDot status={panel.status} />
            {editingName ? (
              <Input
                autoFocus
                value={nameDraft}
                onChange={(e) => setNameDraft(e.target.value)}
                onBlur={commitName}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') e.currentTarget.blur();
                  if (e.key === 'Escape') {
                    setNameDraft(panel.name);
                    setEditingName(false);
                  }
                }}
                className="h-7 max-w-[200px] px-2 text-sm font-medium"
              />
            ) : (
              <button
                type="button"
                className="rounded-sm px-1 text-sm font-medium tracking-tight outline-none hover:bg-accent/40 focus-visible:ring-2 focus-visible:ring-ring"
                onClick={() => setEditingName(true)}
              >
                {panel.name}
              </button>
            )}
            <span className="hidden font-mono text-[11px] text-muted-foreground sm:inline">
              {panel.address}
            </span>
          </div>

          <div className="flex items-center gap-2">
            <Select
              value={panel.mode.type}
              onValueChange={(v) => changeModeKind(v as ModeKind)}
            >
              <SelectTrigger className="h-8 w-[160px] [&>span]:!flex [&>span]:items-center [&>span]:gap-2">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {(Object.keys(MODE_META) as ModeKind[]).map((kind) => {
                  const m = MODE_META[kind];
                  const Icon = m.Icon;
                  return (
                    <SelectItem key={kind} value={kind}>
                      <span className="flex items-center gap-2">
                        <Icon className="h-3.5 w-3.5 shrink-0" />
                        {m.label}
                      </span>
                    </SelectItem>
                  );
                })}
              </SelectContent>
            </Select>

            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-8 w-8"
                  aria-label="Panel actions"
                >
                  <MoreHorizontal className="h-4 w-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onClick={() => setEditingName(true)}>
                  Rename
                </DropdownMenuItem>
                <DropdownMenuItem onClick={disconnect}>
                  <Unplug className="h-4 w-4" />
                  Disconnect
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onClick={unpair}
                  className="text-destructive focus:text-destructive"
                >
                  <Trash2 className="h-4 w-4" />
                  Unpair
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>

        {/* ---- mode-specific body ------------------------------------ */}
        <div className="border-t border-border/70 bg-muted/10 px-5 py-4">
          <p className="mb-3 text-[11px] uppercase tracking-wider text-muted-foreground">
            {MODE_META[panel.mode.type].description}
          </p>

          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={panel.mode.type}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.16, ease: 'easeOut' }}
            >
              {panel.mode.type === 'mirror' && (
                <MirrorSettings
                  source={panel.mode.source}
                  onChange={handleSourceChange}
                />
              )}
              {panel.mode.type === 'solid' && (
                <SolidSettings
                  value={panel.mode.color}
                  onChange={(color) =>
                    updateModeConfig({ type: 'solid', color })
                  }
                />
              )}
              {panel.mode.type === 'scene' && (
                <SceneSettings
                  preset={panel.mode.preset}
                  onChange={(preset) =>
                    updateModeConfig({ type: 'scene', preset })
                  }
                />
              )}
              {panel.mode.type === 'off' && (
                <p className="text-sm text-muted-foreground">
                  This panel will hold steady — no updates will be sent until
                  you switch back to another mode.
                </p>
              )}
            </motion.div>
          </AnimatePresence>
        </div>

        {/* ---- brightness -------------------------------------------- */}
        <motion.div
          layout
          className="border-t border-border/70 px-5 py-4"
        >
          <div className="mb-2 flex items-center justify-between">
            <div className="flex items-center gap-2 text-[11px] uppercase tracking-wider text-muted-foreground">
              <Sun className="h-3.5 w-3.5" />
              Brightness
            </div>
            <span className="font-mono text-xs tabular-nums text-muted-foreground">
              {brightnessDraft}%
            </span>
          </div>
          <Slider
            value={[brightnessDraft]}
            min={0}
            max={100}
            step={1}
            onValueChange={handleBrightnessChange}
            onValueCommit={handleBrightnessCommit}
            aria-label="Panel brightness"
          />
        </motion.div>

        {/* ---- footer ------------------------------------------------ */}
        <div className="flex items-center justify-between gap-3 border-t border-border/70 px-5 py-3">
          <ColorSwatch color={liveColor ?? null} />
          <div className="flex items-center gap-2">
            <Button
              variant={running ? 'secondary' : 'default'}
              size="sm"
              onClick={toggleRun}
            >
              {running ? (
                <>
                  <Pause className="h-3.5 w-3.5" />
                  Stop
                </>
              ) : (
                <>
                  <Play className="h-3.5 w-3.5" />
                  Start
                </>
              )}
            </Button>
          </div>
        </div>
      </Card>
    </motion.div>
  );
}
