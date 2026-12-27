import { describe, expect, it } from 'vitest';
import type { MenuItem, Row, Settings } from './api';
import { clipMenu } from './menus';

const s = { keys: { pin: 'mod+p' }, direct: true, exclusions: { apps: [] } } as unknown as Settings;
const row = (r: Partial<Row>) => ({ id: 1, kind: 'text', pinned: false, list: null, rich: false, title: null, secret: null, app: 'Notes', appId: 'com.notes', ...r }) as Row;
const names = (r: Partial<Row>, set = s) => clipMenu(row(r), set, [{ id: 3, name: 'Work', color: '#fff' }], 'Mail', 'mac').map(i => i.text);
const flat = (i: MenuItem[]): MenuItem[] => i.flatMap(x => [x, ...flat(x.items ?? [])]);

describe('clip menu', () => {
  it('names the app that gets the paste', () => {
    expect(names({})[0]).toBe('Paste to "Mail"');
    expect(names({}, { ...s, direct: false })[0]).toBe('Paste');
  });
  it('offers formats only for formatted text', () => {
    expect(names({})).not.toContain('Paste as');
    expect(names({ rich: true })).toEqual(expect.arrayContaining(['Paste as', 'Copy as']));
  });
  it('fits the kind of clip', () => {
    expect(names({ kind: 'link' })).toContain('Open link');
    expect(names({ kind: 'link' })).not.toContain('Preview');
    expect(names({ kind: 'file' })).toContain('Reveal in Finder');
    expect(names({ kind: 'file' })).not.toContain('Save to file…');
    expect(names({ kind: 'image' })).not.toContain('Edit text…');
  });
  it('lists the last used app first in one Open with menu', () => {
    const code = { path: '/Applications/Code.app', name: 'Code' }, edit = { path: '/Applications/TextEdit.app', name: 'TextEdit' };
    const web = { path: '/Applications/Safari.app', name: 'Safari' };
    const open = (last: typeof code) => clipMenu(row({ kind: 'file' }), s, [], null, 'mac', { last, default: code, others: [web, edit] }).filter(i => i.text?.startsWith('Open with'));
    expect(open(edit).map(i => i.text)).toEqual(['Open with']);
    expect(open(edit)[0]!.items?.map(i => i.text)).toEqual(['TextEdit', 'Code (default)', undefined, 'Safari', undefined, 'Other…']);
    expect(open(code)[0]!.items?.map(i => i.text)).toEqual(['Code (default)', undefined, 'Safari', 'TextEdit', undefined, 'Other…']);
    expect(names({ kind: 'file' })).not.toContain('Open with');
  });
  it('offers a safe paste when there is something to replace', () => {
    const texts = (r: Partial<Row>, safe: number) => clipMenu(row(r), s, [], null, 'mac', null, safe).map(i => i.text);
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
  it('marks the current list and shows set shortcuts', () => {
    const all = flat(clipMenu(row({ list: 3 }), s, [{ id: 3, name: 'Work', color: '#fff' }], null, 'mac'));
    expect(all.find(i => i.id === 'list:3')?.checked).toBe(true);
    expect(all.find(i => i.id === 'pin')?.key).toBe('CmdOrCtrl+P');
    expect(all.find(i => i.id === 'del')?.key).toBeUndefined();
  });
  it('hides the exclusion once the app is excluded', () => {
    expect(names({})).toContain('Never save from Notes');
    expect(names({}, { ...s, exclusions: { apps: [{ id: 'com.notes', name: 'Notes', on: true }] } } as unknown as Settings)).not.toContain('Never save from Notes');
  });
});
