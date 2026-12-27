import { invoke } from '@tauri-apps/api/core';

export type Os = 'mac' | 'windows';
export type Kind = 'text' | 'link' | 'image' | 'color' | 'file';
export type Hold = 'mod' | 'alt' | 'shift';
export type Unit = 'hours' | 'days' | 'weeks' | 'months';
export type RuleKind = 'path' | 'text' | 'regex' | 'format';

export interface Row {
  id: number; kind: Kind; text: string; title: string | null; secret: string | null; app: string | null; appId: string | null;
  at: number; expires: number | null; pinned: boolean; list: number | null; files: string[]; size: number; width: number; height: number; rich: boolean; code: boolean;
}
export interface List { id: number; name: string; color: string }
export interface Exclusions {
  apps: { id: string; name: string; on: boolean }[];
  files: string[];
  kinds: Kind[];
  content: { on: boolean; name: string; kind: RuleKind; value: string }[];
  other: { concealed: boolean; transient: boolean; blank: boolean; remote: boolean; min: number; max: number };
}
export interface Settings {
  style: 'cards' | 'list'; dense: boolean; preview: boolean; openAt: string; lastList: [number, number] | null; lastCards: [number, number] | null; cardsWidth: number | null; listWidth: number | null; previewWidth: number | null; listHeight: number | null;
  appIcons: boolean; fileIcons: boolean;
  pinsAt: 'top' | 'bottom'; pinLine: boolean; theme: 'system' | 'light' | 'dark'; scale: number; fontSize: number; onTop: boolean; onOpen: 'new' | 'always' | 'keep';
  direct: boolean; pasteAs: 'original' | 'plain'; interval: number; login: boolean; tray: boolean; paused: boolean;
  keys: Record<string, string>; quickKey: Hold; formatKey: Hold; keep: { n: number; unit: Unit } | null; max: number | null;
  secrets: 'minutes' | 'hour' | 'never'; updates: 'off' | 'ask' | 'auto'; exclusions: Exclusions;
}
export interface Start { settings: Settings; defaults: Settings; lists: List[]; os: Os; version: string; accent: string | null; canPaste: boolean; damaged: number }
export interface Query { text: string; list: number | null; kind: Kind | null }
export interface FileLook { kind: 'image' | 'text' | 'folder' | 'missing' | 'other'; text: string | null }
export interface Page { pins: Row[]; clips: Row[]; total: number }
export interface Range { from: number; to: number; kept: boolean }
/** No text means a line */
export interface MenuItem { id?: string; text?: string; checked?: boolean; key?: string; items?: MenuItem[] }

export type Site = 'author' | 'repo' | 'sponsor';

export const api = {
  start: () => invoke<Start>('start'),
  query: (query: Query, offset: number, limit: number) => invoke<Page>('query', { query, offset, limit }),
  fullText: (id: number) => invoke<string>('full_text', { id }),
  fileLook: (id: number) => invoke<FileLook>('file_look', { id }),
  editSource: (id: number) => invoke<string>('edit_source', { id }),
  openPage: (page: Site) => invoke('open_page', { page }),
  paste: (id: number, plain: boolean) => invoke('paste_clip', { id, plain }),
  copy: (id: number, plain: boolean) => invoke('copy_clip', { id, plain }),
  target: () => invoke<string | null>('target'),
  togglePin: (id: number) => invoke('toggle_pin', { id }),
  setTitle: (id: number, title: string) => invoke('set_title', { id, title }),
  editText: (id: number, text: string) => invoke('edit_text', { id, text }),
  setList: (id: number, list: number | null) => invoke('set_list', { id, list }),
  remove: (id: number) => invoke('remove_clip', { id }),
  restore: () => invoke<boolean>('restore_clip'),
  addList: (name: string, color: string, clip: number | null) => invoke('add_list', { name, color, clip }),
  removeList: (id: number) => invoke('remove_list', { id }),
  lists: () => invoke<List[]>('lists'),
  wouldClear: (ranges: Range[]) => invoke<number[]>('would_clear', { ranges }),
  clear: (range: Range) => invoke('clear', { range }),
  wouldTrim: (settings: Settings) => invoke<number>('would_trim', { settings }),
  setSettings: (settings: Settings) => invoke<number>('set_settings', { settings }),
  recording: (on: boolean) => invoke('recording', { on }),
  tidyPattern: (pattern: string) => invoke<string>('tidy_pattern', { pattern }),
  whichPattern: (patterns: string[], name: string) => invoke<string | null>('which_pattern', { patterns, name }),
  runningApps: () => invoke<{ id: string; name: string }[]>('running_apps'),
  menu: (items: MenuItem[]) => invoke('show_menu', { items }),
  drag: () => invoke('drag'),
  resize: (phase: 'start' | 'move' | 'end', edge: string) => invoke('resize', { phase, edge }),
  hide: () => invoke('hide'),
  openSettings: () => invoke('open_settings'),
  dialog: (page: string) => invoke('open_dialog', { page }),
  close: () => invoke('close_me'),
  allowPaste: () => invoke<boolean>('allow_paste'),
  openLink: (id: number) => invoke('open_link', { id }),
  reveal: (id: number) => invoke('reveal', { id }),
  saveFile: (id: number) => invoke('save_file', { id }),
  exportSettings: () => invoke('export_settings'),
  /** null means the user chose no file */
  readSettingsFile: () => invoke<{ settings: Settings; deletes: number } | null>('read_settings_file'),
  /** The newer version, if there is one */
  checkUpdates: () => invoke<string | null>('check_updates'),
  installUpdate: () => invoke('install_update'),
};

export const picture = (os: Os, what: 'thumb' | 'full' | 'icon' | 'file' | 'filethumb', id: number | string) => `${os === 'windows' ? 'http://clip.localhost' : 'clip://localhost'}/${what}/${id}`;
