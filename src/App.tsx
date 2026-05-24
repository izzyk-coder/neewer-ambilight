// App shell — owns:
//   - initial hydration of the panel list from the backend
//   - global event subscriptions (status, color, errors)
//   - the pair dialog
//   - empty / loading / populated states for the panel list

import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Toaster } from '@/components/ui/sonner';
import { AppHeader } from '@/components/AppHeader';
import { EmptyState } from '@/components/EmptyState';
import { ErrorBoundary } from '@/components/ErrorBoundary';
import { PairDialog } from '@/components/PairDialog';
import { PanelCard } from '@/components/PanelCard';
import { api } from '@/lib/api';
import {
  combineUnlisten,
  onAppError,
  onPanelColorUpdate,
  onPanelStatusChanged,
} from '@/lib/events';
import { usePanels } from '@/stores/panels';
import { toast } from 'sonner';

export default function App() {
  // Wrap the whole shell so a render crash in any panel card surfaces a
  // visible error card instead of a blank window. Without this, a TypeError
  // in (e.g.) MirrorSettings would silently unmount the entire UI.
  return (
    <ErrorBoundary>
      <AppInner />
    </ErrorBoundary>
  );
}

function AppInner() {
  const panels = usePanels((s) => s.panels);
  const loaded = usePanels((s) => s.loaded);
  const loading = usePanels((s) => s.loading);
  const setPanels = usePanels((s) => s.setPanels);
  const setLoading = usePanels((s) => s.setLoading);
  const updateStatus = usePanels((s) => s.updateStatus);
  const updateColor = usePanels((s) => s.updateColor);

  const [pairOpen, setPairOpen] = useState(false);

  // ---- initial hydration + global event subscriptions ----------------
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    let cancelled = false;

    (async () => {
      setLoading(true);
      try {
        const initial = await api.listPanels();
        if (!cancelled) setPanels(initial);
      } catch (err) {
        if (!cancelled) {
          // Mark as loaded so the empty state shows instead of skeletons
          // hanging forever; the toast carries the actual failure.
          setPanels([]);
          setLoading(false);
          toast.error('Could not load panels', {
            description: err instanceof Error ? err.message : String(err),
          });
        }
      }

      try {
        const unlisten = await combineUnlisten(
          onPanelStatusChanged((e) => updateStatus(e.panelId, e.status)),
          onPanelColorUpdate((e) => updateColor(e.panelId, e.color)),
          onAppError((e) =>
            toast.error(e.kind ? e.kind : 'Error', {
              description: e.message,
            }),
          ),
        );
        if (cancelled) unlisten();
        else cleanup = unlisten;
      } catch (err) {
        toast.error('Could not subscribe to events', {
          description: err instanceof Error ? err.message : String(err),
        });
      }
    })();

    return () => {
      cancelled = true;
      if (cleanup) cleanup();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function startAll() {
    try {
      await api.startAll();
      toast.success('All panels running');
    } catch (err) {
      toast.error('Could not start all', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }
  async function stopAll() {
    try {
      await api.stopAll();
      toast.success('All panels stopped');
    } catch (err) {
      toast.error('Could not stop all', {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  return (
    <div className="flex h-full flex-col bg-background text-foreground">
      <AppHeader
        panelCount={panels.length}
        onPair={() => setPairOpen(true)}
        onStartAll={startAll}
        onStopAll={stopAll}
      />

      <main className="mx-auto w-full max-w-3xl flex-1 px-6 py-8">
        {loading && !loaded && <PanelSkeletons />}

        {loaded && panels.length === 0 && (
          <EmptyState onPair={() => setPairOpen(true)} />
        )}

        {panels.length > 0 && (
          <motion.div layout className="flex flex-col gap-4">
            <AnimatePresence initial={false}>
              {panels.map((p, i) => (
                <PanelCard key={p.id} panel={p} index={i} />
              ))}
            </AnimatePresence>
          </motion.div>
        )}
      </main>

      <PairDialog open={pairOpen} onOpenChange={setPairOpen} />

      <Toaster position="bottom-right" />
    </div>
  );
}

function PanelSkeletons() {
  return (
    <div className="flex flex-col gap-4">
      {[0, 1].map((i) => (
        <div
          key={i}
          className="h-48 animate-pulse rounded-lg border border-border bg-card/40"
        />
      ))}
    </div>
  );
}
