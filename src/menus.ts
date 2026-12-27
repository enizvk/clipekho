import type { Kind, List, MenuItem, Os, Row, Settings } from './api';
import { accelerator } from './keys';

export const KINDS: [Kind, string][] = [['text', 'Text'], ['link', 'Links'], ['image', 'Images'], ['color', 'Colors'], ['file', 'Files']];
const line: MenuItem = {};

/** The right-click menu. Items that make no sense for this clip are left out. */
export function clipMenu(c: Row, s: Settings, lists: List[], target: string | null, os: Os): MenuItem[] {
  const key = (a: string) => accelerator(s.keys[a]);
  const text = c.kind !== 'image' && c.kind !== 'file';
  const as = (verb: string) => [{ id: `${verb}:original`, text: 'Original text' }, { id: `${verb}:plain`, text: 'Plain text' }];
  const items: (MenuItem | false)[] = [
    { id: 'paste', text: target && s.direct ? `Paste to "${target}"` : 'Paste', key: 'Enter' },
    c.rich && { text: 'Paste as', items: as('paste') },
    { id: 'copy', text: 'Copy', key: 'CmdOrCtrl+C' },
    c.rich && { text: 'Copy as', items: as('copy') },
    c.kind === 'link' && !c.secret && { id: 'open', text: 'Open link' },
    c.kind === 'file' && { id: 'reveal', text: os === 'mac' ? 'Show in Finder' : 'Show in Explorer' },
    line,
    { id: 'title', text: c.title ? 'Change title…' : 'Add title…', key: key('title') },
    // A secret stays off the screen and off the disk
    text && !c.secret && { id: 'edit', text: 'Edit text…', key: key('edit') },
    c.kind !== 'file' && !c.secret && { id: 'save', text: 'Save to file…', key: key('save') },
    { id: 'pin', text: 'Pin', checked: c.pinned, key: key('pin') },
    { text: 'Add to list', items: [...lists.map(l => ({ id: `list:${l.id}`, text: l.name, checked: c.list === l.id })), ...(lists.length ? [line] : []), { id: 'newlist', text: 'New list…' }] },
    !!c.appId && !s.exclusions.apps.some(a => a.on && a.id === c.appId) && { id: 'exclude', text: `Never save from ${c.app}` },
    line,
    { id: 'preview', text: 'Preview', key: 'Space' },
    line,
    { id: 'del', text: 'Delete', key: key('del') },
  ];
  return items.filter(i => i !== false);
}

export const filterMenu = (kind: Kind | null): MenuItem[] =>
  [{ id: 'kind:', text: 'All types', checked: !kind }, line, ...KINDS.map(([k, n]) => ({ id: `kind:${k}`, text: n, checked: k === kind }))];

export function optionsMenu(s: Settings): MenuItem[] {
  const key = (a: string) => accelerator(s.keys[a]);
  return [
    { id: 'style:cards', text: 'Cards', checked: s.style === 'cards' }, { id: 'style:list', text: 'List', checked: s.style === 'list' }, line,
    { id: 'dense', text: 'Condensed', checked: s.dense, key: key('dense') }, line,
    { id: 'ontop', text: 'Keep on top', checked: s.onTop, key: key('ontop') }, { id: 'pause', text: 'Pause capture', checked: s.paused, key: key('pause') }, line,
    { id: 'clear', text: 'Clear history…', key: key('clear') }, { id: 'settings', text: 'Settings…', key: key('settings') },
  ];
}
