/** Fake backend for a normal browser and for UI tests. Never part of a release build. */
import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { isPicture } from '../filetypes';
import type { Imported, MenuItem, Range, Row, Settings, Start } from '../api';

const NOW = Date.now(),
  MIN = 60_000;
export const defaults: Settings = {
  style: 'list',
  dense: false,
  preview: false,
  openAt: 'last',
  lastList: null,
  lastCards: null,
  cardsWidth: null,
  listWidth: null,
  previewWidth: null,
  listHeight: null,
  appIcons: true,
  appNames: false,
  fileIcons: true,
  pinsAt: 'top',
  pinLine: true,
  theme: 'system',
  scale: 100,
  font: '',
  fontSize: 15,
  onTop: false,
  onOpen: 'new',
  fuzzy: true,
  hideFromCapture: true,
  frosted: true,
  opacity: 50,
  direct: true,
  pasteAs: 'original',
  interval: 250,
  login: false,
  tray: true,
  paused: false,
  keys: { open: 'mod+shift+v', reset: 'mod+r' },
  quickKey: 'mod',
  formatKey: 'shift',
  keep: { n: 90, unit: 'days' },
  max: 5000,
  secrets: 'minutes',
  secretsMinutes: 10,
  formats: {},
  updates: 'auto',
  exclusions: {
    apps: [{ id: 'com.1password.1password', name: '1Password', on: false }],
    files: [],
    kinds: [],
    content: [],
    other: { concealed: true, transient: true, blank: true, remote: false, min: 0, max: 200 },
  },
};
const row = (id: number, age: number, r: Partial<Row>): Row => ({
  id,
  kind: 'text',
  text: '',
  title: null,
  secret: null,
  app: 'Notes',
  appId: 'com.apple.Notes',
  at: NOW - age * MIN,
  expires: null,
  pinned: false,
  list: null,
  files: [],
  size: 120,
  width: 0,
  height: 0,
  rich: false,
  code: false,
  lines: 1,
  hasText: false,
  hit: null,
  ...r,
});
const IMAGE: [string, string, string] = ['…due Friday. ', 'Invoice', ' number 1042, total 310.00'];
export const sample = (): Row[] => [
  row(1, 0, { text: 'Ship it on Thursday', app: 'Slack' }),
  row(2, 2, { kind: 'link', text: 'https://v2.tauri.app/learn/window-customization/', app: 'Safari' }),
  row(3, 6, { kind: 'image', width: 2400, height: 1600, app: 'Preview', hasText: true }),
  row(4, 11, { kind: 'color', text: '#FF6650', app: 'Figma', list: 2 }),
  row(5, 18, {
    code: true,
    text: 'export function debounce(fn, ms) {\n  let timer;\n  return () => {};\n}',
    app: 'Code',
    list: 1,
  }),
  row(6, 2, { secret: 'AWS access key', expires: NOW + 8 * MIN, app: 'Terminal' }),
  row(15, 3, {
    secret: 'Authorization header',
    text: 'Authorization: Bearer ••••••••',
    expires: NOW + 7 * MIN,
    app: 'Code',
  }),
  row(7, 31, { kind: 'file', text: 'Q1 roadmap.pdf', files: ['/Users/me/Q1 roadmap.pdf'], app: 'Finder' }),
  row(8, 44, {
    rich: true,
    text: 'The shelf should feel instant. It opens on the shortcut and takes the first keystroke as a search.',
  }),
  row(9, 125, { code: true, pinned: true, text: 'git log --oneline --graph --decorate -20', app: 'Terminal' }),
  row(10, 9000, { pinned: true, title: 'Order number', text: '48213' }),
  row(11, 9010, { kind: 'file', text: 'README.md', files: ['/Users/me/docs/README.md'], app: 'Finder' }),
  row(12, 9011, { kind: 'file', text: 'Beach.jpg', files: ['/Users/me/Pictures/Beach.jpg'], app: 'Finder' }),
  row(13, 9012, {
    kind: 'file',
    text: 'Program.cs',
    files: ['/Users/me/src/Program.cs', '/Users/me/src/app.ts'],
    app: 'Finder',
  }),
  row(14, 9013, {
    code: true,
    lines: 2850481,
    size: 117_875_346,
    text: Array.from({ length: 250 }, (_, i) => `line ${i + 1}: sample`).join('\n'),
  }),
  ...Array.from({ length: 490 }, (_, i) => row(100 + i, 9100 + i, { text: `Older clip number ${i + 1}` })),
];
export const calls: { cmd: string; args: Record<string, unknown> }[] = [];
export let menu: MenuItem[] = [];
let file: Imported | null = null;
export const setImport = (f: typeof file) => {
  file = f;
};

let newer: string | null = null;
export const setNewer = (v: typeof newer) => {
  newer = v;
};

let canPaste = true;
export const setCanPaste = (v: boolean) => {
  canPaste = v;
};
let doomed: number | null = null;
export const setDoomed = (v: typeof doomed) => {
  doomed = v;
};
export function install(os: Start['os'] = 'mac') {
  doomed = null;
  canPaste = true;
  let clips = sample(),
    settings = structuredClone(defaults),
    deleted: Row | null = null;
  calls.length = 0;
  let lists = [
    { id: 1, name: 'Snippets', color: '#3fa7d6' },
    { id: 2, name: 'Brand', color: '#4fb286' },
  ];
  const inside = (r: Range) => clips.filter(c => c.at >= r.from && c.at < r.to && (r.kept || !(c.pinned || c.list)));
  const edit = (id: unknown, f: (c: Row) => void) => {
    clips = clips.map(c => {
      if (c.id !== id) return c;
      const n = { ...c };
      f(n);
      return n;
    });
    void emit('clips');
  };
  let log = { on: false, size: 0 };
  mockWindows('shelf');
  mockIPC(
    (cmd, raw) => {
      const a = (raw ?? {}) as Record<string, any>;
      calls.push({ cmd, args: a });
      switch (cmd) {
        case 'start':
          return {
            settings,
            defaults,
            lists,
            os,
            version: '1.0.0',
            accent: null,
            canPaste,
            noGlass: false,
            damaged: 0,
          } satisfies Start;
        case 'query': {
          const words = a.query.text.toLowerCase().split(/\s+/).filter(Boolean);
          const hits = clips.filter(
            c =>
              (a.query.list === null || c.list === a.query.list) &&
              (!a.query.kind || c.kind === a.query.kind || (a.query.kind === 'image' && c.files.some(isPicture))) &&
              words.every((w: string) =>
                `${c.title} ${c.secret} ${c.text} ${c.app} ${c.hasText ? IMAGE.join('') : ''}`
                  .toLowerCase()
                  .includes(w),
              ),
          );
          for (const c of hits) c.hit = c.hasText && a.query.text ? IMAGE : null;
          const rest = hits.filter(c => !c.pinned);
          return {
            pins: hits.filter(c => c.pinned),
            clips: rest.slice(a.offset, a.offset + a.limit),
            total: rest.length,
          };
        }
        case 'full_text':
        case 'edit_source':
          return clips.find(c => c.id === a.id)?.text.replace('••••••••', 'abc123def456') || 'AKIAIOSFODNN7EXAMPLE';
        case 'file_look': {
          const f = clips.find(c => c.id === a.id)?.files[0] ?? '';
          return /\.jpg$/.test(f)
            ? { kind: 'image', text: null }
            : /\.(md|cs)$/.test(f)
              ? { kind: 'text', text: '# Hello\n\nSome notes.' }
              : { kind: 'other', text: null };
        }
        case 'safe_text': {
          const c = clips.find(c => c.id === a.id)!;
          return c.secret ? { text: 'AWS_ACCESS_KEY_ID=[API KEY]', count: 1 } : { text: c.text, count: 0 };
        }
        case 'openers': {
          const app = (name: string) => ({ path: `/Applications/${name}.app`, name });
          return {
            last: app('Preview'),
            default: app('Preview'),
            others: [app('Google Chrome'), app('Visual Studio Code')],
          };
        }
        case 'lists':
          return lists;
        case 'toggle_pin':
          return edit(a.id, c => {
            c.pinned = !c.pinned;
          });
        case 'set_list':
          return edit(a.id, c => {
            c.list = a.list;
          });
        case 'set_title':
          return edit(a.id, c => {
            c.title = a.title || null;
          });
        case 'remove_clip':
          deleted = clips.find(c => c.id === a.id) ?? null;
          clips = clips.filter(c => c.id !== a.id);
          void emit('clips');
          return;
        case 'restore_clip':
          if (deleted) clips = [deleted, ...clips].sort((x, y) => y.at - x.at);
          void emit('clips');
          return !!deleted;
        case 'add_list':
          lists = [...lists, { id: 9, name: a.name, color: a.color }];
          return edit(a.clip, c => {
            c.list = 9;
          });
        case 'remove_list':
          lists = lists.filter(l => l.id !== a.id);
          void emit('clips');
          return;
        case 'would_clear':
          return a.ranges.map((r: Range) => inside(r).length);
        case 'clear': {
          const gone = inside(a.range);
          clips = clips.filter(c => !gone.includes(c));
          void emit('clips');
          return;
        }
        case 'would_trim': {
          if (doomed !== null) return doomed;
          const n = clips.filter(c => !c.pinned && !c.list).length;
          return a.settings.max < n ? n - a.settings.max : 0;
        }
        case 'set_settings':
          settings = { ...settings, ...a.settings };
          void emit('settings', settings);
          return 0;
        case 'tidy_pattern':
          if (/^[*?.\s]*$/.test(a.pattern)) throw 'This matches everything. Make it more specific.';
          return /[*.]/.test(a.pattern) ? a.pattern.trim() : `*.${a.pattern.trim()}`;
        case 'which_pattern':
          return (
            a.patterns.find((p: string) => a.name.toLowerCase().endsWith(p.toLowerCase().replace('*', ''))) ?? null
          );
        case 'masked_text':
          return clips.find(c => c.id === a.id)?.text;
        case 'log_state':
          return log;
        case 'log_turn':
          return (log = { on: a.on, size: Math.max(log.size, 2100) });
        case 'log_delete':
          return (log = { ...log, size: 0 });
        case 'fonts':
          return ['Arial', 'Avenir Next', 'Georgia', 'Menlo'];
        case 'running_apps':
          return [{ id: 'com.apple.Safari', name: 'Safari' }];
        case 'read_settings_file':
          return file;
        case 'show_menu':
          menu = a.items;
          return;
        case 'check_updates':
          return newer;
        default:
          return;
      }
    },
    { shouldMockEvents: true },
  );
}
