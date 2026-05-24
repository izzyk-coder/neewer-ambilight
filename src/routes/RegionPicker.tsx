// Fullscreen transparent overlay window rendered in the secondary
// `region-picker` Tauri window. Loaded when index.html is opened with
// `?picker=region&displayId=<id>`.
//
// Behavior:
//   - Renders a dim backdrop with a "hole" punched out at the current
//     drag rectangle, plus a 2px ring around the selection.
//   - Mouse down + drag draws the rectangle; mouse up commits and reports
//     the rect back to the backend via `report_region_pick`.
//   - Esc / right-click reports `null` (cancel).
//   - All client coords are converted to absolute screen coords using the
//     display origin baked into the URL.

import { useEffect, useMemo, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { api } from '@/lib/api';
import type { Rect } from '@/types/ipc';

interface ClientRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

function rectFromDrag(a: { x: number; y: number }, b: { x: number; y: number }): ClientRect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  const w = Math.abs(b.x - a.x);
  const h = Math.abs(b.y - a.y);
  return { x, y, w, h };
}

/** Parse `displayId` query param (NaN-safe). 0 means "unspecified". */
function readDisplayId(): number | null {
  const params = new URLSearchParams(window.location.search);
  const raw = params.get('displayId');
  if (raw == null) return null;
  const id = Number(raw);
  if (!Number.isFinite(id) || id === 0) return null;
  return id;
}

export default function RegionPicker() {
  const [start, setStart] = useState<{ x: number; y: number } | null>(null);
  const [current, setCurrent] = useState<{ x: number; y: number } | null>(null);
  const reportedRef = useRef(false);
  const displayId = useMemo(readDisplayId, []);

  // Live drag rect in client coords (window-local).
  const drag = useMemo<ClientRect | null>(() => {
    if (!start || !current) return null;
    return rectFromDrag(start, current);
  }, [start, current]);

  // ---- one-shot reporter -------------------------------------------------
  // Both the success and cancel paths flow through here; the guard prevents
  // double-reports if the user mashes Esc + mouseup at the same instant.
  async function report(rect: Rect | null) {
    if (reportedRef.current) return;
    reportedRef.current = true;
    try {
      await api.reportRegionPick(rect);
    } catch {
      // Best-effort — if reporting fails the backend's timeout will close
      // the window anyway.
    }
    // Close ourselves so the user's screen comes back even if the backend's
    // close call lost the race.
    try {
      await getCurrentWindow().close();
    } catch {
      /* already closing */
    }
  }

  // ---- keyboard cancel ---------------------------------------------------
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === 'Escape') {
        e.preventDefault();
        void report(null);
      }
    }
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ---- mouse handlers ----------------------------------------------------
  function onMouseDown(e: React.MouseEvent) {
    // Right-click cancels.
    if (e.button !== 0) {
      e.preventDefault();
      void report(null);
      return;
    }
    setStart({ x: e.clientX, y: e.clientY });
    setCurrent({ x: e.clientX, y: e.clientY });
  }

  function onMouseMove(e: React.MouseEvent) {
    if (start) setCurrent({ x: e.clientX, y: e.clientY });
  }

  function onMouseUp(e: React.MouseEvent) {
    if (!start) return;
    const end = { x: e.clientX, y: e.clientY };
    const local = rectFromDrag(start, end);

    // Too small? Treat as a cancelled click rather than emitting a 0×0 rect.
    if (local.w < 4 || local.h < 4) {
      void report(null);
      return;
    }

    // Convert window-local pixels → absolute screen pixels. The backend
    // positioned the window at the target display's origin, so the screen
    // position of the window IS the display origin.
    void (async () => {
      let originX = 0;
      let originY = 0;
      try {
        const pos = await getCurrentWindow().outerPosition();
        const factor = await getCurrentWindow().scaleFactor();
        // `outerPosition` is in physical pixels; divide by scale factor to
        // get the logical (CSS) pixel origin that matches our client coords.
        originX = pos.x / factor;
        originY = pos.y / factor;
      } catch {
        /* fall back to (0,0) — better than nothing */
      }

      const rect: Rect = {
        x: Math.round(originX + local.x),
        y: Math.round(originY + local.y),
        w: Math.max(1, Math.round(local.w)),
        h: Math.max(1, Math.round(local.h)),
      };
      void report(rect);
    })();
  }

  function onContextMenu(e: React.MouseEvent) {
    e.preventDefault();
    void report(null);
  }

  // ---- coordinate pill text (live, in screen coords) ---------------------
  const liveCoords = drag ? (
    <span className="font-mono">
      {Math.round(drag.x)},{Math.round(drag.y)} · {Math.round(drag.w)}×
      {Math.round(drag.h)}
    </span>
  ) : null;

  return (
    <div
      className="dark fixed inset-0 select-none overflow-hidden"
      style={{
        cursor: 'crosshair',
        // Slight tint so the user knows the overlay is active. Becomes a hole
        // inside the selection rect (see the inner div).
        background: drag ? 'transparent' : 'rgba(0, 0, 0, 0.35)',
      }}
      onMouseDown={onMouseDown}
      onMouseMove={onMouseMove}
      onMouseUp={onMouseUp}
      onContextMenu={onContextMenu}
    >
      {/* While dragging: render four dim strips around the selection so the
          inside stays bright/clear. This is simpler than CSS mask and works
          across both webviews. */}
      {drag && (
        <>
          {/* top */}
          <div
            className="absolute left-0 right-0"
            style={{ top: 0, height: drag.y, background: 'rgba(0,0,0,0.35)' }}
          />
          {/* bottom */}
          <div
            className="absolute left-0 right-0"
            style={{
              top: drag.y + drag.h,
              bottom: 0,
              background: 'rgba(0,0,0,0.35)',
            }}
          />
          {/* left */}
          <div
            className="absolute"
            style={{
              left: 0,
              top: drag.y,
              width: drag.x,
              height: drag.h,
              background: 'rgba(0,0,0,0.35)',
            }}
          />
          {/* right */}
          <div
            className="absolute"
            style={{
              left: drag.x + drag.w,
              right: 0,
              top: drag.y,
              height: drag.h,
              background: 'rgba(0,0,0,0.35)',
            }}
          />
          {/* selection ring */}
          <div
            className="pointer-events-none absolute"
            style={{
              left: drag.x,
              top: drag.y,
              width: drag.w,
              height: drag.h,
              boxShadow:
                'inset 0 0 0 2px hsl(var(--ring)), 0 0 0 1px rgba(0,0,0,0.5)',
            }}
          />
        </>
      )}

      {/* Instruction pill at the top */}
      <div className="pointer-events-none absolute inset-x-0 top-6 flex justify-center">
        <div
          className="rounded-full border border-white/10 bg-black/60 px-4 py-2 text-xs text-white/90 backdrop-blur"
          style={{ fontFamily: 'inherit' }}
        >
          Drag to select a region · Esc to cancel
          {displayId != null && (
            <span className="ml-2 font-mono text-white/50">
              display #{displayId}
            </span>
          )}
        </div>
      </div>

      {/* Live coordinates pill that tracks the cursor */}
      {drag && current && (
        <div
          className="pointer-events-none absolute rounded-md border border-white/10 bg-black/70 px-2 py-1 text-[11px] text-white/90 backdrop-blur"
          style={{
            // Offset so the pill doesn't sit under the cursor.
            left: current.x + 14,
            top: current.y + 14,
          }}
        >
          {liveCoords}
        </div>
      )}
    </div>
  );
}
