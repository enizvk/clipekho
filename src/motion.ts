import { useEffect, useState } from 'react';

const EASE = 'cubic-bezier(.2, .8, .2, 1)',
  MS = 180;
/** Far moves are cut short, or clips would fly across the whole list */
const FAR = 60;

type Places = Map<string, { x: number; y: number }>;

const still = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
const rows = (box: Element) => [...box.querySelectorAll<HTMLElement>('[data-id]')];

export const placesOf = (box: Element): Places =>
  new Map(
    rows(box).map(e => {
      const r = e.getBoundingClientRect();
      return [e.dataset.id!, { x: r.x, y: r.y }];
    }),
  );

let running: Animation[] = [];

/** Clips slide from their old place to the new one, and new clips fade in. Never delays the content itself. */
export function slide(box: Element, before: Places) {
  for (const a of running) a.cancel();
  running = [];
  if (still()) return;
  const area = box.getBoundingClientRect(),
    cut = (d: number) => Math.max(-FAR, Math.min(FAR, d));
  // Measure everything first, so the browser lays out only once
  const plan = rows(box)
    .map(e => ({ e, r: e.getBoundingClientRect() }))
    .filter(({ r }) => r.bottom > area.top && r.top < area.bottom && r.right > area.left && r.left < area.right);
  for (const { e, r } of plan) {
    const old = before.get(e.dataset.id!),
      dx = old ? cut(old.x - r.x) : 0,
      dy = old ? cut(old.y - r.y) : 6;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    const from: Keyframe = { transform: `translate(${dx}px, ${dy}px)` };
    if (!old) from.opacity = 0;
    const a = e.animate?.([from, {}], { duration: MS, easing: EASE });
    if (a) running.push(a);
  }
}

/** Stays true a little longer, so something can animate out before it is removed */
export function useLinger(on: boolean, ms: number) {
  const [kept, setKept] = useState(on);
  useEffect(() => {
    if (on) {
      setKept(true);
      return;
    }
    const t = setTimeout(() => setKept(false), ms);
    return () => clearTimeout(t);
  }, [on, ms]);
  return on || kept;
}
