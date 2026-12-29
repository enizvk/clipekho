import { Fragment, useEffect, useState } from 'react';
import examples from './examples.json';
import { listen } from '@tauri-apps/api/event';
import logo from '../src-tauri/icons/128x128.png';
import {
  api,
  type Exclusions,
  type Hold,
  type Imported,
  type LogState,
  type RuleKind,
  type Settings,
  type Site,
  type Start,
  type Unit,
  opacityOf,
} from './api';
import { plural, sizeOf } from './format';
import { ACTIONS, comboOf, problem, show } from './keys';
import { KINDS } from './menus';
import { Ico, vars } from './ui';

type Save = (p: Partial<Settings>) => Promise<boolean>;
interface PageProps {
  s: Settings;
  save: Save;
  start: Start;
  asked: number;
}

const PAGES: Record<string, [icon: string, page: (p: PageProps) => React.ReactNode]> = {
  General: ['gear', General],
  Appearance: ['image', Appearance],
  Shortcuts: ['keys', Shortcuts],
  History: ['text', History],
  Exclusions: ['block', ExclusionsPage],
  Privacy: ['lock', Privacy],
  Updates: ['update', Updates],
  About: ['info', About],
};

export function SettingsWindow({ start, at = '' }: { start: Start; at?: string }) {
  const [s, setS] = useState(start.settings);
  const [page, setPage] = useState(at === 'check' ? 'Updates' : at in PAGES ? at : 'General');
  // Counts "Check for Updates" picks from the menu bar
  const [asked, setAsked] = useState(at === 'check' ? 1 : 0);
  const [bad, setBad] = useState('');
  useEffect(() => {
    const p = listen<Settings>('settings', e => setS(e.payload));
    return () => {
      void p.then(f => f());
    };
  }, []);
  useEffect(() => {
    const p = listen<string>('settings-page', e => {
      if (e.payload === 'check') {
        setPage('Updates');
        setAsked(n => n + 1);
      } else if (e.payload in PAGES) setPage(e.payload);
    });
    return () => {
      void p.then(f => f());
    };
  }, []);
  const save: Save = async p => {
    try {
      await api.setSettings(p);
      setS(s => ({ ...s, ...p }));
      setBad('');
      return true;
    } catch (e) {
      setBad(String(e));
      return false;
    }
  };
  const Page = PAGES[page]![1];
  return (
    <section className="settings" aria-label="Settings">
      {/* The window buttons keep their size, so the title has to undo the zoom */}
      {start.os === 'mac' && (
        <header
          className="titlebar"
          style={{ height: 2800 / s.scale }}
          onPointerDown={e => {
            if (e.button === 0) {
              e.preventDefault();
              void api.drag();
            }
          }}
        >
          <img alt="" src={logo} draggable={false} />
          Clipekho Settings
        </header>
      )}
      <nav role="tablist">
        {Object.entries(PAGES).map(([n, [icon]]) => (
          <button
            key={n}
            role="tab"
            aria-selected={n === page}
            onClick={() => {
              setPage(n);
              setBad('');
              setAsked(0);
            }}
          >
            <Ico n={icon} />
            {n}
          </button>
        ))}
      </nav>
      <div className="pane" key={page}>
        <h2>{page}</h2>
        {bad && (
          <p className="problem" role="alert">
            {bad}
          </p>
        )}
        <Page s={s} save={save} start={start} asked={asked} />
      </div>
    </section>
  );
}

function Line({
  name,
  note,
  bad,
  children,
}: {
  name: string;
  note?: React.ReactNode;
  bad?: string;
  children?: React.ReactNode;
}) {
  return (
    <div className="row">
      <div>
        <b>{name}</b>
        {note && <p>{note}</p>}
        {bad && (
          <p className="err" role="alert">
            {bad}
          </p>
        )}
      </div>
      {children}
    </div>
  );
}
/** Related options in a card. Without a title it is just the card. */
function Group({ title, icon, children }: { title?: string; icon?: string; children: React.ReactNode }) {
  return (
    <section aria-label={title}>
      {title && (
        <h3>
          <i>{icon && <Ico n={icon} />}</i>
          {title}
        </h3>
      )}
      <div className="group">{children}</div>
    </section>
  );
}
function Pick<T extends string>({
  name,
  value,
  options,
  onChange,
}: {
  name: string;
  value: T;
  options: Record<string, string> | [string, string][];
  onChange: (v: T) => void;
}) {
  return (
    <select aria-label={name} value={value} onChange={e => onChange(e.target.value as T)}>
      {(Array.isArray(options) ? options : Object.entries(options)).map(([k, n]) => (
        <option key={k} value={k}>
          {n}
        </option>
      ))}
    </select>
  );
}
const Switch = ({ name, on, onChange }: { name: string; on: boolean; onChange: (v: boolean) => void }) => (
  <input type="checkbox" className="switch" aria-label={name} checked={on} onChange={e => onChange(e.target.checked)} />
);

function Appearance({ s, save, start }: PageProps) {
  const [fonts, setFonts] = useState<string[] | null>(null);
  useEffect(() => {
    void api.fonts().then(setFonts);
  }, []);
  // An imported font may be missing on this computer
  const missing: [string, string][] =
    s.font && !fonts?.includes(s.font) ? [[s.font, fonts ? `${s.font} (not installed)` : s.font]] : [];
  const windows = start.os === 'windows';
  const glass = windows ? 'Transparency' : 'Frosted glass';
  const opacity = opacityOf(s, start.os);
  return (
    <>
      <Group title="Theme and size" icon="color">
        <Line name="Theme">
          <Pick
            name="Theme"
            value={s.theme}
            options={{ system: 'Match system', light: 'Light', dark: 'Dark' }}
            onChange={theme => save({ theme })}
          />
        </Line>
        <Line name="Accent color" note={`Follows ${start.os === 'mac' ? 'macOS' : 'Windows'}.`}>
          <i className="dot" style={{ ...vars({ '--c': 'var(--accent)' }), width: 18, height: 18 }} />
        </Line>
        <Line name="Font" note="Text in the panel only.">
          <Pick
            name="Font"
            value={s.font}
            options={[['', 'System font'], ...missing, ...(fonts ?? []).map((f): [string, string] => [f, f])]}
            onChange={font => save({ font })}
          />
        </Line>
        <Line name="Font size" note="Text in the panel only.">
          <Pick
            name="Font size"
            value={String(s.fontSize)}
            options={[11, 12, 13, 14, 15, 16, 17, 18, 20].map(n => [
              String(n),
              n === 15 ? '15 px (normal)' : `${n} px`,
            ])}
            onChange={v => save({ fontSize: +v })}
          />
        </Line>
        <Line name="Interface size" note="Makes text, icons and the panel smaller or bigger.">
          <Pick
            name="Interface size"
            value={String(s.scale)}
            options={[80, 90, 100, 110, 125, 150, 175].map(n => [String(n), n === 100 ? '100% (normal)' : `${n}%`])}
            onChange={v => save({ scale: +v })}
          />
        </Line>
      </Group>
      <Group title="Panel" icon="preview">
        <Line
          name={glass}
          note={
            windows
              ? 'Lets your desktop show through the panel.'
              : 'Lets a blurred view of your desktop show through the panel.'
          }
          bad={
            s.frosted && start.noGlass
              ? 'The panel stays solid because Reduce transparency is on in System Settings > Accessibility > Display.'
              : undefined
          }
        >
          <Switch name={glass} on={s.frosted} onChange={frosted => save({ frosted })} />
        </Line>
        {s.frosted && (
          <Line name="Opacity" note="Lower shows more of the desktop. Higher is easier to read.">
            <span className="slide">
              <input
                type="range"
                aria-label="Opacity"
                min={windows ? 70 : 30}
                max={windows ? 100 : 95}
                step={windows ? 1 : 5}
                value={opacity}
                onChange={e => save({ opacity: Number(e.target.value) })}
              />
              {/* Windows counts its usable range, 70 to 100, as 0 to 100 */}
              <output>{windows ? Math.round((opacity - 70) / 0.3) : opacity}%</output>
            </span>
          </Line>
        )}
        <Line name="Style" note="Cards show more of each clip. Drag the sides of the panel to resize it.">
          <Pick
            name="Style"
            value={s.style}
            options={{ cards: 'Cards', list: 'List' }}
            onChange={style => save({ style })}
          />
        </Line>
        <Line name="Open at" note="Drag the panel by its top bar to move it.">
          <Pick
            name="Open at"
            value={s.openAt}
            options={{
              last: 'Last position',
              cursor: 'Near cursor',
              center: 'Screen center',
              top: 'Screen top',
              bottom: 'Screen bottom',
            }}
            onChange={openAt => save({ openAt })}
          />
        </Line>
        <Line name="Condensed" note="Smaller items, so more fit on screen.">
          <Switch name="Condensed" on={s.dense} onChange={dense => save({ dense })} />
        </Line>
      </Group>
      <Group title="Clips" icon="image">
        <Line name="App icons" note="Show which app each clip came from.">
          <Switch name="App icons" on={s.appIcons} onChange={appIcons => save({ appIcons })} />
        </Line>
        <Line name="File icons and thumbnails" note="Show the type of each file, and a small picture for images.">
          <Switch name="File icons and thumbnails" on={s.fileIcons} onChange={fileIcons => save({ fileIcons })} />
        </Line>
      </Group>
      <Group title="Pinned clips" icon="pin">
        <Line
          name="Pinned clips"
          note="They stay in view while you scroll. With cards, top is left and bottom is right."
        >
          <Pick
            name="Pinned clips"
            value={s.pinsAt}
            options={{ top: 'Top', bottom: 'Bottom' }}
            onChange={pinsAt => save({ pinsAt })}
          />
        </Line>
        <Line name="Line next to pinned clips">
          <Switch name="Line next to pinned clips" on={s.pinLine} onChange={pinLine => save({ pinLine })} />
        </Line>
      </Group>
    </>
  );
}

function General({ s, save, start }: PageProps) {
  const mac = start.os === 'mac';
  const [allowed, setAllowed] = useState(start.canPaste);
  // You allow it in System Settings, so check again on the way back
  useEffect(() => {
    const check = () => {
      void api.start().then(now => setAllowed(now.canPaste));
    };
    check();
    window.addEventListener('focus', check);
    return () => window.removeEventListener('focus', check);
  }, []);
  return (
    <>
      <Group title="Opening and search" icon="search">
        <Line name="When opening" note="The view is your search, list, type filter and selected clip.">
          <Pick
            name="When opening"
            value={s.onOpen}
            options={{ new: 'Reset view on new item', always: 'Always reset view', keep: 'Keep last view' }}
            onChange={onOpen => save({ onOpen })}
          />
        </Line>
        <Line name="Forgive typos in search" note={'Typing "invocie" still finds "invoice". Exact matches come first.'}>
          <Switch name="Forgive typos in search" on={s.fuzzy} onChange={fuzzy => save({ fuzzy })} />
        </Line>
      </Group>
      <Group title="Pasting" icon="clip">
        <Line name="Paste directly" note="Paste into the app you were using. When off, the clip is only copied.">
          <Switch name="Paste directly" on={s.direct} onChange={direct => save({ direct })} />
        </Line>
        {mac && s.direct && !allowed && (
          <Line name="Accessibility access" note="macOS needs your permission before this app can paste for you.">
            <button className="key" onClick={() => void api.allowPaste().then(setAllowed)}>
              Allow…
            </button>
          </Line>
        )}
        <Line name="When pasting text" note={`${show(`${s.formatKey}+enter`, start.os)} pastes the other way.`}>
          <Pick
            name="When pasting text"
            value={s.pasteAs}
            options={{ original: 'Paste as original text', plain: 'Paste as plain text' }}
            onChange={pasteAs => save({ pasteAs })}
          />
        </Line>
      </Group>
      <Group title="Clipboard and startup" icon="clock">
        <Line name="Check the clipboard every" note="Shorter catches quick copies in a row. Longer uses less energy.">
          <Pick
            name="Check the clipboard every"
            value={String(s.interval)}
            options={[
              ['250', '0.25 seconds'],
              ['500', '0.5 seconds'],
              ['1000', '1 second'],
              ['2000', '2 seconds'],
            ]}
            onChange={v => save({ interval: +v })}
          />
        </Line>
        <Line name="Start at login">
          <Switch name="Start at login" on={s.login} onChange={login => save({ login })} />
        </Line>
        <Line
          name={mac ? 'Show icon in the menu bar' : 'Show icon in the taskbar'}
          note="When hidden, use the shortcut, or open the app again to get to Settings."
        >
          <Switch name="Show icon" on={s.tray} onChange={tray => save({ tray })} />
        </Line>
      </Group>
      <Group title="Settings file" icon="file">
        <SettingsFile save={save} />
      </Group>
      <Group title="Troubleshooting" icon="info">
        <Troubleshooting />
      </Group>
    </>
  );
}

function SettingsFile({ save }: { save: Save }) {
  const [found, setFound] = useState<Imported | null>(null);
  const [bad, setBad] = useState('');
  return (
    <>
      <Line
        name="Export or import"
        note="Move your settings to another computer. The file holds your exclusion rules as readable text, but no clips."
        bad={bad}
      >
        <button className="key" onClick={() => void api.exportSettings()}>
          Export…
        </button>
        <button
          className="key"
          onClick={() => {
            setBad('');
            setFound(null);
            api
              .readSettingsFile()
              .then(setFound)
              .catch(e => setBad(String(e)));
          }}
        >
          Import…
        </button>
      </Line>
      {found && (
        <div className="clear">
          <div className="go">
            <span>
              Replace all your settings?
              {found.deletes > 0 && ` The new limits also delete ${plural(found.deletes, 'clip', 'clips')}.`}
              {found.weaker.length > 0 && ` This makes your privacy weaker. ${found.weaker.join('. ')}.`}
            </span>
            <button
              className={found.deletes || found.weaker.length ? 'danger' : ''}
              onClick={() =>
                void save(found.settings).then(ok => {
                  if (ok) setFound(null);
                })
              }
            >
              {found.deletes ? 'Replace and delete' : 'Replace'}
            </button>
            <button onClick={() => setFound(null)}>Cancel</button>
          </div>
        </div>
      )}
    </>
  );
}

function Troubleshooting() {
  const [log, setLog] = useState<LogState>({ on: false, size: 0 });
  const [bad, setBad] = useState('');
  const run = (p: Promise<LogState | void>) => {
    setBad('');
    p.then(l => {
      if (l) setLog(l);
    }).catch(e => setBad(String(e)));
  };
  useEffect(() => run(api.logState()), []);
  return (
    <>
      <Line
        name="Keep a log"
        note='Turn this on only while you look for a problem, then turn it off. It notes what Clipekho does and when, such as "clip saved" or "paste failed". It never holds your clips, passwords, searches, file names or app names.'
        bad={bad}
      >
        <Switch name="Keep a log" on={log.on} onChange={on => run(api.logTurn(on))} />
      </Line>
      {log.size > 0 && (
        <Line
          name="Log file"
          note={`${sizeOf(log.size)} on this computer. Clipekho never sends it. You can read it before you share it.`}
        >
          <button className="key" onClick={() => run(api.logSave())}>
            Save a copy…
          </button>
          <button className="key" onClick={() => run(api.logDelete())}>
            Delete
          </button>
        </Line>
      )}
    </>
  );
}

function Shortcuts({ s, save, start }: PageProps) {
  const os = start.os;
  const [live, setLive] = useState<string | null>(null);
  const [bad, setBad] = useState<Record<string, string>>({});
  const stop = () => {
    setLive(null);
    void api.recording(false).catch(() => {});
  };
  // Leaving the page mid-recording must bring the global shortcuts back
  useEffect(
    () => () => {
      void api.recording(false).catch(() => {});
    },
    [],
  );
  const row = (a: string) => {
    const name = ACTIONS[a]![0],
      combo = s.keys[a];
    return (
      <div className="row" key={a}>
        <div>
          <b>{name}</b>
          {bad[a] && (
            <p className="err" role="alert">
              {bad[a]}
            </p>
          )}
        </div>
        <button
          className={`key rec ${combo ? '' : 'unset'} ${live === a ? 'live' : ''}`}
          aria-label={`${name}: ${show(combo, os) || 'not set'}. Press to record`}
          onClick={e => {
            e.currentTarget.focus();
            setBad({});
            setLive(a);
            void api.recording(true);
          }}
          onBlur={() => {
            if (live === a) stop();
          }}
          onKeyDown={e => {
            if (live !== a) return;
            e.preventDefault();
            e.stopPropagation();
            if (['Meta', 'Control', 'Alt', 'Shift'].includes(e.key)) return;
            const next = comboOf(e, os),
              why = next === 'escape' ? '' : problem(next, a, s.keys, s.quickKey, os);
            stop();
            if (why) setBad({ [a]: why });
            else if (next !== 'escape') void save({ keys: { ...s.keys, [a]: next } });
          }}
        >
          {live === a ? 'Press keys…' : show(combo, os) || 'Record'}
        </button>
        <button
          className="wipe"
          aria-label={`Remove shortcut for ${name}`}
          style={{ visibility: combo ? 'visible' : 'hidden' }}
          onClick={() => void save({ keys: { ...s.keys, [a]: '' } })}
        >
          <Ico n="x" />
        </button>
      </div>
    );
  };
  const main = ['open', 'reset'],
    rest = Object.keys(ACTIONS).filter(a => !main.includes(a));
  const hold = (opts: Hold[]) =>
    Object.fromEntries(
      opts.map(o => [
        o,
        `Hold ${show(o, os)}${os === 'mac' ? { mod: ' Command', alt: ' Option', shift: ' Shift' }[o] : ''}`,
      ]),
    );
  return (
    <div id="keys">
      <Group title="Open and reset" icon="clip">
        {main.map(row)}
      </Group>
      <Group title="From any app" icon="globe">
        {rest.filter(a => ACTIONS[a]![1]).map(row)}
      </Group>
      <Group title="While the panel is open" icon="preview">
        {rest.filter(a => !ACTIONS[a]![1]).map(row)}
      </Group>
      <Group title="Hold a key" icon="keys">
        <Line name="Quick paste" note="Hold it to see numbers, then press 1 to 9.">
          <Pick
            name="Quick paste"
            value={s.quickKey}
            options={hold(['mod', 'alt'])}
            onChange={quickKey => save({ quickKey, formatKey: s.formatKey === quickKey ? 'shift' : s.formatKey })}
          />
        </Line>
        <Line name="Other paste format" note="Hold it while pasting to switch between original and plain text.">
          <Pick
            name="Other paste format"
            value={s.formatKey}
            options={hold(['shift', 'alt'])}
            onChange={formatKey => save({ formatKey, quickKey: s.quickKey === formatKey ? 'mod' : s.quickKey })}
          />
        </Line>
      </Group>
      <div className="row end">
        <div />
        <button
          className="key"
          onClick={() => {
            const { keys, quickKey, formatKey } = start.defaults;
            setBad({});
            void save({ keys, quickKey, formatKey });
          }}
        >
          Restore defaults
        </button>
      </div>
    </div>
  );
}

const KEEP: Record<string, string> = {
  1: '1 day',
  7: '7 days',
  30: '30 days',
  90: '90 days',
  custom: 'Custom',
  forever: 'Forever',
};
const MAXES = [100, 250, 500, 1000, 2500, 5000];

function History({ s, save }: PageProps) {
  const keep = !s.keep ? 'forever' : s.keep.unit === 'days' && KEEP[s.keep.n] ? String(s.keep.n) : 'custom';
  const max = MAXES.includes(s.max) ? String(s.max) : 'custom';
  return (
    <>
      <Group title="Limits" icon="clock">
        <Limit
          name="Keep clips for"
          note="Pinned clips and clips in a list are never removed."
          mode={keep}
          options={KEEP}
          s={s}
          save={save}
          ask="older than this"
          n={keep === 'custom' ? s.keep!.n : 45}
          unit={keep === 'custom' ? s.keep!.unit : 'days'}
          top={999}
          make={(m, n, unit) => ({
            keep: m === 'forever' ? null : m === 'custom' ? { n, unit: unit! } : { n: +m, unit: 'days' },
          })}
        />
        <Limit
          name="Maximum clips"
          note="The oldest clips go first. Pinned clips and clips in a list don't count."
          mode={max}
          s={s}
          save={save}
          ask="over this limit"
          options={[
            ...MAXES.map(m => [String(m), m.toLocaleString('en-US')] as [string, string]),
            ['custom', 'Custom'],
          ]}
          n={max === 'custom' ? s.max : 10_000}
          top={100_000}
          make={(m, n) => ({ max: m === 'custom' ? n : +m })}
        />
      </Group>
      <Group title="Clear history" icon="trash">
        <Line name="Clear history" note="You choose the period next.">
          <button className="key" onClick={() => void api.dialog('clear')}>
            Clear…
          </button>
        </Line>
      </Group>
    </>
  );
}

interface LimitProps {
  name: string;
  note: string;
  mode: string;
  options: Record<string, string> | [string, string][];
  s: Settings;
  save: Save;
  ask: string;
  n: number;
  unit?: Unit;
  top: number;
  make: (mode: string, n: number, unit?: Unit) => Partial<Settings>;
}
/** Applies at once unless it would delete clips. Then it asks first. */
function Limit({ name, note, mode, options, s, save, ask, n, unit, top, make }: LimitProps) {
  const [next, setNext] = useState({ mode, n, unit });
  const [doomed, setDoomed] = useState(0);
  const [done, setDone] = useState('');
  const valid = next.mode !== 'custom' || (Number.isInteger(next.n) && next.n >= 1 && next.n <= top);
  const change = async (p: Partial<typeof next>) => {
    const v = { ...next, ...p };
    setNext(v);
    setDoomed(0);
    setDone('');
    if (v.mode === 'custom' && !(Number.isInteger(v.n) && v.n >= 1 && v.n <= top)) return;
    const part = make(v.mode, v.n, v.unit),
      count = await api.wouldTrim({ ...s, ...part });
    if (count) setDoomed(count);
    else void save(part);
  };
  return (
    <>
      <Line name={name} note={note}>
        <Pick name={name} value={next.mode} options={options} onChange={m => void change({ mode: m })} />
      </Line>
      <div className="clear">
        {next.mode === 'custom' && (
          <input
            type="number"
            min={1}
            max={top}
            step={1}
            aria-label={`${name}, number`}
            value={Number.isNaN(next.n) ? '' : next.n}
            onChange={e => void change({ n: e.target.valueAsNumber })}
          />
        )}
        {next.mode === 'custom' && next.unit && (
          <Pick
            name="Unit"
            value={next.unit}
            options={{ hours: 'hours', days: 'days', weeks: 'weeks', months: 'months' }}
            onChange={u => void change({ unit: u })}
          />
        )}
        {!valid && (
          <div className="go">
            <span>Enter a whole number from 1 to {top.toLocaleString('en-US')}.</span>
          </div>
        )}
        {doomed > 0 && (
          <div className="go">
            <span>
              {plural(doomed, 'clip is', 'clips are')} {ask}.
            </span>
            <button
              className="danger"
              onClick={() =>
                void save(make(next.mode, next.n, next.unit)).then(ok => {
                  if (ok) {
                    setDone(`Deleted ${plural(doomed, 'clip', 'clips')}`);
                    setDoomed(0);
                  }
                })
              }
            >
              Apply and delete
            </button>
            <button
              onClick={() => {
                setNext({ mode, n, unit });
                setDoomed(0);
              }}
            >
              Cancel
            </button>
          </div>
        )}
        {(done || (next.mode === 'unlimited' && !doomed)) && (
          <div className="go">
            <span>{done || 'A very large history uses more memory and disk space.'}</span>
          </div>
        )}
      </div>
    </>
  );
}

const TABS = { other: 'General rules', apps: 'By app', type: 'By type', content: 'By content' };
function ExclusionsPage({ s, save, start }: PageProps) {
  const [tab, setTab] = useState<keyof typeof TABS>('other');
  const e = s.exclusions,
    put = (p: Partial<Exclusions>) => save({ exclusions: { ...e, ...p } });
  return (
    <>
      <div className="seg" role="tablist">
        {(Object.keys(TABS) as (keyof typeof TABS)[]).map(t => (
          <button key={t} role="tab" aria-selected={t === tab} onClick={() => setTab(t)}>
            {TABS[t]}
          </button>
        ))}
      </div>
      {tab === 'apps' && <ByApp e={e} put={put} />}
      {tab === 'type' && <ByType e={e} put={put} />}
      {tab === 'content' && <ByContent e={e} put={put} />}
      {tab === 'other' && <OtherRules e={e} put={put} mac={start.os === 'mac'} />}
    </>
  );
}
interface ExProps {
  e: Exclusions;
  put: (p: Partial<Exclusions>) => Promise<boolean>;
}

function Rules<T extends { name: string; on: boolean }>({
  all,
  put,
  extra,
}: {
  all: T[];
  put: (all: T[]) => void;
  extra?: (r: T) => React.ReactNode;
}) {
  return (
    <div className="rules">
      {all.map((r, i) => (
        <div className="rule" key={i}>
          <input
            type="checkbox"
            aria-label={`Use rule ${r.name}`}
            checked={r.on}
            onChange={x => put(all.map((o, n) => (n === i ? { ...o, on: x.target.checked } : o)))}
          />
          <div>
            <b>{r.name}</b>
            {extra?.(r)}
          </div>
          <button aria-label={`Remove ${r.name}`} onClick={() => put(all.filter((_, n) => n !== i))}>
            <Ico n="x" />
          </button>
        </div>
      ))}
      {!all.length && <div className="rule">No rules yet</div>}
    </div>
  );
}

function ByApp({ e, put }: ExProps) {
  const [apps, setApps] = useState<{ id: string; name: string }[]>([]);
  const [pick, setPick] = useState('');
  useEffect(() => {
    void api.runningApps().then(setApps);
  }, []);
  const left = apps.filter(a => !e.apps.some(x => x.id.toLowerCase() === a.id.toLowerCase())),
    chosen = left.find(a => a.id === pick) ?? left[0];
  return (
    <>
      <p className="note">Nothing is saved while one of these apps is in front. To add an app, open it first.</p>
      <Rules all={e.apps} put={a => void put({ apps: a })} />
      <form
        className="add"
        onSubmit={x => {
          x.preventDefault();
          if (chosen) void put({ apps: [...e.apps, { ...chosen, on: true }] });
        }}
      >
        <Pick name="App" value={chosen?.id ?? ''} options={left.map(a => [a.id, a.name])} onChange={setPick} />
        <button disabled={!chosen}>Add app</button>
      </form>
    </>
  );
}

function ByType({ e, put }: ExProps) {
  const [text, setText] = useState('');
  const [bad, setBad] = useState('');
  const [name, setName] = useState('');
  const [hit, setHit] = useState<string | null>(null);
  useEffect(() => {
    void api.whichPattern(e.files, name).then(setHit);
  }, [name, e.files]);
  const add = async () => {
    try {
      // Commas only, because file names can contain spaces
      const all = await Promise.all(
        (text.trim() ? text.split(/[,;]/).filter(x => x.trim()) : ['']).map(api.tidyPattern),
      );
      const files = [...e.files];
      for (const g of all) if (!files.some(f => f.toLowerCase() === g.toLowerCase())) files.push(g);
      if (await put({ files })) {
        setText('');
        setBad('');
      }
    } catch (x) {
      setBad(String(x));
    }
  };
  return (
    <>
      <Group>
        <p className="note">Never save copied files with these names or extensions. Use * for any text.</p>
        <div className="chips">
          {e.files.map(f => (
            <button
              key={f}
              aria-label={`Remove ${f}`}
              onClick={() => void put({ files: e.files.filter(x => x !== f) })}
            >
              {f}
              <Ico n="x" />
            </button>
          ))}
          {!e.files.length && <span>No file types excluded</span>}
        </div>
        <form
          className="add"
          onSubmit={x => {
            x.preventDefault();
            void add();
          }}
        >
          <input
            placeholder="*.jpg, *.png, draft-*"
            aria-label="File types to exclude"
            spellCheck={false}
            value={text}
            onChange={x => setText(x.target.value)}
          />
          <button>Add</button>
          {bad && (
            <p className="bad" role="alert">
              {bad}
            </p>
          )}
        </form>
        {e.files.length > 0 && (
          <div className="add">
            <input
              placeholder="Try a file name, such as Photo.JPG"
              aria-label="Try a file name"
              spellCheck={false}
              value={name}
              onChange={x => setName(x.target.value)}
            />
            <span id="ex-result" role="status">
              {name.trim() && (hit ? `Skipped by ${hit}` : 'Saved')}
            </span>
          </div>
        )}
      </Group>
      <Group>
        <p className="note">
          Never save these types at all. Use Images for pictures copied from a web page, because they have no file name.
        </p>
        <div className="chips">
          {KINDS.map(([k, n]) => (
            <button
              key={k}
              className="kind"
              aria-pressed={e.kinds.includes(k)}
              onClick={() => void put({ kinds: e.kinds.includes(k) ? e.kinds.filter(x => x !== k) : [...e.kinds, k] })}
            >
              {n}
            </button>
          ))}
        </div>
      </Group>
    </>
  );
}

const TYPES: Record<RuleKind, [string, string]> = {
  path: ['Folder path', '~/Downloads/Private'],
  text: ['Text contains', 'confidential'],
  regex: ['Text pattern (regex)', '^\\d{6}$'],
  format: ['Clipboard type', 'com.example.type'],
};
function ByContent({ e, put }: ExProps) {
  const [kind, setKind] = useState<RuleKind>('path');
  const [name, setName] = useState('');
  const [value, setValue] = useState('');
  return (
    <>
      <p className="note">Skip clips by folder, text, or clipboard type. This also works for apps in the background.</p>
      <Rules
        all={e.content}
        put={c => void put({ content: c })}
        extra={r => (
          <>
            <small>{TYPES[r.kind][0]}</small>
            <code>{r.value}</code>
          </>
        )}
      />
      <form
        className="add"
        onSubmit={x => {
          x.preventDefault();
          void put({
            content: [...e.content, { on: true, name: name.trim() || TYPES[kind][0], kind, value: value.trim() }],
          }).then(ok => {
            if (ok) {
              setName('');
              setValue('');
            }
          });
        }}
      >
        <Pick
          name="Rule type"
          value={kind}
          options={Object.fromEntries(Object.entries(TYPES).map(([k, [n]]) => [k, n]))}
          onChange={setKind}
        />
        <input placeholder="Name" aria-label="Rule name" value={name} onChange={x => setName(x.target.value)} />
        <input
          id="ex-value"
          aria-label="Value to match"
          spellCheck={false}
          placeholder={TYPES[kind][1]}
          value={value}
          onChange={x => setValue(x.target.value)}
        />
        <button>Add rule</button>
      </form>
    </>
  );
}

function OtherRules({ e, put, mac }: ExProps & { mac: boolean }) {
  const o = e.other,
    set = (p: Partial<typeof o>) => void put({ other: { ...o, ...p } });
  return (
    <>
      <p className="note">Clips that match a switched-on rule are not saved.</p>
      <Group title="Marked by apps" icon="block">
        <Line name="Temporary clips" note="Marked as temporary or created by a tool, not by you.">
          <Switch name="Temporary clips" on={o.transient} onChange={transient => set({ transient })} />
        </Line>
        {mac && (
          <Line name="Clips from other devices" note="Copied on your iPhone, iPad or another Mac.">
            <Switch name="Clips from other devices" on={o.remote} onChange={remote => set({ remote })} />
          </Line>
        )}
      </Group>
      <Group title="Text and size" icon="text">
        <Line name="Blank text" note="Only spaces or empty lines.">
          <Switch name="Blank text" on={o.blank} onChange={blank => set({ blank })} />
        </Line>
        <Line name="Text shorter than">
          <Pick
            name="Text shorter than"
            value={String(o.min)}
            options={[
              ['0', 'No limit'],
              ['2', '2 characters'],
              ['3', '3 characters'],
              ['5', '5 characters'],
            ]}
            onChange={v => set({ min: +v })}
          />
        </Line>
        <Line name="Clips larger than">
          <Pick
            name="Clips larger than"
            value={String(o.max)}
            options={[
              ['10', '10 MB'],
              ['50', '50 MB'],
              ['200', '200 MB'],
              ['0', 'No limit'],
            ]}
            onChange={v => set({ max: +v })}
          />
        </Line>
      </Group>
    </>
  );
}

const SECRET_TIMES: [Settings['secrets'], string][] = [
  ['one', 'Delete after 1 min'],
  ['two', 'Delete after 2 min'],
  ['three', 'Delete after 3 min'],
  ['five', 'Delete after 5 min'],
  ['minutes', 'Delete after 10 min'],
  ['hour', 'Delete after 1 hour'],
  ['custom', 'Custom'],
  ['never', 'Never save'],
];
const MINUTES: Partial<Record<Settings['secrets'], number>> = {
  one: 1,
  two: 2,
  three: 3,
  five: 5,
  minutes: 10,
  hour: 60,
};

/** Saves a privacy change. When it would delete saved clips, it asks first. */
function useConfirmed(s: Settings, save: Save) {
  const [pending, setPending] = useState<{ part: Partial<Settings>; count: number } | null>(null);
  const change = async (part: Partial<Settings>) => {
    setPending(null);
    const count = await api.wouldTrim({ ...s, ...part });
    if (count) setPending({ part, count });
    else void save(part);
  };
  const ask = pending && (
    <div className="clear">
      <div className="go">
        <span>{plural(pending.count, 'clip', 'clips')} will be deleted.</span>
        <button
          className="danger"
          onClick={() =>
            void save(pending.part).then(ok => {
              if (ok) setPending(null);
            })
          }
        >
          Apply and delete
        </button>
        <button onClick={() => setPending(null)}>Cancel</button>
      </div>
    </div>
  );
  return { shown: { ...s, ...pending?.part }, change, ask };
}

/** What each option catches, with the part that gets hidden marked. The core's tests check these. */
function Samples({ id }: { id: string }) {
  const all = (examples as unknown as Record<string, [string, string[], string][]>)[id]!;
  return (
    <div className="samples">
      <div role="tooltip">
        {all.map(([before, secret, after]) => (
          <code className="sample" key={before + after}>
            {before}
            <mark>{secret.join('')}</mark>
            {after}
          </code>
        ))}
      </div>
    </div>
  );
}

function SecretTime({ s, save }: Pick<PageProps, 's' | 'save'>) {
  const { shown, change, ask } = useConfirmed(s, save);
  const [n, setN] = useState(String(s.secretsMinutes));
  const pick = (secrets: Settings['secrets']) => {
    // Custom starts where you were, so picking it deletes nothing by surprise
    const secretsMinutes = secrets === 'custom' ? (MINUTES[s.secrets] ?? s.secretsMinutes) : s.secretsMinutes;
    setN(String(secretsMinutes));
    void change({ secrets, secretsMinutes });
  };
  // Not on every key: "30" passes through "3", which would delete too early
  const commit = () => {
    if (+n !== s.secretsMinutes) void change({ secrets: 'custom', secretsMinutes: Number.isInteger(+n) ? +n : 0 });
  };
  return (
    <>
      <Line
        name="How long to keep hidden clips"
        note="Hidden clips show dots for the secret part, or for all of it. You can still paste them. This covers everything set to Mask below, and some password manager clips. If Clipekho is closed, they go when it starts again."
      >
        <Pick name="Secrets" value={shown.secrets} options={SECRET_TIMES} onChange={pick} />
        {shown.secrets === 'custom' && (
          <>
            <input
              type="number"
              min={1}
              max={1440}
              aria-label="Minutes"
              value={n}
              onChange={e => setN(e.target.value)}
              onBlur={commit}
              onKeyDown={e => {
                if (e.key === 'Enter') commit();
              }}
            />
            <span>min</span>
          </>
        )}
      </Line>
      {ask}
    </>
  );
}

// The same ids as in the core's formats.rs
const FORMAT_GROUPS: [type: string, icon: string, formats: [id: string, name: string, example: string][]][] = [
  ['Cards', 'card', [['card', 'Card number', 'A payment card number.']]],
  [
    'Passwords',
    'lock',
    [
      [
        'link_password',
        'Password in a link',
        'A web or database address with the password inside, like "://name:password@…".',
      ],
      ['connection', 'Connection string', 'Database settings that include "Password=…".'],
      ['curl_user', 'Password in a curl command', 'A terminal command with "-u name:password".'],
      [
        'assignment',
        'Password or secret value',
        'Lines like "password=…" or "secret: …". It may also catch ordinary code.',
      ],
    ],
  ],
  [
    'Keys and tokens',
    'key',
    [
      ['api_key', 'API key or token', 'Keys for AWS, GitHub, Slack, Google, OpenAI or Stripe, and login tokens.'],
      ['private_key', 'Private key', 'A private key block, used for SSH and certificates.'],
      ['gitlab', 'GitLab token', 'A GitLab access key, starting with "glpat-".'],
      ['package', 'Package registry token', 'Keys for publishing to npm or PyPI.'],
      ['cloud', 'Cloud token', 'Keys for Azure, DigitalOcean, Databricks, Vault or Doppler.'],
      ['messaging', 'Messaging or shop token', 'Keys for Slack webhooks, SendGrid, Twilio, Telegram or Shopify.'],
      [
        'work_tools',
        'Work tool token',
        'Keys for Atlassian, Linear, Notion, Postman, Grafana, New Relic or Hugging Face.',
      ],
      ['key_files', 'Secret key', 'A password manager Secret Key or an "age" encryption key.'],
    ],
  ],
  [
    'Web requests',
    'globe',
    [
      ['auth_header', 'Authorization header', 'A sign-in line from a web request, like "Authorization: Bearer …".'],
      ['bearer', 'Bearer token', 'A long sign-in code that follows the word "Bearer".'],
      ['api_header', 'API key header', 'A request line that carries a key, like "x-api-key: …".'],
      ['cookie', 'Cookie', 'A browser cookie, which can keep someone signed in.'],
    ],
  ],
];
// These are masked unless you choose otherwise, like in the core
const MASKED = ['api_key', 'private_key', 'card'];

function Formats({ s, save }: Pick<PageProps, 's' | 'save'>) {
  const { shown, change, ask } = useConfirmed(s, save);
  const [last, setLast] = useState('');
  return (
    <div className="formats">
      <p className="note">
        Choose what happens when you copy one of these. It also applies to clips you already saved.
        <br />
        <b>Off</b>: save it like normal text.
        <br />
        <b>Mask</b>: hide it, and delete it after the time above. For saved clips, that time starts when you choose
        Mask.
        <br />
        <b>Don't save</b>: never keep it.
      </p>
      {FORMAT_GROUPS.map(([type, icon, formats]) => (
        <Group key={type} title={type} icon={icon}>
          {formats.map(([id, name, example]) => (
            <Fragment key={id}>
              <Line name={name} note={example}>
                <Pick
                  name={name}
                  value={shown.formats[id] ?? (MASKED.includes(id) ? 'mask' : 'off')}
                  options={{ off: 'Off', mask: 'Mask', skip: "Don't save" }}
                  onChange={a => {
                    setLast(id);
                    void change({ formats: { ...s.formats, [id]: a } });
                  }}
                />
              </Line>
              <Samples id={id} />
              {last === id && ask}
            </Fragment>
          ))}
        </Group>
      ))}
    </div>
  );
}

function Privacy({ s, save, start }: PageProps) {
  return (
    <>
      <Group title="Security" icon="check">
        <Line
          name="Encryption"
          note={`Every clip is encrypted. The key is in ${start.os === 'mac' ? 'your Keychain' : 'Windows Credential Manager'}.`}
        >
          <Ico n="lock" />
        </Line>
        <Line
          name="Network"
          note="Only used to check GitHub for updates, as set under Updates. Links open in your browser only when you click one."
        >
          <Ico n="check" />
        </Line>
        <Line
          name="Hide during screen sharing"
          note="Other people don't see Clipekho when you share your screen. It also stays out of recordings and screenshots. Your system may not stop every app."
        >
          <Switch
            name="Hide during screen sharing"
            on={s.hideFromCapture}
            onChange={hideFromCapture => save({ hideFromCapture })}
          />
        </Line>
        {start.damaged > 0 && (
          <Line
            name="Damaged clips"
            note={`${plural(start.damaged, 'clip', 'clips')} could not be opened and ${start.damaged === 1 ? 'is' : 'are'} not shown.`}
          />
        )}
      </Group>
      <Group title="Hidden clips" icon="eye-off">
        <SecretTime s={s} save={save} />
        <Line
          name="Skip private clips"
          note="Copies an app marks as sensitive, so clipboard tools don't keep them. Password managers do this. Some password manager clips are saved masked even when this is on."
        >
          <Switch
            name="Private clips"
            on={s.exclusions.other.concealed}
            onChange={concealed =>
              save({ exclusions: { ...s.exclusions, other: { ...s.exclusions.other, concealed } } })
            }
          />
        </Line>
      </Group>
      <Formats s={s} save={save} />
    </>
  );
}

function About({ start }: PageProps) {
  const link = (text: string, page: Site) => (
    <button className="key" onClick={() => void api.openPage(page)}>
      {text}
    </button>
  );
  return (
    <>
      <Group>
        <Line name="Clipekho" note={`Version ${start.version}`}>
          <img alt="" src={logo} width={44} height={44} />
        </Line>
        <Line
          name="Private by default"
          note="Clipekho encrypts every clip and never sends your clips anywhere. No account, no tracking."
        >
          <Ico n="lock" />
        </Line>
        <Line name="Author" note="Eniz Karadzha" />
        <Line name="Open source" note="Free software under GPL-3.0. It comes with no warranty.">
          {link('Source code', 'repo')}
        </Line>
        <Line name="Support the project" note="Donations help keep it going.">
          {link('Sponsor', 'sponsor')}
        </Line>
      </Group>
    </>
  );
}

function Updates({ s, save, start, asked }: PageProps) {
  // The Windows installer closes the app, so it never runs by itself
  const win = start.os === 'windows';
  const [status, setStatus] = useState('Not checked yet');
  const [next, setNext] = useState<string | null>(null);
  const fail = (e: unknown) => setStatus(String(e));
  const check = () => {
    setStatus('Checking…');
    api
      .checkUpdates()
      .then(v => {
        setNext(v);
        setStatus(v ? `Version ${v} is available` : 'Up to date');
      })
      .catch(fail);
  };
  useEffect(() => {
    if (asked) check();
  }, [asked]);
  return (
    <>
      <Group>
        <Line
          name="Install updates"
          note={`From GitHub releases. ${win ? '"Tell me first" checks' : 'The last two choices check'} once a day.`}
        >
          <Pick
            name="Install updates"
            value={win && s.updates === 'auto' ? 'ask' : s.updates}
            options={
              win
                ? { off: 'Only when I check', ask: 'Tell me first' }
                : { off: 'Only when I check', ask: 'Ask me first', auto: 'Automatically' }
            }
            onChange={updates => save({ updates })}
          />
        </Line>
        <Line name={`Version ${start.version}`} note={status}>
          <button className="key" onClick={check}>
            Check now
          </button>
        </Line>
        {next && (
          <Line name={`Clipekho ${next}`} note="The update is checked against its signature before it installs.">
            <button
              className="key"
              onClick={() => {
                setStatus('Installing…');
                api.installUpdate().catch(fail);
              }}
            >
              Install and restart
            </button>
          </Line>
        )}
      </Group>
    </>
  );
}
