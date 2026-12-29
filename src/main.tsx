import { StrictMode, type JSX } from 'react';
import { createRoot } from 'react-dom/client';
import './shelf.css';
import './app.css';
import sprite from './icons.svg?raw';
import { api, type Settings } from './api';
import { listen } from '@tauri-apps/api/event';
import { Shelf } from './Shelf';
import { SettingsWindow } from './Settings';
import { Dialog } from './Dialogs';
import { Toast } from './Toast';

const root = document.documentElement;
const light = matchMedia('(prefers-color-scheme: light)');

// Only the place in our code. The message could quote a clip.
addEventListener('error', e => void api.logUiError(e.lineno, e.colno).catch(() => {}));

async function main() {
  // Sample data, so the UI can be worked on in a normal browser
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) await (await import('./dev/mock')).install();

  // Our own static file, never user content
  document.body.insertAdjacentHTML('beforeend', sprite);
  const [page = '', ...rest] = location.hash.slice(1).split('/');
  root.dataset.page = page || 'shelf';

  const start = await api.start();
  root.dataset.os = start.os;
  let theme = start.settings.theme;
  const paint = () => {
    root.dataset.theme = theme === 'system' ? (light.matches ? 'light' : 'dark') : theme;
  };
  const accent = (c: string | null) => {
    if (c) root.style.setProperty('--accent', c);
  };
  paint();
  accent(start.accent);
  light.addEventListener('change', paint);
  void listen<Settings>('settings', e => {
    theme = e.payload.theme;
    paint();
  });
  void listen<{ accent: string | null }>('open', e => accent(e.payload.accent));
  // The web view's own menu offers Reload and similar
  addEventListener('contextmenu', e => {
    if (!(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) e.preventDefault();
  });

  const pages: Record<string, () => JSX.Element> = {
    '': () => <Shelf start={start} />,
    settings: () => <SettingsWindow start={start} at={rest[0]} />,
    toast: () => <Toast hex={rest[0] ?? ''} />,
  };
  createRoot(document.getElementById('root')!).render(
    <StrictMode>{(pages[page] ?? (() => <Dialog page={page} arg={rest[0] ?? ''} />))()}</StrictMode>,
  );
}
void main();
