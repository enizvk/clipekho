import { useEffect, useState } from 'react';
import { api, picture, type FileLook, type List, type Os, type Row, type Settings } from './api';
import { folderOf, isPicture, nameOf } from './filetypes';
import { label, sizeOf, when } from './format';
import { AppIcon, FileIcon, FileThumb, Ico, vars } from './ui';

type Icons = Pick<Settings, 'appIcons' | 'fileIcons'>;

const MASK = '••••••••••••';

function Secret({ c }: { c: Row }) {
  const [value, setValue] = useState<string | null>(null);
  return <div className="body secret">
    <b>{c.secret}</b>
    <div className="dots">{value ?? MASK}</div>
    <button className="reveal" tabIndex={-1} onClick={e => { e.stopPropagation(); if (value) setValue(null); else void api.fullText(c.id).then(setValue); }}>{value ? 'Hide' : 'Reveal'}</button>
  </div>;
}

const NOTE = { folder: 'Folder', missing: 'This file was moved or deleted.', other: 'No preview for this file.' };

/** Content of the first file on top, then the name and folder of each file */
function FileFull({ c, os, icons }: { c: Row; os: Os; icons: Icons }) {
  const [look, setLook] = useState<FileLook | null>(null);
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    let live = true;
    void api.fileLook(c.id).then(l => { if (live) setLook(l); }).catch(() => { if (live) setLook({ kind: 'missing', text: null }); });
    return () => { live = false; };
  }, [c.id]);
  const kind = broken ? 'other' : look?.kind;
  return <div className="body full-file">
    <div className="content">
      {kind === 'image' && <img alt={label(c)} src={picture(os, 'file', c.id)} draggable={false} onError={() => setBroken(true)} />}
      {kind === 'text' && <pre>{look!.text}</pre>}
      {kind && kind !== 'image' && kind !== 'text' && <p>{NOTE[kind]}</p>}
    </div>
    <div className="where">{c.title && <b>{c.title}</b>}{c.files.map(f => <div key={f}>{icons.fileIcons && <FileIcon path={f} />}<span><b>{nameOf(f)}</b><small>{folderOf(f)}</small></span></div>)}</div>
  </div>;
}

function FileCard({ c, os, icons }: { c: Row; os: Os; icons: Icons }) {
  const path = c.files[0] ?? '', more = c.files.length > 1 ? `${c.files.length} files` : folderOf(path);
  return <div className={`body file ${icons.fileIcons && isPicture(path) ? 'pic' : ''}`}>{icons.fileIcons && <FileThumb c={c} os={os} />}<b>{label(c)}</b><small>{more}</small></div>;
}

/** Clip text only ever goes in as text, never as HTML. `full` loads the whole clip. */
export function Body({ c, os, full, icons }: { c: Row; os: Os; full?: boolean; icons: Icons }) {
  const [text, setText] = useState(c.text);
  const textual = c.kind === 'text' && !c.secret;
  useEffect(() => {
    setText(c.text);
    if (!full || !textual) return;
    let live = true;
    void api.fullText(c.id).then(t => { if (live) setText(t); }).catch(() => {});
    return () => { live = false; };
  }, [c.id, c.text, full, textual]);

  if (c.secret) return <Secret key={c.id} c={c} />;
  const title = c.title && <b>{c.title}</b>;
  if (c.kind === 'image') return <div className="body fill"><img alt={label(c)} src={picture(os, full ? 'full' : 'thumb', c.id)} draggable={false} /></div>;
  if (c.kind === 'color') return <div className="body color" style={vars({ '--fill': c.text.trim() })}><div className="swatch" /><b>{c.text}</b><small>{c.title}</small></div>;
  if (c.kind === 'link') {
    const [host = '', ...path] = c.text.trim().replace(/^https?:\/\//i, '').split('/');
    return <div className="body link"><b>{c.title ?? host}</b><small>{c.title ? `${host}/` : '/'}{path.join('/')}</small></div>;
  }
  if (c.kind === 'file') return full ? <FileFull key={c.id} c={c} os={os} icons={icons} /> : <FileCard c={c} os={os} icons={icons} />;
  return <div className={`body text ${c.code ? 'code' : ''}`}>{title}{title && '\n'}{text}</div>;
}

const Marks = ({ c, list }: { c: Row; list?: List }) => <>
  {c.pinned && <svg className="ico pin" role="img" aria-label="Pinned"><use href="#i-pin" /></svg>}
  {list && <i className="dot" title={list.name} style={vars({ '--c': list.color })} />}
</>;

export function Foot({ c, os, n, list, now, full, icons }: { c: Row; os: Os; n?: number; list?: List; now: number; full?: boolean; icons: Icons }) {
  return <div className="foot">
    {icons.appIcons && c.app && <AppIcon key={c.appId} c={c} os={os} />}<span className="name">{[c.app, full && c.kind !== 'file' && sizeOf(c.size)].filter(Boolean).join(' · ')}</span>
    <span className="num">{n}</span><Marks c={c} list={list} /><time>{when(c, now)}</time>
  </div>;
}

export function Item({ c, os, n, list, now, icons }: { c: Row; os: Os; n?: number; list?: List; now: number; icons: Icons }) {
  return <>
    <span className="thumb" style={c.kind === 'color' && !c.secret ? vars({ '--fill': c.text.trim() }) : undefined}>
      {c.kind === 'file' && icons.fileIcons ? <FileThumb c={c} os={os} /> : c.kind === 'image' && icons.fileIcons ? <img alt="" src={picture(os, 'thumb', c.id)} draggable={false} /> : (c.secret || c.kind !== 'color') && <Ico n={c.secret ? 'lock' : c.kind} />}
    </span>
    <div className="what"><div>{label(c)}</div><small>{c.app}</small></div>
    <span className="num">{n}</span><Marks c={c} list={list} />{icons.appIcons && c.app && <AppIcon c={c} os={os} />}<time>{when(c, now)}</time>
  </>;
}
