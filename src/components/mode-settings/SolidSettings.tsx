// Solid color picker for a panel. Uses react-colorful's RGB-aware picker
// + a hex input. Calls `onChange` debounced to avoid spamming the backend.

import { useRef, useState } from 'react';
// Note: deliberately not using useEffect to mirror props — the new
// react-hooks linter would flag setState-in-effect. Instead we use the
// official "adjust state during render" pattern from React docs.
import { HexColorPicker } from 'react-colorful';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { ColorRgb } from '@/types/ipc';

interface Props {
  value: ColorRgb;
  onChange: (color: ColorRgb) => void;
}

function rgbToHex({ r, g, b }: ColorRgb): string {
  const toHex = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, '0');
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

function hexToRgb(hex: string): ColorRgb | null {
  const cleaned = hex.replace('#', '').trim();
  if (!/^([0-9a-fA-F]{6})$/.test(cleaned)) return null;
  return {
    r: parseInt(cleaned.slice(0, 2), 16),
    g: parseInt(cleaned.slice(2, 4), 16),
    b: parseInt(cleaned.slice(4, 6), 16),
  };
}

export function SolidSettings({ value, onChange }: Props) {
  const debounceRef = useRef<number | null>(null);

  // "Adjust state when a prop changes" pattern from the React docs.
  // We store the previous `value` in state alongside the user-visible
  // strings so we can resync without an effect.
  const incomingHex = rgbToHex(value);
  const [prevHex, setPrevHex] = useState<string>(incomingHex);
  const [local, setLocal] = useState<string>(incomingHex);
  const [hexInput, setHexInput] = useState<string>(incomingHex);
  if (incomingHex !== prevHex) {
    setPrevHex(incomingHex);
    setLocal(incomingHex);
    setHexInput(incomingHex);
  }

  function emit(hex: string) {
    const rgb = hexToRgb(hex);
    if (!rgb) return;
    if (debounceRef.current !== null) window.clearTimeout(debounceRef.current);
    debounceRef.current = window.setTimeout(() => {
      onChange(rgb);
    }, 60);
  }

  function handlePickerChange(hex: string) {
    setLocal(hex);
    setHexInput(hex);
    emit(hex);
  }

  function handleHexCommit() {
    const candidate = hexInput.startsWith('#') ? hexInput : `#${hexInput}`;
    const rgb = hexToRgb(candidate);
    if (rgb) {
      setLocal(candidate.toLowerCase());
      setHexInput(candidate.toLowerCase());
      onChange(rgb);
    } else {
      // revert
      setHexInput(local);
    }
  }

  return (
    <div className="grid gap-4 sm:grid-cols-[auto,1fr]">
      <div className="rounded-md border border-border bg-muted/30 p-2">
        <HexColorPicker
          color={local}
          onChange={handlePickerChange}
          style={{ width: 200, height: 160 }}
        />
      </div>
      <div className="flex flex-col gap-3">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="solid-hex" className="text-xs text-muted-foreground">
            Hex
          </Label>
          <Input
            id="solid-hex"
            value={hexInput}
            onChange={(e) => setHexInput(e.target.value)}
            onBlur={handleHexCommit}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.currentTarget.blur();
              }
            }}
            className="h-9 font-mono uppercase"
            maxLength={7}
            spellCheck={false}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label className="text-xs text-muted-foreground">Preview</Label>
          <div
            className="h-9 rounded-md border border-border shadow-inner"
            style={{ backgroundColor: local }}
            aria-hidden
          />
        </div>
      </div>
    </div>
  );
}
