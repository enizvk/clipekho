import { describe, expect, it } from 'vitest';
import { ago, clearRange, label, left, sizeOf, windowOf } from './format';
import type { Row } from './api';

const row = (r: Partial<Row>) => ({ kind: 'text', text: '', title: null, secret: null, files: [], ...r }) as Row;
const MIN = 60_000;

describe('format', () => {
  it('shortens ages', () => {
    expect([10_000, 2 * MIN, 61 * MIN, 50 * 60 * MIN].map(d => ago(0, d))).toEqual(['now', '2m', '1h', '2d']);
  });
  it('rounds the time left up, so it never says 0', () => {
    expect(left(9.2 * MIN, 0)).toBe('10 min left');
    expect(left(20_000, 0)).toBe('1 min left');
  });
  it('prefers the title, then the secret type, then the content', () => {
    expect(label(row({ title: 'Mine', text: 'x' }))).toBe('Mine');
    expect(label(row({ secret: 'API key' }))).toBe('API key');
    expect(label(row({ kind: 'link', text: 'https://a.test/b' }))).toBe('a.test/b');
    expect(label(row({ text: ' a\n  b ' }))).toBe('a b');
  });
  it('writes sizes', () => expect([900, 1536, 5 * 1024 * 1024].map(sizeOf)).toEqual(['900 bytes', '1.5 KB', '5 MB']));
  it('uses whole local days for a date range and includes the last one', () => {
    const r = clearRange('custom', 0, '2026-03-01', '2026-03-02');
    expect(r).toEqual({ from: +new Date(2026, 2, 1), to: +new Date(2026, 2, 3) });
    expect(clearRange('custom', 0, '', '2026-03-02')).toBeNull();
    expect(clearRange('custom', 0, '2026-03-05', '2026-03-02')).toBeNull();
  });
  it('renders only the rows near the view', () => {
    expect(windowOf(0, 340, 33, 50_000)).toEqual([0, 19]);
    const [a, b] = windowOf(33 * 1000, 340, 33, 50_000);
    expect(a).toBeLessThan(1000);
    expect(b).toBeGreaterThan(1010);
    expect(b - a).toBeLessThan(40);
    expect(windowOf(99_999, 340, 33, 3)).toEqual([0, 3]);
  });
});
