import { describe, expect, it } from 'vitest';
import type { MenuItem, Openers, Row, Settings } from './api';
import { clipMenu } from './menus';

const pictures = import.meta.glob('../src-tauri/icons/menu/*.png');
const s = {
  keys: { pin: 'mod+p' },
  direct: true,
  pasteAs: 'original',
  formatKey: 'shift',
  exclusions: { apps: [] },
} as unknown as Settings;
const row = (r: Partial<Row>) =>
  ({
    id: 1,
    kind: 'text',
    pinned: false,
    list: null,
    rich: false,
    title: null,
    secret: null,
    app: 'Notes',
    appId: 'com.notes',
    ...r,
  }) as Row;
const names = (r: Partial<Row>, set = s) =>
  clipMenu(row(r), set, [{ id: 3, name: 'Work', color: '#fff' }], 'mac').map(i => i.text);
const flat = (i: MenuItem[]): MenuItem[] => i.flatMap(x => [x, ...flat(x.items ?? [])]);

describe('clip menu', () => {
  it('offers the other format in one click, only for formatted text', () => {
    expect(names({}).filter(n => /plain|formatting/.test(n ?? ''))).toEqual([]);
    expect(names({ rich: true }).filter(n => /plain|formatting/.test(n ?? ''))).toEqual([
      'Paste as plain text',
      'Copy as plain text',
    ]);
    expect(names({ rich: true }, { ...s, pasteAs: 'plain' }).filter(n => /plain|formatting/.test(n ?? ''))).toEqual([
      'Paste with formatting',
      'Copy with formatting',
    ]);
    expect(clipMenu(row({ rich: true }), s, [], 'mac').find(i => i.id === 'paste:plain')?.key).toBe('Shift+Enter');
  });
  it('groups what belongs together, without empty groups', () => {
    const groups = (r: Partial<Row>) =>
      names(r)
        .map(n => n ?? '|')
        .join(', ')
        .split(', |, ')
        .map(g => g.split(', '));
    expect(groups({ rich: true })).toEqual([
      ['Paste', 'Paste as plain text'],
      ['Copy', 'Copy as plain text'],
      ['Edit text…', 'Save to file…'],
      ['Pin', 'Add to list', 'Add title…'],
      ['Never save from Notes', 'Delete'],
    ]);
    expect(groups({ secret: 'API key' })).toEqual([
      ['Paste'],
      ['Copy'],
      ['Pin', 'Add to list', 'Add title…'],
      ['Never save from Notes', 'Delete'],
    ]);
  });
  it('fits the kind of clip', () => {
    expect(names({ kind: 'link' })).toContain('Open link');
    expect(names({ kind: 'link' })).not.toContain('Preview');
    expect(names({ kind: 'file' })).toContain('Reveal in Finder');
    expect(names({ kind: 'file' })).not.toContain('Save to file…');
    expect(names({ kind: 'image' })).toContain('Save to file…');
    expect(names({ kind: 'text' })).toContain('Save to file…');
    expect(names({ kind: 'image' })).not.toContain('Edit text…');
  });
  it('lists the last used app first in one Open with menu', () => {
    const code = { path: '/Applications/Code.app', name: 'Code' },
      edit = { path: '/Applications/TextEdit.app', name: 'TextEdit' };
    const web = { path: '/Applications/Safari.app', name: 'Safari' };
    const open = (last: typeof code) =>
      clipMenu(row({ kind: 'file' }), s, [], 'mac', { last, default: code, others: [web, edit] }).filter(i =>
        i.text?.startsWith('Open with'),
      );
    expect(open(edit).map(i => i.text)).toEqual(['Open with']);
    expect(open(edit)[0]!.items?.map(i => i.text)).toEqual([
      'TextEdit',
      'Code (default)',
      undefined,
      'Safari',
      undefined,
      'Other…',
    ]);
    expect(open(code)[0]!.items?.map(i => i.text)).toEqual([
      'Code (default)',
      undefined,
      'Safari',
      'TextEdit',
      undefined,
      'Other…',
    ]);
    expect(names({ kind: 'file' })).not.toContain('Open with');
  });
  it('offers a safe paste when there is something to replace', () => {
    const texts = (r: Partial<Row>, safe: number) => clipMenu(row(r), s, [], 'mac', null, safe).map(i => i.text);
    expect(texts({}, 2)).toContain('Paste safely (2 hidden)');
    expect(texts({}, 0).some(t => t?.startsWith('Paste safely'))).toBe(false);
  });
  it('copies text only from an image that has some', () => {
    expect(names({ kind: 'image', hasText: true })).toContain('Copy text from image');
    expect(names({ kind: 'image', hasText: false })).not.toContain('Copy text from image');
  });
  it('never offers to show or save a secret', () => {
    const n = names({ secret: 'API key', kind: 'link' });
    for (const x of ['Edit text…', 'Save to file…', 'Open link']) expect(n).not.toContain(x);
  });
  it('has an icon on every item, and a picture for each icon', () => {
    const openers = { last: null, default: null, others: [] } as unknown as Openers;
    const all = (['text', 'link', 'image', 'file'] as const)
      .flatMap(kind =>
        clipMenu(
          row({ kind, rich: kind === 'text', hasText: kind === 'image' }),
          s,
          [],
          'mac',
          kind === 'file' ? openers : null,
          1,
        ),
      )
      .filter(i => i.text);
    expect(all.filter(i => !i.icon).map(i => i.text)).toEqual([]);
    expect([...new Set(all.map(i => i.icon))].filter(i => !(`../src-tauri/icons/menu/${i}.png` in pictures))).toEqual(
      [],
    );
  });
  it('says Unpin for a pinned clip', () => {
    expect(names({})).toContain('Pin');
    expect(names({ pinned: true })).toContain('Unpin');
    expect(names({ pinned: true })).not.toContain('Pin');
  });
  it('marks the current list and shows set shortcuts', () => {
    const all = flat(clipMenu(row({ list: 3 }), s, [{ id: 3, name: 'Work', color: '#fff' }], 'mac'));
    expect(all.find(i => i.id === 'list:3')?.checked).toBe(true);
    expect(all.find(i => i.id === 'pin')?.key).toBe('CmdOrCtrl+P');
    expect(all.find(i => i.id === 'del')?.key).toBeUndefined();
  });
  it('hides the exclusion once the app is excluded', () => {
    expect(names({})).toContain('Never save from Notes');
    expect(
      names({}, { ...s, exclusions: { apps: [{ id: 'com.notes', name: 'Notes', on: true }] } } as unknown as Settings),
    ).not.toContain('Never save from Notes');
  });
});
