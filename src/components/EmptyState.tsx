// Empty state shown when no panels are paired.

import { motion } from 'framer-motion';
import { Lightbulb, Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';

interface Props {
  onPair: () => void;
}

export function EmptyState({ onPair }: Props) {
  return (
    <motion.div
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.4, ease: 'easeOut' }}
      className="flex min-h-[60vh] flex-col items-center justify-center text-center"
    >
      <div className="relative mb-6 flex h-20 w-20 items-center justify-center rounded-2xl border border-border bg-muted/40">
        <Lightbulb className="h-9 w-9 text-muted-foreground" strokeWidth={1.5} />
        <span className="pointer-events-none absolute inset-0 rounded-2xl bg-gradient-to-br from-amber-400/10 to-transparent" />
      </div>
      <h2 className="text-xl font-semibold tracking-tight">
        Pair your first NEEWER panel
      </h2>
      <p className="mt-2 max-w-sm text-sm text-muted-foreground">
        Discover nearby panels over Bluetooth, then drive their color from a
        screen region, image, video, or solid color.
      </p>
      <Button className="mt-6" onClick={onPair}>
        <Plus className="mr-1.5 h-4 w-4" />
        Pair a panel
      </Button>
    </motion.div>
  );
}
