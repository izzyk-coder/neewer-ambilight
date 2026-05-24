import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';
import App from './App';
import RegionPicker from './routes/RegionPicker';

// Default to dark mode; the theme store can override at runtime.
document.documentElement.classList.add('dark');

// The picker overlay opens index.html with `?picker=region`. Detect that and
// render a stripped-down component instead of the full app. This keeps the
// picker window from running the panel store hydration / event subscriptions
// it doesn't need.
const isRegionPicker = new URLSearchParams(window.location.search).get('picker') === 'region';

if (isRegionPicker) {
  // The body keeps the .bg-background class via Tailwind base styles which
  // would defeat the transparent webview. Force the body backgrounds clear
  // so the OS desktop shows through.
  document.documentElement.style.background = 'transparent';
  document.body.style.background = 'transparent';
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>{isRegionPicker ? <RegionPicker /> : <App />}</StrictMode>,
);
