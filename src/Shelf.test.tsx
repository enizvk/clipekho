import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { emit } from '@tauri-apps/api/event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { api } from './api';
import { calls, install, menu } from './dev/mock';
import { Shelf } from './Shelf';

let root: Root;
const settle = (ms = 0) =>
  act(async () => {
    await new Promise(r => setTimeout(r, ms));
  });
const box = () => document.querySelector<HTMLInputElement>('.search input')!;
const picked = () => document.querySelector('[aria-selected="true"][role="option"]')?.textContent ?? '';
const last = (cmd: string) => calls.filter(c => c.cmd === cmd).at(-1)?.args;
const press = async (key: string, code: string, o: KeyboardEventInit = {}) => {
  act(() => {
    box().dispatchEvent(new KeyboardEvent('keydown', { key, code, bubbles: true, cancelable: true, ...o }));
  });
  await settle();
};
const type = async (v: string) => {
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(box(), v);
    box().dispatchEvent(new Event('input', { bubbles: true }));
  });
  await settle();
};

beforeEach(async () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  globalThis.ResizeObserver = class {
    observe() {}
    disconnect() {}
    unobserve() {}
  };
  Element.prototype.scrollTo = () => {};
  Element.prototype.scrollIntoView = () => {};
  install();
  document.body.innerHTML = '<div id="root"></div>';
  root = createRoot(document.getElementById('root')!);
  const start = await api.start();
  act(() => root.render(<Shelf start={start} />));
  await settle();
});
afterEach(() => act(() => root.unmount()));

describe('shortcut hints', () => {
  it('never cover the search field', () => {
    expect(document.querySelector('.find .hints')).toBeNull();
    expect(document.querySelector('.shelf > .hints')).not.toBeNull();
  });
});

describe('shelf', () => {
  it('starts on the newest clip, not on a pinned one, with search focused', () => {
    expect(document.activeElement).toBe(box());
    expect(picked()).toContain('Ship it');
  });
  it('pastes with Enter, and Shift flips the format', async () => {
    await press('Enter', 'Enter');
    expect(last('paste_clip')).toEqual({ id: 1, plain: false });
    await press('Enter', 'Enter', { shiftKey: true });
    expect(last('paste_clip')).toEqual({ id: 1, plain: true });
  });
  it('pastes by number in the order shown', async () => {
    await press('1', 'Digit1', { metaKey: true });
    expect(last('paste_clip')).toMatchObject({ id: 9 });
  });
  it('searches while typing and Escape clears before it closes', async () => {
    await type('roadmap');
    expect(picked()).toContain('Q1 roadmap');
    await press('Escape', 'Escape');
    expect(box().value).toBe('');
    expect(last('hide')).toBeUndefined();
    await press('Escape', 'Escape');
    expect(last('hide')).toBeDefined();
  });
  it('deletes from the menu, selects the next clip and can undo', async () => {
    await act(async () => {
      await emit('menu', 'del');
    });
    await settle(260);
    expect(picked()).toContain('tauri');
    expect(document.querySelector('.hints')!.textContent).toContain('Clip deleted');
    await press('z', 'KeyZ', { metaKey: true });
    await settle();
    expect(document.querySelector('#root')!.textContent).toContain('Ship it');
  });
  it('opens the clip menu with a right-click on that clip', async () => {
    const item = [...document.querySelectorAll('.item')].find(e => e.textContent!.includes('Q1 roadmap'))!;
    act(() => {
      item.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    });
    await settle();
    expect(menu.map(i => i.text)).toContain('Reveal in Finder');
    await act(async () => {
      await emit('menu', 'reveal');
    });
    expect(last('reveal')).toEqual({ id: 7 });
    expect(menu.map(i => i.text)).toContain('Open with');
    await act(async () => {
      await emit('menu', 'with:C:\\Apps\\Code.exe');
    });
    expect(last('open_with')).toEqual({ id: 7, with: 'C:\\Apps\\Code.exe' });
  });
  it('excludes the app of a clip from the menu', async () => {
    await act(async () => {
      await emit('menu', 'exclude');
    });
    expect(
      (last('set_settings')!.settings as { exclusions: { apps: { name: string }[] } }).exclusions.apps.at(-1)!.name,
    ).toBe('Slack');
  });
  it('never puts a secret on screen until it is asked for', () =>
    expect(document.body.textContent).not.toContain('AKIA'));
  it('renders only part of a long history', () => expect(document.querySelectorAll('.item').length).toBeLessThan(60));
  it('switches lists with the arrows and resets with the shortcut', async () => {
    await press('ArrowRight', 'ArrowRight');
    expect(picked()).toContain('export function');
    await press('r', 'KeyR', { metaKey: true });
    expect(picked()).toContain('Ship it');
  });
  it('keeps the view when it opens without new clips', async () => {
    await type('roadmap');
    await act(async () => {
      await emit('open', { reset: false, accent: null });
    });
    expect(box().value).toBe('roadmap');
    await act(async () => {
      await emit('open', { reset: true, accent: null });
    });
    await settle();
    expect(box().value).toBe('');
  });
  it('hides the History tab when there are no lists', async () => {
    expect(document.querySelector('[role="tablist"]')).not.toBeNull();
    await act(async () => {
      await api.removeList(1);
      await api.removeList(2);
    });
    await settle();
    expect(document.querySelector('[role="tablist"]')).toBeNull();
  });
  it('previews the content of a copied text file with its folder', async () => {
    await type('readme');
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, preview: true });
    });
    await settle();
    const pane = document.querySelector('.preview')!.textContent;
    expect(pane).toContain('# Hello');
    expect(pane).toContain('/Users/me/docs');
  });
  it('previews a copied image file', async () => {
    await type('beach');
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, preview: true });
    });
    await settle();
    expect(document.querySelector('.preview img')?.getAttribute('src')).toContain('/file/12');
  });
  it('shows file and app icons only when they are switched on', async () => {
    await type('program');
    expect(document.querySelector('.item .badge')?.textContent).toBe('C#');
    expect(document.querySelector('.item .app')).not.toBeNull();
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, fileIcons: false, appIcons: false });
    });
    expect(document.querySelector('.item .badge')).toBeNull();
    expect(document.querySelector('.item .app')).toBeNull();
  });
  it('resizes from every side in list style, and only sideways with cards', async () => {
    const edges = () => [...document.querySelectorAll('.grip')].map(g => (g as HTMLElement).dataset.edge);
    expect(edges()).toHaveLength(8);
    const grip = document.querySelector<HTMLElement>('.grip[data-edge="e"]')!;
    grip.setPointerCapture = () => {};
    const fire = (t: string) =>
      act(() => {
        grip.dispatchEvent(new MouseEvent(t, { bubbles: true, cancelable: true, button: 0 }));
      });
    fire('pointerdown');
    fire('pointermove');
    await settle(40);
    fire('pointerup');
    expect(calls.filter(c => c.cmd === 'resize').map(c => c.args)).toEqual([
      { phase: 'start', edge: 'e' },
      { phase: 'move', edge: 'e' },
      { phase: 'end', edge: 'e' },
    ]);
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, style: 'cards' });
    });
    expect(edges()).toEqual(['e', 'w']);
  });
  it('keeps the preview content while the pane slides shut', async () => {
    const pane = () => document.querySelector('.preview')!.textContent;
    await press(' ', 'Space');
    expect(pane()).toContain('Ship it');
    await press(' ', 'Space');
    expect(pane()).toContain('Ship it');
    await settle(320);
    expect(pane()).toBe('');
  });
});

describe('app names', () => {
  const small = () => document.querySelector('.item .what small')?.textContent;
  it('shows the app name under a clip only when switched on', async () => {
    await type('Ship it');
    expect(small()).toBeUndefined();
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, appNames: true });
    });
    expect(small()).toBe('Slack');
  });
  it('keeps the type of a hidden clip, without the app name', async () => {
    await type('AWS');
    expect(small()).toContain('AWS access key');
    expect(small()).not.toContain('Terminal');
  });
});

describe('font size', () => {
  const look = () => {
    const x = document.querySelector<HTMLElement>('.shelf')!.style;
    return [x.getPropertyValue('--more'), x.getPropertyValue('--row')];
  };
  it('grows the text, and the rows only when the text needs it', async () => {
    expect(look()).toEqual(['2px', '38px']);
    const set = async (p: object) =>
      act(async () => {
        await api.setSettings({ ...(await api.start()).settings, ...p });
      });
    await set({ appNames: true });
    expect(look()).toEqual(['2px', '46px']);
    await set({ fontSize: 18 });
    expect(look()).toEqual(['5px', '54px']);
    await set({ dense: true });
    expect(look()).toEqual(['5px', '32px']);
  });
});

describe('frosted glass', () => {
  it('uses the chosen font, and falls back to the system one', async () => {
    const font = () => document.querySelector<HTMLElement>('.shelf')!.style.getPropertyValue('--font');
    const set = async (p: object) =>
      act(async () => {
        await api.setSettings({ ...(await api.start()).settings, ...p });
      });
    expect(font()).toBe('');
    await set({ font: 'Avenir Next' });
    expect(font()).toBe('"Avenir Next", system-ui, sans-serif');
  });
  it('uses the chosen opacity, and is solid when off', async () => {
    const opacity = () => document.querySelector<HTMLElement>('.shelf')!.style.getPropertyValue('--opacity');
    const set = async (p: object) =>
      act(async () => {
        await api.setSettings({ ...(await api.start()).settings, ...p });
      });
    expect(opacity()).toBe('50%');
    await set({ opacity: 80 });
    expect(opacity()).toBe('80%');
    await set({ frosted: false });
    expect(opacity()).toBe('100%');
  });
  it('is never more see-through than 70% on Windows', async () => {
    const start = await api.start();
    act(() => root.render(<Shelf key="windows" start={{ ...start, os: 'windows' }} />));
    await settle();
    expect(document.querySelector<HTMLElement>('.shelf')!.style.getPropertyValue('--opacity')).toBe('70%');
  });
});

describe('motion', () => {
  const moved: string[] = [];
  beforeEach(() => {
    moved.length = 0;
    Element.prototype.animate = function (this: HTMLElement) {
      moved.push(this.dataset.id!);
      return { cancel() {} } as Animation;
    };
    // Every row is 40 px high, in page order
    Element.prototype.getBoundingClientRect = function (this: HTMLElement) {
      const n = [...document.querySelectorAll('[data-id]')].indexOf(this);
      return n < 0 ? new DOMRect(0, 0, 500, 4000) : new DOMRect(0, n * 40, 500, 40);
    };
  });
  afterEach(() => {
    delete (Element.prototype as Partial<Element>).animate;
  });

  it('moves only the clips whose place changed after a search', async () => {
    const before = document.querySelectorAll('[data-id]').length;
    await type('roadmap');
    const left = [...document.querySelectorAll<HTMLElement>('[data-id]')].map(e => e.dataset.id);
    expect(left.length).toBeLessThan(before);
    expect(moved).toEqual(left);
    moved.length = 0;
    await type('roadma');
    expect(moved).toEqual([]);
  });
  it('stays still when the OS asks for less motion', async () => {
    globalThis.matchMedia = (() => ({ matches: true })) as unknown as typeof matchMedia;
    await type('roadmap');
    expect(moved).toEqual([]);
    delete (globalThis as { matchMedia?: unknown }).matchMedia;
  });
});

describe('hidden clips', () => {
  const item = () => [...document.querySelectorAll('.item')].find(e => e.textContent!.includes('AWS access key'))!;
  const shown = () => item().querySelector('.masked')?.textContent;
  const icon = () => item().querySelector('.peek use')?.getAttribute('href');
  it('show dots under an orange lock, and can be revealed on the item until the panel loses focus', async () => {
    expect(shown()).toBe('••••••••••••');
    expect(item().querySelector('.thumb')!.classList.contains('locked')).toBe(true);
    act(() => item().querySelector<HTMLButtonElement>('button[aria-label="Reveal"]')!.click());
    await settle();
    expect([shown(), icon()]).toEqual(['AKIAIOSFODNN7EXAMPLE', '#i-eye-off']);
    act(() => item().querySelector<HTMLButtonElement>('button[aria-label="Hide"]')!.click());
    expect([shown(), icon()]).toEqual(['••••••••••••', '#i-eye']);
    act(() => item().querySelector<HTMLButtonElement>('button[aria-label="Reveal"]')!.click());
    await settle();
    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(shown()).toBe('••••••••••••');
  });
});

describe('the size of a clip', () => {
  it('is shown in the preview, but not for a hidden one', async () => {
    await act(async () => {
      await api.setSettings({ ...(await api.start()).settings, preview: true });
    });
    await settle();
    const pick = async (t: string) => {
      const e = [...document.querySelectorAll<HTMLElement>('.item')].find(e => e.textContent!.includes(t))!;
      act(() => e.click());
      await settle();
      return document.querySelector('.preview .foot .name')!.textContent!;
    };
    expect(await pick('Ship it on Thursday')).toMatch(/\d+ (B|bytes|KB)/);
    expect(await pick('AWS access key')).not.toMatch(/\d/);
  });
});

describe('links', () => {
  it('have their own icon color, and plain text does not', () => {
    const thumb = (t: string) =>
      [...document.querySelectorAll('.item')].find(e => e.textContent!.includes(t))!.querySelector('.thumb')!;
    expect(thumb('v2.tauri.app').classList.contains('link')).toBe(true);
    expect(thumb('Ship it on Thursday').classList.contains('link')).toBe(false);
  });
});

describe('hidden values', () => {
  const item = () =>
    [...document.querySelectorAll('.item')].find(e => e.textContent!.includes('Authorization header'))!;
  it('dot only the value, and show it in place', async () => {
    expect(item().querySelector('.what div')!.textContent).toBe('Authorization: Bearer ••••••••');
    expect([...item().querySelectorAll('.veil')].map(e => e.textContent)).toEqual(['••••••••']);
    act(() => item().querySelector<HTMLButtonElement>('button[aria-label="Reveal"]')!.click());
    await settle();
    expect(item().querySelector('.what div')!.textContent).toBe('Authorization: Bearer abc123def456');
    expect(item().querySelector('.veil')).toBeNull();
  });
  it('show and hide with a shortcut, in the preview when it is open', async () => {
    const set = async (p: object) =>
      act(async () => {
        await api.setSettings({ ...(await api.start()).settings, ...p });
      });
    const press = async () => {
      act(() => {
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'e', code: 'KeyE', metaKey: true, cancelable: true }));
      });
      await settle();
    };
    const pane = () => document.querySelector('.preview .dots')?.textContent;
    await set({ keys: { peek: 'mod+e' } });
    await press();
    expect(document.body.textContent).not.toContain('abc123def456');
    act(() => item().dispatchEvent(new MouseEvent('click', { bubbles: true })));
    await press();
    expect(item().querySelector('.what div')!.textContent).toBe('Authorization: Bearer abc123def456');
    await press();
    expect(item().querySelector('.veil')).not.toBeNull();
    await set({ keys: { peek: 'mod+e' }, preview: true });
    await settle();
    await press();
    expect(pane()).toBe('Authorization: Bearer abc123def456');
    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(pane()).toBe('Authorization: Bearer ••••••••');
  });
});

describe('safe paste and image search', () => {
  const item = (t: string) => [...document.querySelectorAll('.item')].find(e => e.textContent!.includes(t))!;
  it('lets you check the safe text in the preview, then paste it', async () => {
    act(() => item('AWS access key').dispatchEvent(new MouseEvent('click', { bubbles: true })));
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Show preview"]')!.click());
    await settle();
    const view = (n: string) =>
      [...document.querySelectorAll<HTMLButtonElement>('.preview .views button')].find(b => b.textContent === n)!;
    expect(view('Original').getAttribute('aria-pressed')).toBe('true');
    act(() => view('Safe').click());
    expect(document.querySelector('.preview mark')!.textContent).toBe('[API KEY]');
    expect(document.querySelector('.preview')!.textContent).toContain('Check before you share');
    await act(async () => {
      await emit('menu', 'safe');
    });
    expect(last('paste_safe')).toEqual({ id: 6 });
  });
  it('shows the matching words under an image and copies its text', async () => {
    await type('invoice');
    expect(item('Image 2400').querySelector('small mark')!.textContent).toBe('Invoice');
    await act(async () => {
      await emit('menu', 'imagetext');
    });
    expect(last('copy_image_text')).toBeDefined();
  });
  it('shows only the start of a long text, and opens the rest in an editor', async () => {
    act(() => item('line 1: sample').dispatchEvent(new MouseEvent('click', { bubbles: true })));
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Show preview"]')!.click());
    await settle();
    const preview = document.querySelector('.preview')!;
    expect(preview.textContent).toContain('First 100 of 2,850,481 lines');
    expect(preview.textContent).toContain('line 100: sample');
    expect(preview.textContent).not.toContain('line 101: sample');
    act(() => preview.querySelector<HTMLButtonElement>('.head button')!.click());
    expect(last('open_editor')).toEqual({ id: 14 });
  });
  it('marks the typed words in a clip', async () => {
    await type('SHIP');
    expect(item('Ship it').querySelector('mark')!.textContent).toBe('Ship');
  });
});
