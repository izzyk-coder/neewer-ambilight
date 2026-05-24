// Mirror-mode settings: pick a source kind (screen / image / video) and
// the source-specific config (region for screen, file path for image/video).

import { useState } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { Crosshair, FileImage, FileVideo, Folder } from 'lucide-react';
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
import type { Rect, SourceConfig, SourceKind } from '@/types/ipc';
import { toast } from 'sonner';

interface Props {
  source: SourceConfig;
  onChange: (source: SourceConfig) => void;
}

const DEFAULT_REGION: Rect = { x: 0, y: 0, w: 1280, h: 720 };

function defaultForKind(kind: SourceKind): SourceConfig {
  switch (kind) {
    case 'screen':
      return { type: 'screen', region: DEFAULT_REGION };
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

export function MirrorSettings({ source, onChange }: Props) {
  const [picking, setPicking] = useState(false);

  function setKind(next: SourceKind) {
    if (next === source.type) return;
    onChange(defaultForKind(next));
  }

  async function pickRegion() {
    setPicking(true);
    try {
      const result = await api.pickScreenRegion();
      if (result.region && source.type === 'screen') {
        onChange({ ...source, region: result.region });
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
              disabled={picking}
            >
              <Crosshair className="h-3.5 w-3.5" />
              {picking ? 'Selecting…' : 'Select region'}
            </Button>
          </div>
        </div>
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
