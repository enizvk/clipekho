import type { Hold, Os } from './api';

export interface Press {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/** Name of each action, and whether it works from any app */
export const ACTIONS: Record<string, [name: string, global?: true]> = {
  open: ['Open Clipekho', true],
  reset: ['Reset view'],
  plainLast: ['Paste newest clip as plain text', true],
  pause: ['Pause or resume capture', true],
  empty: ['Empty the system clipboard', true],
  prev: ['Previous list'],
  next: ['Next list'],
  filter: ['Filter by type'],
  pin: ['Pin or unpin clip'],
  menu: ['Clip menu'],
  safe: ['Paste safely'],
  peek: ['Reveal or hide secret'],
  title: ['Add title'],
  edit: ['Edit text'],
  save: ['Save to file'],
  del: ['Delete clip'],
  style: ['Switch cards and list'],
  dense: ['Switch condensed'],
  ontop: ['Keep on top'],
  settings: ['Settings'],
  clear: ['Clear history'],
};

const CODES: Record<string, string> = {
  BracketLeft: '[',
  BracketRight: ']',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Backquote: '`',
  Minus: '-',
  Equal: '=',
  Delete: 'backspace',
  Space: ' ',
  NumpadEnter: 'enter',
};

/** Physical key, so shortcuts also work on a non-Latin keyboard layout */
export function keyOf(e: Press): string {
  const m = /^(?:Key|Digit)(.)$/.exec(e.code);
  return m?.[1]?.toLowerCase() ?? CODES[e.code] ?? e.key.toLowerCase();
}

export const holds = (e: Press, which: Hold, os: Os) =>
  ({ mod: os === 'mac' ? e.metaKey : e.ctrlKey, alt: e.altKey, shift: e.shiftKey })[which];

export function comboOf(e: Press, os: Os): string {
  return [
    holds(e, 'mod', os) && 'mod',
    os === 'mac' && e.ctrlKey && 'ctrl',
    e.altKey && 'alt',
    e.shiftKey && 'shift',
    keyOf(e),
  ]
    .filter(Boolean)
    .join('+');
}

const NAMES: Record<Os, Record<string, string>> = {
  mac: { mod: '⌘', ctrl: '⌃', alt: '⌥', shift: '⇧', backspace: '⌫', enter: '↵', ' ': 'Space' },
  windows: { mod: 'Ctrl', alt: 'Alt', shift: 'Shift', backspace: 'Del', enter: 'Enter', ' ': 'Space' },
};

export function show(combo: string | undefined, os: Os): string {
  if (!combo) return '';
  const parts = combo.split('+'),
    last = parts.pop()!;
  const order = os === 'mac' ? ['ctrl', 'alt', 'shift', 'mod'] : ['mod', 'alt', 'shift'];
  const name = (x: string) => NAMES[os][x] ?? x[0]!.toUpperCase() + x.slice(1);
  return [...order.filter(x => parts.includes(x)), last].map(name).join(os === 'mac' ? '' : ' ');
}

/** For native menus */
export const accelerator = (combo: string | undefined) =>
  combo
    ?.split('+')
    .map(p => ({ mod: 'CmdOrCtrl', ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift' })[p] ?? p[0]!.toUpperCase() + p.slice(1))
    .join('+');

/** Why a combo can't be used, or an empty string */
export function problem(combo: string, action: string, keys: Record<string, string>, quick: Hold, os: Os): string {
  const parts = combo.split('+'),
    key = parts.at(-1)!;
  if (!/^f\d+$/.test(key) && !parts.some((p, i) => i < parts.length - 1 && p !== 'shift'))
    return `Add ${show('mod', os)} or ${show('alt', os)}.`;
  if (/^mod\+[acvxzqw]$/.test(combo)) return `${show(combo, os)} is a standard system shortcut.`;
  if (/^[1-9]$/.test(key) && parts.length === 2 && parts[0] === quick)
    return `${show(combo, os)} is used for quick paste.`;
  const other = Object.keys(ACTIONS).find(a => a !== action && keys[a] === combo);
  return other ? `${show(combo, os)} is already used for "${ACTIONS[other]![0]}".` : '';
}
