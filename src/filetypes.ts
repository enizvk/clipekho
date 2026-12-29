export const nameOf = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
export const folderOf = (path: string) => path.replace(/[\\/]+$/, '').replace(/[\\/][^\\/]*$/, '') || '/';
const extOf = (path: string) => /.\.([^.]+)$/.exec(nameOf(path))?.[1]?.toLowerCase() ?? '';

// Same list as image_type in files.rs
const PICTURES = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tif', 'tiff', 'heic', 'heif', 'avif', 'svg', 'ico'];
export const isPicture = (path: string) => PICTURES.includes(extOf(path));

export interface Badge {
  text: string;
  color: string;
}
/** Extensions, short label, color. All colors carry white text. */
const TYPES: [string, string, string][] = [
  ['cs csx', 'C#', '#7b3fa0'],
  ['csproj sln slnx', 'VS', '#68217a'],
  ['cshtml razor', '@', '#512bd4'],
  ['fs fsx', 'F#', '#2f7a96'],
  ['vb', 'VB', '#3a5a9b'],
  ['ts mts cts', 'TS', '#2f74c0'],
  ['tsx jsx', '⚛', '#1b7f9c'],
  ['js mjs cjs', 'JS', '#8f7a00'],
  ['c h', 'C', '#4a6785'],
  ['cpp cc cxx hpp hxx', 'C++', '#00599c'],
  ['py', 'PY', '#33689a'],
  ['rs', 'RS', '#a3502a'],
  ['go', 'GO', '#007d9c'],
  ['java', 'J', '#b0561f'],
  ['kt kts', 'KT', '#7a52c7'],
  ['swift', 'SW', '#d04a26'],
  ['rb', 'RB', '#a8201a'],
  ['php', 'PHP', '#5c6399'],
  ['html htm xml xaml', '<>', '#c4461f'],
  ['css scss less', '#', '#7a4fb5'],
  ['json jsonc', '{}', '#6b6b1e'],
  ['yml yaml toml ini', '⚙', '#5f6670'],
  ['sql db', 'SQL', '#3b6e8f'],
  ['sh zsh bash ps1 bat cmd', '>_', '#3d4450'],
  ['md mdx', 'M↓', '#4a5568'],
  ['txt log rtf', 'TXT', '#6a7078'],
  ['pdf', 'PDF', '#c0302b'],
  ['doc docx pages', 'W', '#2b579a'],
  ['xls xlsx csv numbers', 'X', '#217346'],
  ['ppt pptx key', 'P', '#b7472a'],
  ['zip gz tar 7z rar', 'ZIP', '#7a6a45'],
  ['mp3 wav m4a flac', '♪', '#a03b7c'],
  ['mp4 mov avi mkv webm', '▶', '#5a48b0'],
  ['png jpg jpeg gif webp bmp tif tiff heic heif avif svg ico', 'IMG', '#2e7d5b'],
];
const BY_EXT = new Map(TYPES.flatMap(([exts, text, color]) => exts.split(' ').map(e => [e, { text, color }] as const)));

export function badge(path: string): Badge | null {
  const ext = extOf(path);
  return BY_EXT.get(ext) ?? (/^[a-z0-9]{1,3}$/.test(ext) ? { text: ext.toUpperCase(), color: '#5f6670' } : null);
}
