// Sticky top bar: title, primary actions, theme toggle.

import { Moon, Pause, Play, Plus, Sun } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useTheme } from '@/stores/theme';
import { cn } from '@/lib/utils';

interface Props {
  panelCount: number;
  onPair: () => void;
  onStartAll: () => void;
  onStopAll: () => void;
  className?: string;
}

export function AppHeader({
  panelCount,
  onPair,
  onStartAll,
  onStopAll,
  className,
}: Props) {
  const theme = useTheme((s) => s.theme);
  const toggle = useTheme((s) => s.toggle);

  return (
    <header
      className={cn(
        'sticky top-0 z-30 flex h-14 items-center justify-between gap-3 border-b border-border bg-background/80 px-6 backdrop-blur supports-[backdrop-filter]:bg-background/60',
        className,
      )}
      data-tauri-drag-region
    >
      <div className="flex items-center gap-3" data-tauri-drag-region>
        <div
          className="flex h-7 w-7 items-center justify-center rounded-md bg-gradient-to-br from-amber-300 via-rose-400 to-violet-500 shadow-sm"
          aria-hidden
        />
        <div className="flex flex-col leading-tight" data-tauri-drag-region>
          <span className="text-sm font-semibold tracking-tight">
            Neewer Ambilight
          </span>
          <span className="text-[11px] text-muted-foreground">
            {panelCount === 0
              ? 'No panels paired'
              : `${panelCount} panel${panelCount === 1 ? '' : 's'}`}
          </span>
        </div>
      </div>

      <div className="flex items-center gap-1.5">
        <Button
          variant="ghost"
          size="sm"
          onClick={onStartAll}
          disabled={panelCount === 0}
          aria-label="Start all panels"
        >
          <Play className="h-3.5 w-3.5" />
          Start all
        </Button>
        <Button
          variant="ghost"
          size="sm"
          onClick={onStopAll}
          disabled={panelCount === 0}
          aria-label="Stop all panels"
        >
          <Pause className="h-3.5 w-3.5" />
          Stop all
        </Button>
        <div className="mx-1 h-5 w-px bg-border" aria-hidden />
        <Button size="sm" onClick={onPair} aria-label="Pair new panel">
          <Plus className="h-3.5 w-3.5" />
          Pair
        </Button>
        <Button
          variant="ghost"
          size="icon"
          onClick={toggle}
          aria-label={
            theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'
          }
          className="ml-1 h-9 w-9"
        >
          {theme === 'dark' ? (
            <Sun className="h-4 w-4" />
          ) : (
            <Moon className="h-4 w-4" />
          )}
        </Button>
      </div>
    </header>
  );
}
