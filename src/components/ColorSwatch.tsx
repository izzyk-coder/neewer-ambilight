// Animated color swatch: shows the current color driving a panel.
// Animates color transitions over ~120ms so 20Hz updates feel smooth.

import { motion } from 'framer-motion';
import { cn } from '@/lib/utils';
import type { ColorRgb } from '@/types/ipc';

interface Props {
  color: ColorRgb | null;
  className?: string;
  showHex?: boolean;
}

function rgbToHex({ r, g, b }: ColorRgb): string {
  const toHex = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, '0');
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`.toUpperCase();
}

function toCss(color: ColorRgb | null): string {
  if (!color) return 'transparent';
  return `rgb(${color.r}, ${color.g}, ${color.b})`;
}

export function ColorSwatch({ color, className, showHex = true }: Props) {
  return (
    <div
      className={cn(
        'flex items-center gap-3 rounded-md border border-border bg-muted/30 px-3 py-2',
        className,
      )}
    >
      <motion.div
        aria-hidden
        className="h-6 w-12 rounded-sm border border-border/70 shadow-inner"
        initial={false}
        animate={{ backgroundColor: toCss(color) }}
        transition={{ duration: 0.12, ease: 'linear' }}
        style={{
          backgroundImage:
            color === null
              ? 'repeating-linear-gradient(45deg, rgba(255,255,255,0.08) 0 4px, transparent 4px 8px)'
              : undefined,
        }}
      />
      {showHex && (
        <span className="font-mono text-xs text-muted-foreground tracking-tight">
          {color ? rgbToHex(color) : '—'}
        </span>
      )}
    </div>
  );
}
