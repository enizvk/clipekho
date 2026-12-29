import type { Kind, List, MenuItem, Opener, Openers, Os, Row, Settings } from './api';
import { accelerator } from './keys';

export const KINDS: [Kind, string][] = [
  ['text', 'Text'],
  ['link', 'Links'],
  ['image', 'Images'],
  ['color', 'Colors'],
  ['file', 'Files'],
];
const line: MenuItem = {};

/** The app used last for this file type comes first */
function openWith({ last, default: main, others }: Openers): MenuItem {
  const item = (o: Opener, note = '') => ({ id: `with:${o.path}`, text: o.name + note });
  const top = [...(last && last.path !== main?.path ? [item(last)] : []), ...(main ? [item(main, ' (default)')] : [])];
  const rest = others.filter(o => o.path !== last?.path).map(o => item(o));
  return {
    text: 'Open with',
    icon: 'open',
    items: [
      ...top,
      ...(top.length ? [line] : []),
      ...rest,
      ...(rest.length ? [line] : []),
      { id: 'with:other', text: 'Other…' },
    ],
  };
}

/** The right-click menu. Items that make no sense for this clip are left out. */
export function clipMenu(
  c: Row,
  s: Settings,
  lists: List[],
  os: Os,
  openers: Openers | null = null,
  safe = 0,
): MenuItem[] {
  const key = (a: string) => accelerator(s.keys[a]);
  const text = c.kind !== 'image' && c.kind !== 'file';
  // The normal paste follows the setting, so this is the way it doesn't go
  const [form, how] = s.pasteAs === 'plain' ? ['original', 'with formatting'] : ['plain', 'as plain text'];
  const groups: (MenuItem | false)[][] = [
    [
      { id: 'paste', text: 'Paste', icon: 'clip', key: 'Enter' },
      c.rich && { id: `paste:${form}`, text: `Paste ${how}`, icon: 'text', key: accelerator(`${s.formatKey}+enter`) },
      safe > 0 && { id: 'safe', text: `Paste safely (${safe} hidden)`, icon: 'lock', key: key('safe') },
    ],
    [
      { id: 'copy', text: 'Copy', icon: 'copy', key: 'CmdOrCtrl+C' },
      c.rich && { id: `copy:${form}`, text: `Copy ${how}`, icon: 'text' },
      !!c.hasText && { id: 'imagetext', text: 'Copy text from image', icon: 'image' },
    ],
    [
      c.kind === 'link' && !c.secret && { id: 'open', text: 'Open link', icon: 'globe' },
      !!openers && openWith(openers),
      c.kind === 'file' && {
        id: 'reveal',
        text: os === 'mac' ? 'Reveal in Finder' : 'Reveal in Explorer',
        icon: 'folder',
      },
      // A secret stays off the screen and off the disk
      text && !c.secret && { id: 'edit', text: 'Edit text…', icon: 'pencil', key: key('edit') },
      c.kind !== 'file' && !c.secret && { id: 'save', text: 'Save to file…', icon: 'save', key: key('save') },
    ],
    [
      { id: 'pin', text: c.pinned ? 'Unpin' : 'Pin', icon: 'pin', key: key('pin') },
      {
        text: 'Add to list',
        icon: 'list',
        items: [
          ...lists.map(l => ({ id: `list:${l.id}`, text: l.name, checked: c.list === l.id })),
          ...(lists.length ? [line] : []),
          { id: 'newlist', text: 'New list…' },
        ],
      },
      { id: 'title', text: c.title ? 'Change title…' : 'Add title…', icon: 'tag', key: key('title') },
    ],
    [
      !!c.appId &&
        !s.exclusions.apps.some(a => a.on && a.id === c.appId) && {
          id: 'exclude',
          text: `Never save from ${c.app}`,
          icon: 'block',
        },
      { id: 'del', text: 'Delete', icon: 'trash', key: key('del') },
    ],
  ];
  return groups
    .map(g => g.filter(i => i !== false))
    .filter(g => g.length)
    .flatMap((g, i) => (i ? [line, ...g] : g));
}

export const filterMenu = (kind: Kind | null): MenuItem[] => [
  { id: 'kind:', text: 'All types', checked: !kind },
  line,
  ...KINDS.map(([k, n]) => ({ id: `kind:${k}`, text: n, checked: k === kind })),
];

export function optionsMenu(s: Settings): MenuItem[] {
  const key = (a: string) => accelerator(s.keys[a]);
  return [
    { id: 'style:cards', text: 'Cards', checked: s.style === 'cards' },
    { id: 'style:list', text: 'List', checked: s.style === 'list' },
    line,
    { id: 'dense', text: 'Condensed', checked: s.dense, key: key('dense') },
    line,
    { id: 'ontop', text: 'Keep on top', checked: s.onTop, key: key('ontop') },
    { id: 'pause', text: 'Pause capture', checked: s.paused, key: key('pause') },
    line,
    { id: 'clear', text: 'Clear history…', key: key('clear') },
    { id: 'settings', text: 'Settings…', key: key('settings') },
  ];
}
