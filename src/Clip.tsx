import { useEffect, useState } from 'react';
import { api, picture, type FileLook, type List, type Safe, type Os, type Row, type Settings } from './api';
import { folderOf, isPicture, nameOf } from './filetypes';
import { label, sizeOf, when } from './format';
import { AppIcon, FileIcon, FileThumb, Ico, vars } from './ui';

type Icons = Pick<Settings, 'appIcons' | 'fileIcons'>;
type ItemLook = Icons & Pick<Settings, 'appNames'>;

const MASK = '••••••••••••';

/** What a hidden clip shows: all dots, or its text with dots only for the secret */
const Veiled = ({ text }: { text: string }) =>
  text ? (
    <>
      {text.split(/(•{4,})/).map((t, i) =>
        i % 2 ? (
          <span key={i} className="veil">
            {t}
          </span>
        ) : (
          t
        ),
      )}
    </>
  ) : (
    <span className="masked">{MASK}</span>
  );

/** A revealed value hides again when the panel loses focus */
function useReveal(id: number) {
  const [value, setValue] = useState<string | null>(null);
  useEffect(() => {
    if (value === null) return;
    const hide = () => setValue(null);
    window.addEventListener('blur', hide);
    return () => window.removeEventListener('blur', hide);
  }, [value]);
  const toggle = () => {
    if (value) setValue(null);
    else void api.fullText(id).then(setValue);
  };
  return { value, toggle };
}

/** Dots with an eye button, for the list and cards */
function useMasked(c: Row) {
  const { value, toggle } = useReveal(c.id);
  const name = value ? 'Hide' : 'Reveal';
  return {
    text: value === null ? <Veiled text={c.text} /> : c.text ? value : <span className="masked">{value}</span>,
    eye: (
      <button
        className={`peek ${value ? 'on' : ''}`}
        tabIndex={-1}
        aria-label={name}
        title={name}
        onMouseDown={e => e.preventDefault()}
        onDoubleClick={e => e.stopPropagation()}
        onClick={e => {
          e.stopPropagation();
          toggle();
        }}
      >
        <Ico n={value ? 'eye-off' : 'eye'} />
      </button>
    ),
  };
}

function SecretCard({ c }: { c: Row }) {
  const { text, eye } = useMasked(c);
  return (
    <div className="body secret">
      <b>{c.secret}</b>
      <div className="dots">{text}</div>
      {eye}
    </div>
  );
}

function Secret({ c }: { c: Row }) {
  const { value, toggle } = useReveal(c.id);
  const [text, setText] = useState(c.text);
  useEffect(() => {
    if (c.text)
      void api
        .maskedText(c.id)
        .then(setText)
        .catch(() => {});
  }, [c.id, c.text]);
  return (
    <div className="body secret">
      <b>{c.secret}</b>
      <div className="dots">{value ?? <Veiled text={text} />}</div>
      <button
        className="reveal"
        tabIndex={-1}
        onClick={e => {
          e.stopPropagation();
          toggle();
        }}
      >
        {value ? 'Hide' : 'Reveal'}
      </button>
    </div>
  );
}

const HEAD = 100;

/** The start of a long text, and the bar that says so */
function useHead(id: number, text: string, total: number) {
  const [problem, setProblem] = useState('');
  const lines = text.split('\n');
  const long = total > HEAD || lines.length > HEAD;
  const shown = Math.min(HEAD, lines.length);
  const count = problem || `First ${shown} ${total > shown ? `of ${total.toLocaleString('en-US')} ` : ''}lines`;
  const open = () => {
    setProblem('');
    void api.openEditor(id).catch(e => setProblem(String(e)));
  };
  return {
    text: long ? lines.slice(0, HEAD).join('\n') : text,
    bar: long && (
      <div className="head">
        <span>{count}</span>
        <button tabIndex={-1} onMouseDown={e => e.preventDefault()} onClick={open}>
          <Ico n="open" />
          Open in editor
        </button>
      </div>
    ),
  };
}

const NOTE = { folder: 'Folder', missing: 'This file was moved or deleted.', other: 'No preview for this file.' };

/** Content of the first file on top, then the name and folder of each file */
function FileFull({ c, os, icons }: { c: Row; os: Os; icons: Icons }) {
  const [look, setLook] = useState<FileLook | null>(null);
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    let live = true;
    void api
      .fileLook(c.id)
      .then(l => {
        if (live) setLook(l);
      })
      .catch(() => {
        if (live) setLook({ kind: 'missing', text: null });
      });
    return () => {
      live = false;
    };
  }, [c.id]);
  const kind = broken ? 'other' : look?.kind;
  const head = useHead(c.id, look?.text ?? '', 0);
  return (
    <>
      {head.bar}
      <div className="body full-file">
        <div className="content">
          {kind === 'image' && (
            <img alt={label(c)} src={picture(os, 'file', c.id)} draggable={false} onError={() => setBroken(true)} />
          )}
          {kind === 'text' && <pre>{head.text}</pre>}
          {kind && kind !== 'image' && kind !== 'text' && <p>{NOTE[kind]}</p>}
        </div>
        <div className="where">
          {c.title && <b>{c.title}</b>}
          {c.files.map(f => (
            <div key={f}>
              {icons.fileIcons && <FileIcon path={f} />}
              <span>
                <b>{nameOf(f)}</b>
                <small>{folderOf(f)}</small>
              </span>
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

function FileCard({ c, os, icons }: { c: Row; os: Os; icons: Icons }) {
  const path = c.files[0] ?? '',
    more = c.files.length > 1 ? `${c.files.length} files` : folderOf(path);
  return (
    <div className={`body file ${icons.fileIcons && isPicture(path) ? 'pic' : ''}`}>
      {icons.fileIcons && <FileThumb c={c} os={os} />}
      <b>{label(c)}</b>
      <small>{more}</small>
    </div>
  );
}

/** Clip text only ever goes in as text, never as HTML. `full` loads the whole clip. */
export function Body({ c, os, full, icons }: { c: Row; os: Os; full?: boolean; icons: Icons }) {
  const [text, setText] = useState(c.text);
  const textual = c.kind === 'text' && !c.secret;
  useEffect(() => {
    setText(c.text);
    if (!full || !textual) return;
    let live = true;
    void api
      .fullText(c.id)
      .then(t => {
        if (live) setText(t);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [c.id, c.text, full, textual]);

  const head = useHead(c.id, text, c.lines);
  if (c.secret) return full ? <Secret key={c.id} c={c} /> : <SecretCard key={c.id} c={c} />;
  const title = c.title && <b>{c.title}</b>;
  if (c.kind === 'image')
    return (
      <div className="body fill">
        <img alt={label(c)} src={picture(os, full ? 'full' : 'thumb', c.id)} draggable={false} />
      </div>
    );
  if (c.kind === 'color')
    return (
      <div className="body color" style={vars({ '--fill': c.text.trim() })}>
        <div className="swatch" />
        <b>{c.text}</b>
        <small>{c.title}</small>
      </div>
    );
  if (c.kind === 'link') {
    const [host = '', ...path] = c.text
      .trim()
      .replace(/^https?:\/\//i, '')
      .split('/');
    return (
      <div className="body link">
        <b>{c.title ?? host}</b>
        <small>
          {c.title ? `${host}/` : '/'}
          {path.join('/')}
        </small>
      </div>
    );
  }
  if (c.kind === 'file')
    return full ? <FileFull key={c.id} c={c} os={os} icons={icons} /> : <FileCard c={c} os={os} icons={icons} />;
  return (
    <>
      {full && head.bar}
      <div className={`body text ${c.code ? 'code' : ''}`}>
        {title}
        {title && '\n'}
        {full ? head.text : text}
      </div>
    </>
  );
}

const LABELS = /(\[(?:PRIVATE KEY|API KEY|CARD NUMBER|TOKEN|COOKIE|PASSWORD|SECRET)\])/;

/** The whole clip. One with secrets can also be shown the way "Paste safely" sends it. */
export function Preview({ c, os, icons }: { c: Row; os: Os; icons: Icons }) {
  const [safe, setSafe] = useState<Safe | null>(null);
  const [on, setOn] = useState(false);
  const textual = c.kind !== 'image' && c.kind !== 'file';
  useEffect(() => {
    if (!textual) return;
    let live = true;
    void api
      .safeText(c.id)
      .then(s => {
        if (live) setSafe(s);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [c.id, c.text, textual]);
  const original = <Body c={c} os={os} full icons={icons} />;
  if (!safe?.count) return original;
  const view = (name: string, which: boolean) => (
    <button
      aria-pressed={on === which}
      tabIndex={-1}
      onMouseDown={e => e.preventDefault()}
      onClick={() => setOn(which)}
    >
      {name}
    </button>
  );
  return (
    <>
      <div className="seg views">
        {view('Original', false)}
        {view('Safe', true)}
      </div>
      {on ? (
        <div className="body text code">
          {safe.text.split(LABELS).map((t, i) =>
            i % 2 ? (
              <mark className="label" key={i}>
                {t}
              </mark>
            ) : (
              t
            ),
          )}
        </div>
      ) : (
        original
      )}
      {on && <p className="check">Only known formats are replaced. Check before you share.</p>}
    </>
  );
}

/** Marks the typed words */
function Found({ text, find }: { text: string; find: string }) {
  const words = find
    .split(/\s+/)
    .filter(Boolean)
    .map(w => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  if (!words.length) return text;
  return text.split(new RegExp(`(${words.join('|')})`, 'i')).map((t, i) =>
    i % 2 ? (
      <mark className="found" key={i}>
        {t}
      </mark>
    ) : (
      t
    ),
  );
}

const Marks = ({ c, list }: { c: Row; list?: List }) => (
  <>
    {c.pinned && (
      <svg className="ico pin" role="img" aria-label="Pinned">
        <use href="#i-pin" />
      </svg>
    )}
    {list && <i className="dot" title={list.name} style={vars({ '--c': list.color })} />}
  </>
);

export function Foot({
  c,
  os,
  n,
  list,
  now,
  full,
  icons,
}: {
  c: Row;
  os: Os;
  n?: number;
  list?: List;
  now: number;
  full?: boolean;
  icons: Icons;
}) {
  return (
    <div className="foot">
      {icons.appIcons && c.app && <AppIcon key={c.appId} c={c} os={os} />}
      {/* The size of a hidden clip can be the length of a password */}
      <span className="name">
        {[c.app, full && c.kind !== 'file' && !c.secret && sizeOf(c.size)].filter(Boolean).join(' · ')}
      </span>
      <span className="num">{n}</span>
      <Marks c={c} list={list} />
      <time>{when(c, now)}</time>
    </div>
  );
}

function SecretWhat({ c, appName }: { c: Row; appName?: string | null }) {
  const { text, eye } = useMasked(c);
  return (
    <>
      <div className="what secret">
        <div>{text}</div>
        <small>{[c.title, c.secret, appName].filter(Boolean).join(' · ')}</small>
      </div>
      {eye}
    </>
  );
}

export function Item({
  c,
  os,
  n,
  list,
  now,
  icons,
  find,
}: {
  find: string;
  c: Row;
  os: Os;
  n?: number;
  list?: List;
  now: number;
  icons: ItemLook;
}) {
  const appName = icons.appNames ? c.app : null;
  return (
    <>
      <span
        className={`thumb ${c.secret ? 'locked' : c.kind === 'link' ? 'link' : ''}`}
        style={c.kind === 'color' && !c.secret ? vars({ '--fill': c.text.trim() }) : undefined}
      >
        {c.kind === 'file' && icons.fileIcons ? (
          <FileThumb c={c} os={os} />
        ) : c.kind === 'image' && icons.fileIcons ? (
          <img alt="" src={picture(os, 'thumb', c.id)} draggable={false} />
        ) : (
          (c.secret || c.kind !== 'color') && <Ico n={c.secret ? 'lock' : c.kind} />
        )}
      </span>
      {c.secret ? (
        <SecretWhat key={c.id} c={c} appName={appName} />
      ) : (
        <div className={`what ${c.hit ? 'inside' : ''}`}>
          <div>
            <Found text={label(c)} find={find} />
          </div>
          {c.hit ? (
            <small>
              {c.hit[0]}
              <mark className="found">{c.hit[1]}</mark>
              {c.hit[2]}
            </small>
          ) : (
            appName && <small>{appName}</small>
          )}
        </div>
      )}
      <span className="num">{n}</span>
      <Marks c={c} list={list} />
      {icons.appIcons && c.app && <AppIcon c={c} os={os} />}
      <time>{when(c, now)}</time>
    </>
  );
}
