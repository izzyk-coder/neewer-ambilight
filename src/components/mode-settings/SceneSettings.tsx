// NEEWER's nine built-in scene presets. The numeric preset value (1-9)
// matches the firmware indices used by NeewerLite-Python.

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
import { Label } from '@/components/ui/label';

interface Props {
  preset: number;
  onChange: (preset: number) => void;
}

interface Preset {
  id: number;
  name: string;
  description: string;
}

const PRESETS: Preset[] = [
  { id: 1, name: 'Cop Car', description: 'Red and blue strobe' },
  { id: 2, name: 'Ambulance', description: 'White and red flashing' },
  { id: 3, name: 'Fire Engine', description: 'Red emergency flicker' },
  { id: 4, name: 'Fireworks', description: 'Random bursts' },
  { id: 5, name: 'Party', description: 'Multicolor disco' },
  { id: 6, name: 'Candle', description: 'Warm flickering flame' },
  { id: 7, name: 'Lightning', description: 'Cool white flashes' },
  { id: 8, name: 'Paparazzi', description: 'Sudden bright flashes' },
  { id: 9, name: 'TV Screen', description: 'Cool blue-white shift' },
];

export function SceneSettings({ preset, onChange }: Props) {
  const current = PRESETS.find((p) => p.id === preset) ?? PRESETS[0];

  return (
    <div className="flex flex-col gap-2">
      <Label className="text-xs text-muted-foreground">Scene preset</Label>
      <Select
        value={String(current.id)}
        onValueChange={(v) => onChange(Number(v))}
      >
        <SelectTrigger className="h-9 max-w-sm">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {PRESETS.map((p) => (
            <SelectItem key={p.id} value={String(p.id)}>
              <div className="flex flex-col">
                <span className="text-sm">{p.name}</span>
                <span className="text-[11px] text-muted-foreground">
                  {p.description}
                </span>
              </div>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">
        Effects run on the panel's onboard firmware — no source frames required.
      </p>
    </div>
  );
}
