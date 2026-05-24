// Tiny status indicator: dot that animates per connection state.

import { cn } from '@/lib/utils';
import type { PanelStatus } from '@/types/ipc';

const COLOR: Record<PanelStatus, string> = {
  connected: 'bg-emerald-500',
  connecting: 'bg-amber-400',
  disconnected: 'bg-zinc-500',
  error: 'bg-red-500',
};

const LABEL: Record<PanelStatus, string> = {
  connected: 'Connected',
  connecting: 'Connecting',
  disconnected: 'Disconnected',
  error: 'Error',
};

interface Props {
  status: PanelStatus;
  showLabel?: boolean;
  className?: string;
}

export function StatusDot({ status, showLabel = false, className }: Props) {
  return (
    <span
      className={cn('inline-flex items-center gap-2', className)}
      aria-label={LABEL[status]}
    >
      <span className="relative inline-flex h-2.5 w-2.5">
        {status === 'connected' && (
          <span className="absolute inset-0 rounded-full bg-emerald-500/40 animate-pulse-dot" />
        )}
        {status === 'connecting' && (
          <span className="absolute inset-0 rounded-full bg-amber-400/40 animate-pulse-dot" />
        )}
        <span
          className={cn(
            'relative inline-block h-2.5 w-2.5 rounded-full',
            COLOR[status],
          )}
        />
      </span>
      {showLabel && (
        <span className="text-xs text-muted-foreground">{LABEL[status]}</span>
      )}
    </span>
  );
}
