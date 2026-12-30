import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { api } from './api';
import { emit } from '@tauri-apps/api/event';
import { calls, defaults, install, setCanPaste, setDoomed, setImport, setNewer } from './dev/mock';
import { SettingsWindow } from './Settings';

let root: Root;
const settle = () =>
  act(async () => {
    await new Promise(r => setTimeout(r));
  });
const click = async (text: string) => {
  act(() => {
    [...document.querySelectorAll('button')].find(b => b.textContent === text)!.click();
  });
  await settle();
};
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
    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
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
    await act(async () => {
      await emit('settings-page', 'check');
    });
    await settle();
    expect(document.body.textContent).toContain('Up to date');
    expect(checks()).toBe(1);
  });
});

describe('settings import', () => {
  it('asks before it replaces anything and says how many clips would go', async () => {
    setImport({ settings: { ...defaults, dense: false }, deletes: 3, weaker: ['Private clips: saved'] });
    await click('Import…');
    expect(saved()).toHaveLength(0);
    expect(document.body.textContent).toContain('3 clips');
    expect(document.body.textContent).toContain('privacy weaker. Private clips: saved.');
    await click('Replace and delete');
    expect((saved()[0]!.args.settings as typeof defaults).dense).toBe(false);
  });
  it('changes nothing after Cancel, or when no file was chosen', async () => {
    setImport({ settings: defaults, deletes: 0, weaker: [] });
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
    act(() => {
      title.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, cancelable: true, button: 0 }));
    });
    expect(calls.some(c => c.cmd === 'drag')).toBe(true);
  });
});

describe('maximum clips', () => {
  it('lists up to 5,000 and shows a bigger limit as custom', async () => {
    await act(async () => {
      await api.setSettings({ ...defaults, max: 25_000 });
    });
    await click('History');
    const pick = document.querySelector<HTMLSelectElement>('select[aria-label="Maximum clips"]')!;
    expect([...pick.options].map(o => o.value)).toEqual(['100', '250', '500', '1000', '2500', '5000', 'custom']);
    expect(pick.value).toBe('custom');
    expect(document.querySelector<HTMLInputElement>('input[type="number"]')!.value).toBe('25000');
  });
});

describe('about page', () => {
  it('shows the version, with no author, license or donation rows', async () => {
    await click('About');
    for (const t of ['never sends your clips anywhere', 'Version 1.0.0'])
      expect(document.body.textContent).toContain(t);
    for (const t of ['Author', 'Eniz', 'Open source', 'GPL', 'Support the project', 'Sponsor'])
      expect(document.body.textContent).not.toContain(t);
  });
  it('has a GitHub icon row in the card that opens the repository by name', async () => {
    await click('About');
    const git = document.querySelector<HTMLButtonElement>('button[aria-label="GitHub"]')!;
    expect(git.textContent).toBe('');
    expect(git.closest('.group .row')!.querySelector('b')!.textContent).toBe('GitHub');
    expect(git.querySelector('use')!.getAttribute('href')).toBe('#i-github');
    await act(async () => git.click());
    expect(calls.filter(c => c.cmd === 'open_page').map(c => c.args.page)).toEqual(['repo']);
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

describe('deleting passwords', () => {
  const pick = () => document.querySelector<HTMLSelectElement>('select[aria-label="Secrets"]')!;
  const choose = async (v: string) => {
    act(() => {
      pick().value = v;
      pick().dispatchEvent(new Event('change', { bubbles: true }));
    });
    await settle();
  };
  const last = () => saved().at(-1)!.args.settings as typeof defaults;
  const field = () => document.querySelector<HTMLInputElement>('input[aria-label="Minutes"]')!;
  const type = (v: string) =>
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(field(), v);
      field().dispatchEvent(new Event('input', { bubbles: true }));
    });

  it('offers short times and a custom one', async () => {
    await click('Privacy');
    expect([...pick().options].map(o => o.value)).toEqual([
      'one',
      'two',
      'three',
      'five',
      'minutes',
      'hour',
      'custom',
      'never',
    ]);
  });
  it('starts custom at the current time and saves only when you leave the field', async () => {
    await click('Privacy');
    await choose('custom');
    expect([last().secrets, last().secretsMinutes, field().value]).toEqual(['custom', 10, '10']);
    const before = saved().length;
    type('3');
    type('30');
    expect(saved()).toHaveLength(before);
    act(() => {
      field().dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
    });
    await settle();
    expect(last().secretsMinutes).toBe(30);
  });
});

describe('exclusions', () => {
  it('opens on the general rules, listed first', async () => {
    await click('Exclusions');
    const tabs = [...document.querySelectorAll('.seg [role="tab"]')];
    expect(tabs[0]!.textContent).toBe('General rules');
    expect(tabs[0]!.getAttribute('aria-selected')).toBe('true');
    expect(document.body.textContent).toContain('Temporary clips');
  });
});

describe('more secret formats', () => {
  const pick = () => document.querySelector<HTMLSelectElement>('select[aria-label="Authorization header"]')!;
  it('are off, apart from keys and cards, until you choose mask or do not save', async () => {
    await click('Privacy');
    const all = [...document.querySelectorAll<HTMLSelectElement>('.formats select')];
    expect(all.length).toBeGreaterThan(10);
    expect(all.filter(s => s.value === 'mask').map(s => s.getAttribute('aria-label'))).toEqual([
      'Card number',
      'API key or token',
      'Private key',
    ]);
    expect(all.filter(s => s.value === 'off').length).toBe(all.length - 3);
    expect([...pick().options].map(o => o.textContent)).toEqual(['Off', 'Mask', "Don't save"]);
    act(() => {
      pick().value = 'skip';
      pick().dispatchEvent(new Event('change', { bubbles: true }));
    });
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).formats).toEqual({ auth_header: 'skip' });
  });
});

describe('settings tabs', () => {
  it('lists General first and opens on it', async () => {
    const start = await api.start();
    act(() => root.render(<SettingsWindow key="fresh" start={start} />));
    await settle();
    expect(document.querySelector('nav [role="tab"]')!.textContent).toBe('General');
    expect(document.querySelector('h2')!.textContent).toBe('General');
  });
});

describe('privacy changes that would delete clips', () => {
  const pick = () => document.querySelector<HTMLSelectElement>('select[aria-label="Authorization header"]')!;
  const choose = async () => {
    act(() => {
      pick().value = 'skip';
      pick().dispatchEvent(new Event('change', { bubbles: true }));
    });
    await settle();
  };
  it('asks first, and Cancel changes nothing', async () => {
    setDoomed(2);
    await click('Privacy');
    await choose();
    expect(document.body.textContent).toContain('2 clips will be deleted');
    await click('Cancel');
    expect([saved().length, pick().value]).toEqual([0, 'off']);
  });
  it('applies after you confirm', async () => {
    setDoomed(1);
    await click('Privacy');
    await choose();
    await click('Apply and delete');
    expect((saved()[0]!.args.settings as typeof defaults).formats).toEqual({ auth_header: 'skip' });
  });
});

describe('privacy examples', () => {
  it('shows a full example for every option, with the secret part marked', async () => {
    await click('Privacy');
    const samples = [...document.querySelectorAll('code.sample')];
    expect(samples.length).toBeGreaterThan(14);
    expect(samples.every(c => c.querySelector('mark')?.textContent)).toBe(true);
    expect(document.body.textContent).toContain('Authorization: Bearer ');
  });
});

describe('privacy groups', () => {
  it('lists every option under its type, with keys and cards masked to start with', async () => {
    await click('Privacy');
    expect([...document.querySelectorAll('.formats h3')].map(h => h.textContent)).toEqual([
      'Cards',
      'Passwords',
      'Keys and tokens',
      'Web requests',
    ]);
    const value = (name: string) => document.querySelector<HTMLSelectElement>(`select[aria-label="${name}"]`)?.value;
    expect([value('API key or token'), value('Private key'), value('Card number'), value('Cookie')]).toEqual([
      'mask',
      'mask',
      'mask',
      'off',
    ]);
  });
});

describe('screen sharing', () => {
  it('is on, and can be turned off', async () => {
    await click('Privacy');
    const box = document.querySelector<HTMLElement>('[aria-label="Hide during screen sharing"]')!;
    act(() => box.click());
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).hideFromCapture).toBe(false);
  });
});

describe('troubleshooting log', () => {
  const box = () => document.querySelector<HTMLInputElement>('[aria-label="Keep a log"]')!;
  it('is off, and the file can be saved or deleted once it exists', async () => {
    await click('General');
    expect(box().checked).toBe(false);
    expect(document.body.textContent).not.toContain('Log file');
    act(() => box().click());
    await settle();
    expect(box().checked).toBe(true);
    await click('Save a copy…');
    expect(calls.some(c => c.cmd === 'log_save')).toBe(true);
    await click('Delete');
    expect(document.body.textContent).not.toContain('Log file');
    expect(box().checked).toBe(true);
  });
});

describe('font', () => {
  it('offers the installed fonts and saves the chosen one', async () => {
    await click('Appearance');
    const pick = document.querySelector<HTMLSelectElement>('select[aria-label="Font"]')!;
    expect([...pick.options].map(o => o.text)).toEqual(['System font', 'Arial', 'Avenir Next', 'Georgia', 'Menlo']);
    act(() => {
      pick.value = 'Georgia';
      pick.dispatchEvent(new Event('change', { bubbles: true }));
    });
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).font).toBe('Georgia');
  });
});

describe('frosted glass', () => {
  const slider = () => document.querySelector<HTMLInputElement>('[aria-label="Opacity"]');
  it('has an opacity slider only while it is on', async () => {
    await click('Appearance');
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(slider(), '80');
      slider()!.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).opacity).toBe(80);
    act(() => document.querySelector<HTMLElement>('[aria-label="Frosted glass"]')!.click());
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).frosted).toBe(false);
    expect(slider()).toBeNull();
  });
});

describe('frosted glass on a system without transparency', () => {
  it('says why the panel stays solid', async () => {
    const start = await api.start();
    await click('Appearance');
    expect(document.body.textContent).not.toContain('Reduce transparency');
    act(() => root.render(<SettingsWindow key="solid" start={{ ...start, noGlass: true }} />));
    await click('Appearance');
    expect(document.body.textContent).toContain('Reduce transparency');
  });
});

describe('transparency on Windows', () => {
  const slider = () => document.querySelector<HTMLInputElement>('[aria-label="Opacity"]')!;
  const open = async (opacity: number) => {
    const start = await api.start();
    const windows = { ...start, os: 'windows' as const, settings: { ...start.settings, opacity } };
    act(() => root.render(<SettingsWindow key={`windows${opacity}`} start={windows} />));
    await click('Appearance');
  };
  it('has no blur to promise', async () => {
    await open(80);
    expect(document.querySelector('[aria-label="Transparency"]')).not.toBeNull();
    expect(document.body.textContent).not.toMatch(/frosted|blurred|see-through/i);
  });
  it('shows 70 to 100% opacity as 0 to 100%', async () => {
    for (const [opacity, shown] of [
      [70, '0%'],
      [80, '33%'],
      [100, '100%'],
      [50, '0%'],
    ] as const) {
      await open(opacity);
      expect(slider().parentElement!.textContent).toBe(shown);
    }
    expect([slider().min, slider().max]).toEqual(['70', '100']);
  });
});

describe('typo search', () => {
  it('can be turned off', async () => {
    await click('General');
    act(() => document.querySelector<HTMLElement>('[aria-label="Forgive typos in search"]')!.click());
    await settle();
    expect((saved().at(-1)!.args.settings as typeof defaults).fuzzy).toBe(false);
  });
});

describe('groups on each page', () => {
  it.each([
    ['General', ['Opening and search', 'Pasting', 'Clipboard and startup', 'Settings file', 'Troubleshooting']],
    ['Appearance', ['Theme and size', 'Panel', 'Clips', 'Pinned clips']],
    ['Shortcuts', ['Open and reset', 'From any app', 'While the panel is open', 'Hold a key']],
    ['History', ['Limits', 'Clear history']],
    ['Exclusions', ['Marked by apps', 'Text and size']],
    ['Privacy', ['Security', 'Hidden clips', 'Cards', 'Passwords', 'Keys and tokens', 'Web requests']],
    ['Updates', []],
    ['About', []],
  ])('%s', async (page, titles) => {
    await click(page);
    const heads = [...document.querySelectorAll('.pane h3')];
    expect(heads.map(h => h.textContent)).toEqual(titles);
    expect(heads.every(h => h.querySelector('svg'))).toBe(true);
    expect([...document.querySelectorAll('.pane .row')].every(r => r.closest('.group') || r.closest('.end'))).toBe(
      true,
    );
  });
});

describe('private clips', () => {
  it('is a privacy option, not an exclusion rule', async () => {
    await click('Exclusions');
    expect(document.querySelector('[aria-label="Private clips"]')).toBeNull();
    await click('Privacy');
    const box = document.querySelector<HTMLInputElement>(
      'section[aria-label="Hidden clips"] [aria-label="Private clips"]',
    )!;
    const before = box.checked;
    act(() => box.click());
    await settle();
    const other = (saved().at(-1)!.args.settings as typeof defaults).exclusions.other;
    expect(other).toEqual({ ...defaults.exclusions.other, concealed: !before });
  });
});
