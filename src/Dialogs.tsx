import { useEffect, useRef, useState } from 'react';
import { api, type Range } from './api';
import { clearRange, plural, RANGES, ymd, type RangeName } from './format';
import { vars } from './ui';

export function Dialog({ page, arg }: { page: string; arg: string }) {
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key === 'Escape') void api.close();
    };
    addEventListener('keydown', esc);
    return () => removeEventListener('keydown', esc);
  }, []);
  if (page === 'title') return <TitleForm id={+arg} />;
  if (page === 'edit') return <EditForm id={+arg} />;
  if (page === 'list') return <ListForm clip={+arg || null} />;
  return <ClearForm />;
}

function Frame({
  title,
  action,
  submit,
  disabled,
  danger,
  children,
}: {
  title: string;
  action: string;
  submit: () => Promise<unknown>;
  disabled?: boolean;
  danger?: boolean;
  children: React.ReactNode;
}) {
  const [bad, setBad] = useState('');
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="ask"
      aria-label={title}
      onSubmit={e => {
        e.preventDefault();
        setBusy(true);
        submit()
          .then(() => api.close())
          .catch(x => {
            setBad(String(x));
            setBusy(false);
          });
      }}
    >
      {children}
      {bad && (
        <p className="bad" role="alert">
          {bad}
        </p>
      )}
      <div className="end">
        <button type="button" onClick={() => void api.close()}>
          Cancel
        </button>
        <button className={danger ? 'danger' : ''} disabled={disabled || busy}>
          {action}
        </button>
      </div>
    </form>
  );
}

function TitleForm({ id }: { id: number }) {
  const [title, setTitle] = useState('');
  return (
    <Frame title="Clip title" action="Save" submit={() => api.setTitle(id, title)}>
      <p>Search finds this title. Leave it empty to remove it.</p>
      <input
        className="line"
        autoFocus
        maxLength={200}
        aria-label="Title"
        value={title}
        onChange={e => setTitle(e.target.value)}
      />
    </Frame>
  );
}

function EditForm({ id }: { id: number }) {
  const [text, setText] = useState<string | null>(null);
  const [bad, setBad] = useState('');
  useEffect(() => {
    api
      .editSource(id)
      .then(setText)
      .catch(e => setBad(String(e)));
  }, [id]);
  return (
    <Frame title="Edit text" action="Save" disabled={!text?.trim()} submit={() => api.editText(id, text!)}>
      <p>{bad || 'Saving removes fonts, colors and other formatting.'}</p>
      <textarea
        autoFocus
        aria-label="Text"
        spellCheck={false}
        disabled={text === null}
        value={text ?? ''}
        onChange={e => setText(e.target.value)}
        onKeyDown={e => {
          if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) e.currentTarget.form?.requestSubmit();
        }}
      />
    </Frame>
  );
}

const COLORS = ['#3fa7d6', '#f2b134', '#4fb286', '#e5604d', '#a06cd5', '#8a8f98'];
function ListForm({ clip }: { clip: number | null }) {
  const [name, setName] = useState('');
  const [color, setColor] = useState(COLORS[0]!);
  return (
    <Frame title="New list" action="Create" disabled={!name.trim()} submit={() => api.addList(name, color, clip)}>
      <p>{clip ? 'The clip goes into this list.' : 'Clips in a list never expire.'}</p>
      <input
        className="line"
        autoFocus
        maxLength={40}
        aria-label="Name"
        placeholder="Name"
        value={name}
        onChange={e => setName(e.target.value)}
      />
      <div className="colors" role="radiogroup" aria-label="Color">
        {COLORS.map(c => (
          <input
            key={c}
            type="radio"
            name="color"
            aria-label={c}
            checked={c === color}
            onChange={() => setColor(c)}
            style={vars({ '--c': c })}
          />
        ))}
      </div>
    </Frame>
  );
}

function ClearForm() {
  const today = ymd(Date.now());
  const [now] = useState(Date.now);
  const [range, setRange] = useState<RangeName | null>(null);
  const [from, setFrom] = useState(() => ymd(Date.now() - 7 * 86_400_000));
  const [to, setTo] = useState(today);
  const [kept, setKept] = useState(false);
  const [counts, setCounts] = useState<Partial<Record<RangeName, number>>>({});
  const first = useRef<HTMLInputElement>(null);
  const make = (r: RangeName): Range | null => {
    const x = clearRange(r, now, from, to);
    return x && { ...x, kept };
  };
  useEffect(() => {
    first.current?.focus();
  }, []);
  useEffect(() => {
    let live = true;
    const names = (Object.keys(RANGES) as RangeName[]).filter(r => make(r));
    void api.wouldClear(names.map(r => make(r)!)).then(n => {
      if (live) setCounts(Object.fromEntries(names.map((r, i) => [r, n[i]])));
    });
    return () => {
      live = false;
    };
  }, [from, to, kept]); // eslint-disable-line react-hooks/exhaustive-deps
  const n = range ? (counts[range] ?? 0) : 0;
  return (
    <Frame
      title="Clear clipboard history"
      danger
      disabled={!n}
      action={!range ? 'Delete' : n ? `Delete ${plural(n, 'clip', 'clips')}` : 'Nothing to delete'}
      submit={() => api.clear(make(range!)!)}
    >
      <p>Which period do you want to delete? This can't be undone.</p>
      {(Object.entries(RANGES) as [RangeName, string][]).map(([k, name], i) => (
        <label key={k}>
          <input
            ref={i ? undefined : first}
            type="radio"
            name="period"
            checked={range === k}
            onChange={() => setRange(k)}
          />
          {name}
          <span>{k !== 'custom' || range === 'custom' ? counts[k] : ''}</span>
        </label>
      ))}
      {range === 'custom' && (
        <div className="dates">
          <input type="date" aria-label="From" value={from} max={today} onChange={e => setFrom(e.target.value)} /> to{' '}
          <input type="date" aria-label="To" value={to} max={today} onChange={e => setTo(e.target.value)} />
        </div>
      )}
      <label className="also">
        <input type="checkbox" checked={kept} onChange={e => setKept(e.target.checked)} />
        Also delete pinned clips and clips in lists
      </label>
    </Frame>
  );
}
