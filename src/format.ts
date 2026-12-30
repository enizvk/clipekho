import type { Row } from './api';

const MIN = 60_000,
  HOUR = 60 * MIN,
  DAY = 24 * HOUR;

export function ago(at: number, now: number): string {
  const d = now - at;
  return d < MIN
    ? 'now'
    : d < HOUR
      ? `${Math.floor(d / MIN)}m`
      : d < DAY
        ? `${Math.floor(d / HOUR)}h`
        : `${Math.floor(d / DAY)}d`;
}
export const left = (until: number, now: number) => `${Math.max(1, Math.ceil((until - now) / MIN))} min left`;
export const when = (c: Row, now: number) => (c.expires ? left(c.expires, now) : ago(c.at, now));

export function sizeOf(n: number): string {
  const f = (v: number) => String(+v.toFixed(v < 10 ? 1 : 0));
  return n < 1024 ? `${n} bytes` : n < 1024 ** 2 ? `${f(n / 1024)} KB` : `${f(n / 1024 ** 2)} MB`;
}

export function label(c: Row): string {
  if (c.title) return c.title;
  if (c.secret) return c.secret;
  if (c.kind === 'image') return `Image ${c.width} × ${c.height}`;
  if (c.kind === 'link') return c.text.trim().replace(/^https?:\/\//i, '');
  return c.text.trim().replace(/\s+/g, ' ');
}

export const plural = (n: number, one: string, many: string) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;

export const RANGES = {
  all: 'All history',
  hour: 'Last hour',
  today: 'Today',
  week: 'Last 7 days',
  custom: 'Date range',
};
export type RangeName = keyof typeof RANGES;

/** Local calendar date, so a range matches what the user sees on the clock */
export function ymd(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}
function dayStart(s: string, add = 0): number {
  const [y, m, d] = s.split('-').map(Number);
  return +new Date(y!, m! - 1, d! + add);
}
export function clearRange(r: RangeName, now: number, from: string, to: string): { from: number; to: number } | null {
  const END = Number.MAX_SAFE_INTEGER;
  if (r === 'custom') return from && to && from <= to ? { from: dayStart(from), to: dayStart(to, 1) } : null;
  return { from: { all: 0, hour: now - HOUR, today: dayStart(ymd(now)), week: now - 7 * DAY }[r], to: END };
}

/** Which items to render: the visible ones plus a few on each side */
export function windowOf(scroll: number, view: number, step: number, count: number): [number, number] {
  const EXTRA = 8,
    seen = Math.ceil(view / step);
  const first = Math.max(0, Math.min(Math.floor(scroll / step), count - seen) - EXTRA);
  return [first, Math.min(count, Math.max(0, Math.floor(scroll / step)) + seen + EXTRA)].map(n => Math.max(0, n)) as [
    number,
    number,
  ];
}

/** List rows grow only when the text no longer fits. App names add a second line. */
export const rowHeight = (font: number, dense: boolean, appNames: boolean) => {
  if (dense) return Math.max(32, Math.ceil(font * 1.4) + 6);
  return appNames ? Math.max(46, Math.ceil((2 * font - 1) * 1.4) + 5) : Math.max(38, Math.ceil(font * 1.4) + 6);
};
