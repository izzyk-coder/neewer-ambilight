// Pair dialog — runs a BLE scan and lists discovered devices.
//
// Lifecycle:
//   - on open: start a scan, subscribe to `scan-result` events
//   - on close: stop the scan, unsubscribe
//
// Devices that look like NEEWER products (looksLikeNeewer === true) sort to
// the top with a badge. Others are still listed so e.g. a renamed panel can
// still be paired.

import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Bluetooth, LoaderCircle, Signal } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { ScrollArea } from '@/components/ui/scroll-area';
import { api } from '@/lib/api';
import { onScanResult } from '@/lib/events';
import { usePanels } from '@/stores/panels';
import type { DiscoveredDevice } from '@/types/ipc';
import { cn } from '@/lib/utils';
import { toast } from 'sonner';

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function PairDialog({ open, onOpenChange }: Props) {
  const [devices, setDevices] = useState<DiscoveredDevice[]>([]);
  const [pairingAddr, setPairingAddr] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const upsertPanel = usePanels((s) => s.upsertPanel);
  const seen = useRef<Set<string>>(new Set());

  // Drive the scan lifecycle from `open`.
  useEffect(() => {
    if (!open) return;

    let unlisten: (() => void) | undefined;
    let cancelled = false;

    (async () => {
      setDevices([]);
      seen.current = new Set();
      setScanning(true);
      try {
        unlisten = await onScanResult((evt) => {
          if (cancelled) return;
          setDevices((prev) => {
            // dedupe + update rssi if known
            const idx = prev.findIndex((d) => d.address === evt.address);
            if (idx === -1) {
              seen.current.add(evt.address);
              return [...prev, evt];
            }
            const next = prev.slice();
            next[idx] = { ...next[idx], ...evt };
            return next;
          });
        });
        await api.startScan(10_000);
      } catch (err) {
        toast.error('Could not start scan', {
          description: err instanceof Error ? err.message : String(err),
        });
        setScanning(false);
      }
    })();

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
      // best-effort stop; ignore errors on close
      api.stopScan().catch(() => {});
      setScanning(false);
    };
  }, [open]);

  async function pair(device: DiscoveredDevice) {
    setPairingAddr(device.address);
    try {
      const panel = await api.pairPanel(
        device.address,
        device.name?.trim() || 'NEEWER panel',
      );
      upsertPanel(panel);
      toast.success(`Paired ${panel.name}`);
      onOpenChange(false);
    } catch (err) {
      toast.error('Could not pair', {
        description: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setPairingAddr(null);
    }
  }

  // sort: NEEWER-like first, then strongest signal
  const sorted = [...devices].sort((a, b) => {
    if (a.looksLikeNeewer !== b.looksLikeNeewer)
      return a.looksLikeNeewer ? -1 : 1;
    return (b.rssi ?? -200) - (a.rssi ?? -200);
  });

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Bluetooth className="h-4 w-4" />
            Pair a panel
          </DialogTitle>
          <DialogDescription>
            Make sure your NEEWER panel is powered on and within Bluetooth
            range.
          </DialogDescription>
        </DialogHeader>

        <div className="mt-1 flex items-center justify-between gap-2">
          <span className="flex items-center gap-2 text-xs text-muted-foreground">
            {scanning ? (
              <>
                <LoaderCircle className="h-3 w-3 animate-spin" />
                Scanning for devices…
              </>
            ) : (
              <>Scan stopped</>
            )}
          </span>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setDevices([]);
              seen.current = new Set();
              api.stopScan().catch(() => {});
              api
                .startScan(10_000)
                .then(() => setScanning(true))
                .catch((err) =>
                  toast.error('Rescan failed', {
                    description:
                      err instanceof Error ? err.message : String(err),
                  }),
                );
            }}
          >
            Rescan
          </Button>
        </div>

        <ScrollArea className="h-[280px] rounded-md border border-border bg-muted/20">
          <ul className="divide-y divide-border/60">
            <AnimatePresence initial={false}>
              {sorted.map((d) => (
                <motion.li
                  key={d.address}
                  layout
                  initial={{ opacity: 0, x: -8 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0 }}
                  transition={{ duration: 0.18 }}
                  className="flex items-center justify-between gap-3 px-3 py-2.5"
                >
                  <div className="flex min-w-0 flex-col">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-medium">
                        {d.name || 'Unknown device'}
                      </span>
                      {d.looksLikeNeewer && (
                        <span className="rounded-sm bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-400">
                          NEEWER
                        </span>
                      )}
                    </div>
                    <span className="font-mono text-[11px] text-muted-foreground">
                      {d.address}
                    </span>
                  </div>
                  <div className="flex items-center gap-3">
                    <RssiBars rssi={d.rssi} />
                    <Button
                      size="sm"
                      onClick={() => pair(d)}
                      disabled={pairingAddr === d.address}
                    >
                      {pairingAddr === d.address ? (
                        <>
                          <LoaderCircle className="h-3.5 w-3.5 animate-spin" />
                          Pairing…
                        </>
                      ) : (
                        'Pair'
                      )}
                    </Button>
                  </div>
                </motion.li>
              ))}
            </AnimatePresence>

            {sorted.length === 0 && (
              <li className="flex h-[260px] flex-col items-center justify-center gap-2 text-sm text-muted-foreground">
                <Signal className="h-5 w-5 text-muted-foreground/60" />
                {scanning
                  ? 'No devices yet — keep scanning…'
                  : 'No devices found'}
              </li>
            )}
          </ul>
        </ScrollArea>
      </DialogContent>
    </Dialog>
  );
}

function RssiBars({ rssi }: { rssi: number | null }) {
  if (rssi === null) {
    return <span className="font-mono text-xs text-muted-foreground">—</span>;
  }
  // RSSI typically ranges -30 (close) to -100 (far)
  const strength =
    rssi >= -50 ? 4 : rssi >= -65 ? 3 : rssi >= -80 ? 2 : 1;
  return (
    <span className="flex items-end gap-0.5" aria-label={`RSSI ${rssi}dBm`}>
      {[1, 2, 3, 4].map((i) => (
        <span
          key={i}
          className={cn(
            'w-[3px] rounded-sm',
            i <= strength ? 'bg-foreground/80' : 'bg-foreground/15',
          )}
          style={{ height: 4 + i * 2 }}
        />
      ))}
    </span>
  );
}
