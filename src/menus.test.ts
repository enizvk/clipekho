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
    expect(names({ kind: 'file' })).toContain('Show in Finder');
    expect(names({ kind: 'file' })).not.toContain('Save to file…');
    expect(names({ kind: 'image' })).not.toContain('Edit text…');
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
