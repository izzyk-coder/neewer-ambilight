// Mirror-mode settings: pick a source kind (screen / image / video) and
// the source-specific config:
//   - screen: which display, whole display vs. a custom rectangular region
//   - image:  file path
//   - video:  file path

import { useEffect, useState } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { Crosshair, FileImage, FileVideo, Folder, Monitor } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
import { api } from '@/lib/api';
import type { DisplayInfo, Rect, SourceConfig, SourceKind } from '@/types/ipc';
import { toast } from 'sonner';

interface Props {
  source: SourceConfig;
  onChange: (source: SourceConfig) => void;
}

type RegionMode = 'whole' | 'custom';

const DEFAULT_REGION: Rect = { x: 0, y: 0, w: 1280, h: 720 };

function defaultForKind(kind: SourceKind): SourceConfig {
  switch (kind) {
    case 'screen':
      return { type: 'screen', region: DEFAULT_REGION, displayId: null };
    case 'image':
      return { type: 'image', path: '' };
    case 'video':
      return { type: 'video', path: '' };
  }
}

function basename(path: string): string {
  if (!path) return '';
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? path;
}

/** True if `region` is identical to `display.bounds`. */
function regionMatchesDisplay(region: Rect, display: DisplayInfo): boolean {
  return (
    region.x === display.bounds.x &&
    region.y === display.bounds.y &&
    region.w === display.bounds.w &&
    region.h === display.bounds.h
  );
}

/** Resolve the display the current source is configured against. */
function findDisplay(
  displays: DisplayInfo[],
  id: number | null | undefined,
): DisplayInfo | undefined {
  if (id != null) {
    const exact = displays.find((d) => d.id === id);
    if (exact) return exact;
  }
  return displays.find((d) => d.primary) ?? displays[0];
}

export function MirrorSettings({ source, onChange }: Props) {
  const [picking, setPicking] = useState(false);
  const [displays, setDisplays] = useState<DisplayInfo[]>([]);
  const [loadingDisplays, setLoadingDisplays] = useState(false);

  // Fetch displays once on mount (and again if the user opens the dropdown —
  // see `onOpenChange` below). Re-fetching covers display hot-plug.
  useEffect(() => {
    let cancelled = false;
    if (source.type !== 'screen') return;
    setLoadingDisplays(true);
    api
      .listDisplays()
      .then((list) => {
        if (!cancelled) setDisplays(list);
      })
      .catch((err) => {
        if (!cancelled) {
          toast.error('Could not enumerate displays', {
            description: err instanceof Error ? err.message : String(err),
          });
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingDisplays(false);
      });
    return () => {
      cancelled = true;
    };
  }, [source.type]);

  const currentDisplay =
    source.type === 'screen' ? findDisplay(displays, source.displayId) : undefined;

  const regionMode: RegionMode =
    source.type === 'screen' && currentDisplay
      ? regionMatchesDisplay(source.region, currentDisplay)
        ? 'whole'
        : 'custom'
      : 'custom';

  function setKind(next: SourceKind) {
    if (next === source.type) return;
    onChange(defaultForKind(next));
  }

  function setDisplay(id: number) {
    if (source.type !== 'screen') return;
    const next = displays.find((d) => d.id === id);
    if (!next) return;
    // Switching display defaults to "whole display" — a custom region from
    // a different monitor's coordinate space wouldn't make sense.
    onChange({
      type: 'screen',
      displayId: next.id,
      region: { ...next.bounds },
    });
  }

  function setRegionMode(next: RegionMode) {
    if (source.type !== 'screen') return;
    if (next === regionMode) return;
    if (next === 'whole') {
      if (!currentDisplay) return;
      onChange({
        type: 'screen',
        displayId: currentDisplay.id,
        region: { ...currentDisplay.bounds },
      });
    } else {
      // Going to Custom: keep the existing region. If it currently matches
      // the whole display, shrink it to a small centered preview so the
      // user can clearly see they're in custom mode before re-picking.
      const region =
        currentDisplay && regionMatchesDisplay(source.region, currentDisplay)
          ? {
              x: currentDisplay.bounds.x + Math.floor(currentDisplay.bounds.w * 0.25),
              y: currentDisplay.bounds.y + Math.floor(currentDisplay.bounds.h * 0.25),
              w: Math.floor(currentDisplay.bounds.w * 0.5),
              h: Math.floor(currentDisplay.bounds.h * 0.5),
            }
          : source.region;
      onChange({
        type: 'screen',
        displayId: currentDisplay?.id ?? source.displayId ?? null,
        region,
      });
    }
  }

  async function pickRegion() {
    if (source.type !== 'screen') return;
    setPicking(true);
    try {
      const targetDisplayId = currentDisplay?.id ?? source.displayId ?? null;
      const result = await api.pickScreenRegion(targetDisplayId);
      if (result.region) {
        onChange({
          type: 'screen',
          displayId: targetDisplayId,
          region: result.region,
        });
      }
    } catch (err) {
      toast.error('Region picker failed', {
        description: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setPicking(false);
    }
  }

  async function pickFile(kind: 'image' | 'video') {
    try {
      const filters =
        kind === 'image'
          ? [
              {
                name: 'Images',
                extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp'],
              },
            ]
          : [
              {
                name: 'Video',
                extensions: ['mp4', 'mov', 'mkv', 'webm', 'avi'],
              },
            ];
      const picked = await openDialog({
        multiple: false,
        directory: false,
        filters,
      });
      if (typeof picked === 'string' && picked) {
        if (kind === 'image') onChange({ type: 'image', path: picked });
        else onChange({ type: 'video', path: picked });
      }
    } catch (err) {
      toast.error('File picker failed', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-center">
        <Label className="text-xs text-muted-foreground sm:w-24">Source</Label>
        <Select value={source.type} onValueChange={(v) => setKind(v as SourceKind)}>
          <SelectTrigger className="h-9 max-w-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="screen">
              <span className="inline-flex items-center gap-2">
                <Crosshair className="h-3.5 w-3.5" />
                Screen region
              </span>
            </SelectItem>
            <SelectItem value="image">
              <span className="inline-flex items-center gap-2">
                <FileImage className="h-3.5 w-3.5" />
                Image file
              </span>
            </SelectItem>
            <SelectItem value="video">
              <span className="inline-flex items-center gap-2">
                <FileVideo className="h-3.5 w-3.5" />
                Video file
              </span>
            </SelectItem>
          </SelectContent>
        </Select>
      </div>

      {source.type === 'screen' && (
        <>
          <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-center">
            <Label className="text-xs text-muted-foreground sm:w-24">Display</Label>
            <Select
              value={currentDisplay ? String(currentDisplay.id) : ''}
              onValueChange={(v) => setDisplay(Number(v))}
              // Refresh the list on open so hot-plugged monitors appear.
              onOpenChange={(open) => {
                if (open) {
                  api.listDisplays().then(setDisplays).catch(() => {});
                }
              }}
            >
              <SelectTrigger className="h-9 max-w-xs">
                <SelectValue
                  placeholder={loadingDisplays ? 'Loading…' : 'Pick a display'}
                />
              </SelectTrigger>
              <SelectContent>
                {displays.map((d) => (
                  <SelectItem key={d.id} value={String(d.id)}>
                    <span className="inline-flex items-center gap-2">
                      <Monitor className="h-3.5 w-3.5" />
                      {d.name}
                      <span className="font-mono text-[10px] text-muted-foreground">
                        {d.bounds.w}×{d.bounds.h}
                      </span>
                      {d.primary && (
                        <span className="rounded bg-muted px-1 text-[10px] uppercase text-muted-foreground">
                          primary
                        </span>
                      )}
                    </span>
                  </SelectItem>
                ))}
                {displays.length === 0 && (
                  <SelectItem value="__none__" disabled>
                    No displays available
                  </SelectItem>
                )}
              </SelectContent>
            </Select>
          </div>

          <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-center">
            <Label className="text-xs text-muted-foreground sm:w-24">Capture</Label>
            <div className="inline-flex rounded-md border border-border bg-muted/30 p-0.5 text-xs">
              <button
                type="button"
                className={`rounded-[5px] px-3 py-1 transition-colors ${
                  regionMode === 'whole'
                    ? 'bg-background text-foreground shadow-sm'
                    : 'text-muted-foreground hover:text-foreground'
                }`}
                onClick={() => setRegionMode('whole')}
              >
                Whole display
              </button>
              <button
                type="button"
                className={`rounded-[5px] px-3 py-1 transition-colors ${
                  regionMode === 'custom'
                    ? 'bg-background text-foreground shadow-sm'
                    : 'text-muted-foreground hover:text-foreground'
                }`}
                onClick={() => setRegionMode('custom')}
              >
                Custom region
              </button>
            </div>
          </div>

          {regionMode === 'custom' && (
            <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-start">
              <Label className="text-xs text-muted-foreground sm:w-24 sm:pt-2">
                Region
              </Label>
              <div className="flex flex-wrap items-center gap-3">
                <code className="font-mono text-xs text-muted-foreground">
                  {source.region.x},{source.region.y} → {source.region.w}×
                  {source.region.h}
                </code>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={pickRegion}
                  disabled={picking || !currentDisplay}
                >
                  <Crosshair className="h-3.5 w-3.5" />
                  {picking
                    ? 'Selecting…'
                    : currentDisplay &&
                      regionMatchesDisplay(source.region, currentDisplay)
                    ? 'Pick region…'
                    : 'Re-pick'}
                </Button>
              </div>
            </div>
          )}
        </>
      )}

      {source.type === 'image' && (
        <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-start">
          <Label className="text-xs text-muted-foreground sm:w-24 sm:pt-2">
            Image
          </Label>
          <div className="flex flex-wrap items-center gap-3">
            <span className="font-mono text-xs text-muted-foreground truncate max-w-[260px]">
              {source.path ? basename(source.path) : 'No image selected'}
            </span>
            <Button variant="outline" size="sm" onClick={() => pickFile('image')}>
              <Folder className="h-3.5 w-3.5" />
              Choose file
            </Button>
          </div>
        </div>
      )}

      {source.type === 'video' && (
        <div className="grid gap-2 sm:grid-cols-[auto,1fr] sm:items-start">
          <Label className="text-xs text-muted-foreground sm:w-24 sm:pt-2">
            Video
          </Label>
          <div className="flex flex-wrap items-center gap-3">
            <span className="font-mono text-xs text-muted-foreground truncate max-w-[260px]">
              {source.path ? basename(source.path) : 'No video selected'}
            </span>
            <Button variant="outline" size="sm" onClick={() => pickFile('video')}>
              <Folder className="h-3.5 w-3.5" />
              Choose file
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
