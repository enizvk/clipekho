import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { api } from './api';
import { emit } from '@tauri-apps/api/event';
import { calls, defaults, install, setCanPaste, setImport, setNewer } from './dev/mock';
import { SettingsWindow } from './Settings';

let root: Root;
const settle = () => act(async () => { await new Promise(r => setTimeout(r)); });
const click = async (text: string) => { act(() => { [...document.querySelectorAll('button')].find(b => b.textContent === text)!.click(); }); await settle(); };
const saved = () => calls.filter(c => c.cmd === 'set_settings');

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  install();
  document.body.innerHTML = '<div id="root"></div>';
  root = createRoot(document.getElementById('root')!);
  const start = await api.start();
  act(() => root.render(<SettingsWindow start={start} />));
  await click('General');
});
afterEach(() => act(() => root.unmount()));

describe('accessibility access', () => {
  it('drops the notice once you return after allowing it', async () => {
    setCanPaste(false);
    const start = await api.start();
    act(() => root.render(<SettingsWindow key="blocked" start={start} />));
    await click('General');
    expect(document.body.textContent).toContain('Accessibility access');
    setCanPaste(true);
    act(() => { window.dispatchEvent(new Event('focus')); });
    await settle();
    expect(document.body.textContent).not.toContain('Accessibility access');
  });
});

describe('check for updates from the menu bar', () => {
  const checks = () => calls.filter(c => c.cmd === 'check_updates').length;
  it('opens on Updates and checks right away', async () => {
    const start = await api.start();
    act(() => root.render(<SettingsWindow key="menu" start={start} at="check" />));
    await settle();
    expect(document.querySelector('h2')!.textContent).toBe('Updates');
    expect(checks()).toBe(1);
    expect(document.body.textContent).toContain('Up to date');
  });
  it('checks when Settings is already open', async () => {
    await act(async () => { await emit('settings-page', 'check'); });
    await settle();
    expect(document.body.textContent).toContain('Up to date');
    expect(checks()).toBe(1);
  });
});

describe('settings import', () => {
  it('asks before it replaces anything and says how many clips would go', async () => {
    setImport({ settings: { ...defaults, dense: false }, deletes: 3 });
    await click('Import…');
    expect(saved()).toHaveLength(0);
    expect(document.body.textContent).toContain('3 clips');
    await click('Replace and delete');
    expect((saved()[0]!.args.settings as typeof defaults).dense).toBe(false);
  });
  it('changes nothing after Cancel, or when no file was chosen', async () => {
    setImport({ settings: defaults, deletes: 0 });
    await click('Import…');
    await click('Cancel');
    setImport(null);
    await click('Import…');
    expect(saved()).toHaveLength(0);
    expect(document.body.textContent).not.toContain('Replace');
  });
});

describe('settings title', () => {
  it('shows the app icon and moves the window when dragged', async () => {
    const title = document.querySelector('.titlebar')!;
    expect(title.textContent).toBe('Clipekho Settings');
    expect(title.querySelector('img')?.getAttribute('src')).toContain('128x128');
    act(() => { title.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, cancelable: true, button: 0 })); });
    expect(calls.some(c => c.cmd === 'drag')).toBe(true);
  });
});

describe('maximum clips', () => {
  it('lists up to 5,000 and shows a bigger limit as custom', async () => {
    await act(async () => { await api.setSettings({ ...defaults, max: 25_000 }); });
    await click('History');
    const pick = document.querySelector<HTMLSelectElement>('select[aria-label="Maximum clips"]')!;
    expect([...pick.options].map(o => o.value)).toEqual(['100', '250', '500', '1000', '2500', '5000', 'custom']);
    expect(pick.value).toBe('custom');
    expect(document.querySelector<HTMLInputElement>('input[type="number"]')!.value).toBe('25000');
  });
});

describe('about page', () => {
  it('names the author, the license and the version', async () => {
    await click('About');
    for (const t of ['Eniz Karadzha', 'GPL-3.0', 'Version 0.1.2']) expect(document.body.textContent).toContain(t);
  });
  it('opens its links by name, so the page can not send its own address', async () => {
    await click('About');
    for (const b of ['Source code', 'Sponsor']) await click(b);
    expect(document.body.textContent).not.toContain('Profile');
    expect(calls.filter(c => c.cmd === 'open_page').map(c => c.args.page)).toEqual(['repo', 'sponsor']);
  });
});

describe('updates', () => {
  it('says when this is the newest version', async () => {
    setNewer(null);
    await click('Updates');
    await click('Check now');
    expect(document.body.textContent).toContain('Up to date');
    expect(document.body.textContent).not.toContain('Install and restart');
  });
  it('installs a newer version only when asked', async () => {
    setNewer('0.2.0');
    await click('Updates');
    await click('Check now');
    expect(document.body.textContent).toContain('Version 0.2.0 is available');
    expect(calls.some(c => c.cmd === 'install_update')).toBe(false);
    await click('Install and restart');
    expect(calls.some(c => c.cmd === 'install_update')).toBe(true);
  });
});

describe('opening a page from the menu bar', () => {
  const title = () => document.querySelector('.pane h2')!.textContent;
  it('starts on the page it was asked for', async () => {
    const start = await api.start();
    act(() => root.render(<SettingsWindow key="new" start={start} at="About" />));
    expect(title()).toBe('About');
  });
  it('switches an open window, and ignores a page that does not exist', async () => {
    await act(() => emit('settings-page', 'About'));
    await settle();
    expect(title()).toBe('About');
    await act(() => emit('settings-page', 'Nope'));
    await settle();
    expect(title()).toBe('About');
  });
});
