// Theme store — toggles the `dark` class on <html>. Dark by default,
// persisted to localStorage so the app remembers the user's choice.

import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export type Theme = 'light' | 'dark';

type ThemeState = {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  toggle: () => void;
};

function applyToDom(theme: Theme) {
  const root = document.documentElement;
  if (theme === 'dark') root.classList.add('dark');
  else root.classList.remove('dark');
}

export const useTheme = create<ThemeState>()(
  persist(
    (set, get) => ({
      theme: 'dark',
      setTheme: (theme) => {
        applyToDom(theme);
        set({ theme });
      },
      toggle: () => {
        const next: Theme = get().theme === 'dark' ? 'light' : 'dark';
        applyToDom(next);
        set({ theme: next });
      },
    }),
    {
      name: 'neewer-ambilight-theme',
      onRehydrateStorage: () => (state) => {
        if (state) applyToDom(state.theme);
      },
    },
  ),
);
