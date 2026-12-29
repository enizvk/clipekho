import { useState } from 'react';
import { picture, type Os, type Row } from './api';
import { badge, isPicture } from './filetypes';

export const Ico = ({ n, c = '' }: { n: string; c?: string }) => (
  <svg className={`ico ${c}`} aria-hidden="true">
    <use href={`#i-${n}`} />
  </svg>
);

/** React has no typed way to set CSS variables */
export const vars = (v: Record<`--${string}`, string | number>) => v as React.CSSProperties;

export function AppIcon({ c, os }: { c: Row; os: Os }) {
  const [broken, setBroken] = useState(false);
  if (c.appId && !broken)
    return <img className="app" alt="" src={picture(os, 'icon', c.appId)} onError={() => setBroken(true)} />;
  return (
    <span className="app" style={vars({ '--a': '#666' })}>
      {c.app?.[0] ?? '?'}
    </span>
  );
}

/** Colored label for the file type, or a plain page for unknown ones */
export function FileIcon({ path }: { path: string }) {
  const b = badge(path);
  return b ? (
    <span className="badge" data-len={[...b.text].length} style={vars({ '--b': b.color })}>
      {b.text}
    </span>
  ) : (
    <Ico n="file" />
  );
}

/** A small picture for image files, the type icon for the rest or when the picture can't be read */
export function FileThumb({ c, os }: { c: Row; os: Os }) {
  const [broken, setBroken] = useState(false);
  const path = c.files[0] ?? '';
  return isPicture(path) && !broken ? (
    <img alt="" src={picture(os, 'filethumb', c.id)} draggable={false} onError={() => setBroken(true)} />
  ) : (
    <FileIcon path={path} />
  );
}
