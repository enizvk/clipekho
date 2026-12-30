import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  api,
  opacityOf,
  type Kind,
  type List,
  type MenuItem,
  type Page,
  type Row,
  type Settings,
  type Start,
} from './api';
import { Body, Foot, Item, Preview } from './Clip';
import { rowHeight, windowOf } from './format';
import { ACTIONS, comboOf, holds, keyOf, show } from './keys';
import { clipMenu, filterMenu, KINDS, optionsMenu } from './menus';
import { placesOf, slide, useLinger } from './motion';
import { Ico, vars } from './ui';

const PAGE = 200;
const UNDO_MS = 5000;
/** shelf.css was drawn at this size. Every text size there adds --more. */
const BASE = 13;
const ENTER_MS = 600;

export function Shelf({ start }: { start: Start }) {
  const os = start.os;
  const [s, setS] = useState(start.settings);
  const [lists, setLists] = useState<List[]>(start.lists);
  const [text, setText] = useState('');
  const [list, setList] = useState<number | null>(null);
  const [kind, setKind] = useState<Kind | null>(null);
  const [page, setPage] = useState<Page>({ pins: [], clips: [], total: 0 });
  const [sel, setSel] = useState<number | null>(null);
  const [wide, setWide] = useState(false);
  const [held, setHeld] = useState(false);
  const [undo, setUndo] = useState(false);
  const [gone, setGone] = useState<number | null>(null);
  const [fresh, setFresh] = useState<number | null>(null);
  const [entering, setEntering] = useState(false);
  const [error, setError] = useState('');
  const [now, setNow] = useState(Date.now);
  const search = useRef<HTMLInputElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const cards = s.style === 'cards';

  const view = s.pinsAt === 'top' ? [...page.pins, ...page.clips] : [...page.clips, ...page.pins];
  const at = Math.max(
    0,
    view.findIndex(c => c.id === sel),
  );
  const current = view[at];
  const previewing = cards ? wide : s.preview;
  const showPane = useLinger(!cards && s.preview, 260);

  // Event handlers live as long as the window, so they read the latest state from here
  const live = useRef({ s, text, list, kind, page, sel, newest: 0 });
  Object.assign(live.current, { s, text, list, kind, page, sel });

  const fail = useCallback((e: unknown) => {
    setError(String(e));
    setTimeout(() => setError(''), 4000);
  }, []);
  const save = useCallback((p: Partial<Settings>) => api.setSettings(p).catch(fail), [fail]);

  // Where the clips were before the last change. Skipped while they rise in after opening.
  const clips = useRef<HTMLDivElement>(null),
    before = useRef<ReturnType<typeof placesOf>>(null),
    rising = useRef(0);
  useLayoutEffect(() => {
    if (clips.current && before.current) slide(clips.current, before.current);
    before.current = null;
  }, [page]);
  const enter = useCallback(() => {
    rising.current = Date.now() + ENTER_MS;
    setEntering(true);
    setTimeout(() => {
      if (Date.now() >= rising.current - 20) setEntering(false);
    }, ENTER_MS);
  }, []);
  const shown = useRef(s.style);
  useEffect(() => {
    if (shown.current !== s.style) {
      shown.current = s.style;
      enter();
    }
  }, [s.style, enter]);

  const turn = useRef(0);
  /** `keep` holds the selection. Without it, the newest unpinned clip is selected, or the first search hit. */
  const load = useCallback(async (keep: boolean) => {
    const me = ++turn.current,
      l = live.current;
    const p = await api.query(
      { text: l.text, list: l.list, kind: l.kind },
      0,
      Math.max(PAGE, keep ? l.page.clips.length : 0),
    );
    if (me !== turn.current) return; // a newer search is on its way
    const all = [...p.pins, ...p.clips];
    const top = Math.max(0, ...p.clips.slice(0, 1).map(c => c.at));
    if (keep && l.newest && top > l.newest && p.clips[0]) setFresh(p.clips[0].id);
    l.newest = Math.max(l.newest, top);
    setNow(Date.now());
    if (clips.current && Date.now() > rising.current) before.current = placesOf(clips.current);
    setPage(p);
    if (!keep || !all.some(c => c.id === live.current.sel)) {
      // The clip that took the place of a deleted one, if any
      const old = keep ? [...l.page.pins, ...l.page.clips].findIndex(c => c.id === live.current.sel) : -1;
      const first = l.text && l.s.pinsAt === 'top' ? all[0] : (p.clips[0] ?? p.pins[0]);
      setSel((old >= 0 ? all[Math.min(old, all.length - 1)] : first)?.id ?? null);
    }
  }, []);

  useEffect(() => {
    track.current?.scrollTo(0, 0);
    void load(false).catch(fail);
  }, [text, list, kind, load, fail]);

  const more = useRef(false);
  const loadMore = async () => {
    if (more.current || page.clips.length >= page.total) return;
    more.current = true;
    const me = turn.current;
    try {
      const p = await api.query({ text, list, kind }, page.clips.length, PAGE);
      if (me === turn.current)
        setPage(o => ({ ...o, clips: [...o.clips, ...p.clips.filter(c => !o.clips.some(x => x.id === c.id))] }));
    } finally {
      more.current = false;
    }
  };

  const reset = useCallback(() => {
    setText('');
    setList(null);
    setKind(null);
    setWide(false);
    Object.assign(live.current, { text: '', list: null, kind: null });
    track.current?.scrollTo(0, 0);
    void load(false);
  }, [load]);

  const togglePreview = () => {
    if (cards) setWide(!wide);
    else void save({ preview: !s.preview });
  };
  const stepList = (d: number) => {
    const ids = [null, ...lists.map(l => l.id)];
    setList(ids[(ids.indexOf(list) + d + ids.length) % ids.length]!);
  };
  const select = (i: number) => {
    const c = view[Math.max(0, Math.min(view.length - 1, i))];
    if (c && c.id !== sel) {
      setSel(c.id);
      setWide(false);
    }
  };
  const paste = (c: Row | undefined, other: boolean) => {
    if (c) void api.paste(c.id, (s.pasteAs === 'plain') !== other).catch(fail);
  };
  const undoTimer = useRef(0);
  const remove = (c: Row) => {
    setGone(c.id);
    // Let the clip fold away first
    setTimeout(() => {
      void api
        .remove(c.id)
        .then(() => {
          setUndo(true);
          clearTimeout(undoTimer.current);
          undoTimer.current = window.setTimeout(() => setUndo(false), UNDO_MS);
        })
        .catch(fail)
        .finally(() => setGone(null));
    }, 200);
  };
  const restore = () => {
    setUndo(false);
    void api.restore().catch(fail);
    search.current?.focus();
  };
  const openMenu = (items: MenuItem[]) => {
    setHeld(false);
    void api.menu(items).catch(fail);
  };
  const openClipMenu = async (c: Row) => {
    setSel(c.id);
    live.current.sel = c.id;
    const file = c.kind === 'file',
      text = !file && c.kind !== 'image';
    const [openers, safe] = await Promise.all([
      file ? api.openers(c.id).catch(() => null) : null,
      text ? api.safeText(c.id).catch(() => null) : null,
    ]);
    openMenu(clipMenu(c, s, lists, os, openers, safe?.count));
  };

  const run = (id: string) => {
    const [what, arg = ''] = id.split(':');
    const c = view.find(x => x.id === live.current.sel) ?? current;
    const plain = s.pasteAs === 'plain';
    const general: Record<string, () => void> = {
      reset,
      prev: () => stepList(-1),
      next: () => stepList(1),
      filter: () => openMenu(filterMenu(kind)),
      kind: () => setKind((arg || null) as Kind | null),
      style: () => void save({ style: (arg || (cards ? 'list' : 'cards')) as Settings['style'] }),
      dense: () => void save({ dense: !s.dense }),
      ontop: () => void save({ onTop: !s.onTop }),
      pause: () => void save({ paused: !s.paused }),
      settings: () => void api.openSettings(),
      clear: () => void api.dialog('clear'),
      droplist: () => {
        setList(null);
        void api.removeList(+arg).catch(fail);
      },
    };
    if (general[what!]) return general[what!]!();
    if (!c) return;
    (
      ({
        // The preview has more room, so it goes first
        peek: () =>
          (
            document.querySelector<HTMLElement>('.shelf .reveal') ??
            document.querySelector<HTMLElement>('.shelf [aria-selected="true"] .peek')
          )?.click(),
        paste: () => void api.paste(c.id, arg ? arg === 'plain' : plain).catch(fail),
        copy: () => void api.copy(c.id, arg ? arg === 'plain' : plain).catch(fail),
        safe: () => void api.pasteSafe(c.id).catch(fail),
        imagetext: () => void api.copyImageText(c.id).catch(fail),
        open: () => void api.openLink(c.id).catch(fail),
        reveal: () => void api.reveal(c.id).catch(fail),
        with: () => void api.openWith(c.id, id.slice('with:'.length)).catch(fail),
        save: () => {
          if (c.kind !== 'file' && !c.secret) void api.saveFile(c.id).catch(fail);
        },
        title: () => void api.dialog(`title/${c.id}`),
        edit: () => {
          if (c.kind !== 'image' && c.kind !== 'file' && !c.secret) void api.dialog(`edit/${c.id}`);
        },
        pin: () => void api.togglePin(c.id).catch(fail),
        menu: () => void openClipMenu(c),
        del: () => remove(c),
        list: () => void api.setList(c.id, c.list === +arg ? null : +arg).catch(fail),
        newlist: () => void api.dialog(`list/${c.id}`),
        exclude: () =>
          void save({
            exclusions: {
              ...s.exclusions,
              apps: [
                ...s.exclusions.apps.filter(a => a.id !== c.appId),
                { id: c.appId!, name: c.app ?? c.appId!, on: true },
              ],
            },
          }),
      }) as Record<string, () => void>
    )[what!]?.();
  };
  const runRef = useRef(run);
  runRef.current = run;

  useEffect(() => {
    const stops = [
      listen('clips', () => {
        void load(true).catch(fail);
        void api.lists().then(setLists);
      }),
      listen<Settings>('settings', e => setS(e.payload)),
      listen<string>('menu', e => {
        runRef.current(e.payload);
        search.current?.focus();
      }),
      listen<{ reset: boolean }>('open', e => {
        enter();
        if (e.payload.reset) reset();
        else void load(true);
        setHeld(false);
        setFresh(null);
        search.current?.focus();
        search.current?.select(); // typing replaces a kept search
      }),
    ];
    return () => {
      for (const p of stops) void p.then(f => f());
    };
  }, [load, reset, fail, enter]);

  // Ages and countdowns
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, []);

  const onKey = (e: KeyboardEvent) => {
    const k = keyOf(e),
      chord = holds(e, 'mod', os) || e.altKey || e.ctrlKey;
    setHeld(holds(e, s.quickKey, os));
    if (e.isComposing) return;
    const go = (f: () => void) => {
      e.preventDefault();
      f();
    };
    const combo = comboOf(e, os),
      action = Object.keys(ACTIONS).find(a => s.keys[a] && s.keys[a] === combo);
    if (action && !ACTIONS[action]![1]) return go(() => run(action));
    if (k === 'escape')
      return go(() => {
        if (text) setText('');
        else void api.hide();
      });
    // A focused button keeps its own Enter and Space
    if (document.activeElement?.tagName === 'BUTTON' && (k === 'enter' || k === ' ')) return;
    if (k === 'enter') return go(() => paste(current, holds(e, s.formatKey, os)));
    if (k === ' ' && !text && !chord) return go(togglePreview);
    const [next, prev, fwd, back] = cards
      ? ['arrowright', 'arrowleft', 'arrowdown', 'arrowup']
      : ['arrowdown', 'arrowup', 'arrowright', 'arrowleft'];
    // With a search typed, the arrows along the text still move the cursor in list style
    if (!chord && !e.shiftKey) {
      if (k === next) return go(() => select(at + 1));
      if (k === prev) return go(() => select(at - 1));
      if (!(text && !cards)) {
        if (k === fwd) return go(() => stepList(1));
        if (k === back) return go(() => stepList(-1));
      }
    }
    if (combo === 'mod+z' && undo) return go(restore);
    const input = search.current;
    if (combo === 'mod+c' && current && input?.selectionStart === input?.selectionEnd && !String(getSelection()))
      return go(() => run('copy'));
    if (holds(e, s.quickKey, os) && k >= '1' && k <= '9' && view[+k - 1])
      return go(() => paste(view[+k - 1], holds(e, s.formatKey, os)));
  };
  const keyRef = useRef(onKey);
  keyRef.current = onKey;
  useEffect(() => {
    const down = (e: KeyboardEvent) => keyRef.current(e);
    const up = (e: KeyboardEvent) => {
      if (!holds(e, live.current.s.quickKey, os)) setHeld(false);
    };
    const out = () => setHeld(false);
    addEventListener('keydown', down);
    addEventListener('keyup', up);
    addEventListener('blur', out);
    return () => {
      removeEventListener('keydown', down);
      removeEventListener('keyup', up);
      removeEventListener('blur', out);
    };
  }, [os]);

  const filterName = KINDS.find(([k]) => k === kind)?.[1];
  const hints: [string | undefined, string][] = [
    ['enter', 'Paste'],
    [`${s.formatKey}+enter`, s.pasteAs === 'plain' ? 'Original' : 'Plain text'],
    [' ', 'Preview'],
    [s.keys.reset, 'Reset view'],
    [current?.secret ? s.keys.peek : undefined, 'Reveal'],
    [s.keys.pin, 'Pin'],
    [s.keys.menu, 'Menu'],
    [s.keys.del, 'Delete'],
  ];
  const nodes = (rows: Row[], from: number) =>
    rows.map((c, i) => {
      const n = from + i,
        list = lists.find(l => l.id === c.list),
        num = n < 9 ? n + 1 : undefined,
        on = c.id === current?.id;
      const extra = `${gone === c.id ? 'gone' : ''} ${fresh === c.id ? 'fresh' : ''}`;
      const props = {
        role: 'option',
        'aria-selected': on,
        'data-id': c.id,
        style: vars({ '--i': Math.min(n, 9) }),
        onClick: () => {
          setSel(c.id);
          if (c.id !== sel) setWide(false);
        },
        onDoubleClick: () => paste(c, false),
        onContextMenu: () => void openClipMenu(c),
      };
      return cards ? (
        <div key={c.id} className={`card ${on && wide ? 'wide' : ''} ${extra}`} {...props}>
          <Body c={c} os={os} full={on && wide} icons={s} />
          <Foot icons={s} c={c} os={os} n={num} list={list} now={now} />
        </div>
      ) : (
        <div key={c.id} className={`item ${extra}`} {...props}>
          <Item icons={s} find={text} c={c} os={os} n={num} list={list} now={now} />
        </div>
      );
    });

  const top = s.pinsAt === 'top';
  return (
    <section
      className={`shelf ${entering ? 'entering' : ''} ${held ? 'mod' : ''}`}
      style={vars({
        '--more': `${s.fontSize - BASE}px`,
        '--row': `${rowHeight(s.fontSize, s.dense, s.appNames)}px`,
        '--opacity': `${s.frosted ? opacityOf(s, os) : 100}%`,
        ...(s.font && { '--font': `"${s.font}", system-ui, sans-serif` }),
      })}
      data-open="true"
      data-frosted={s.frosted}
      data-pins={s.pinsAt}
      data-line={s.pinLine}
      data-style={s.style}
      data-dense={s.dense}
      data-names={s.appNames}
      data-preview={previewing}
      data-tabs={lists.length > 0}
      aria-label="Clipboard history"
    >
      <div
        className="bar"
        onPointerDown={e => {
          if (e.button === 0 && !(e.target as Element).closest('button, .find')) {
            e.preventDefault();
            void api.drag();
          }
        }}
      >
        <div className="find">
          <label className="search">
            <Ico n="search" />
            <input
              ref={search}
              value={text}
              onChange={e => setText(e.target.value)}
              placeholder="Search"
              aria-label="Search clips"
              autoComplete="off"
              spellCheck={false}
              autoFocus
            />
            <span className="tip">Hold {show(s.quickKey, os)} for shortcuts</span>
          </label>
        </div>
        {lists.length > 0 && (
          <Tabs
            font={s.fontSize}
            lists={lists}
            list={list}
            pick={id => {
              setList(id);
              search.current?.focus();
            }}
            onMenu={l => openMenu([{ id: `droplist:${l.id}`, text: `Delete list "${l.name}"` }])}
          />
        )}
        <div className="tools">
          <button
            className={kind ? 'on' : ''}
            aria-label="Filter by type"
            title="Filter by type"
            onClick={() => run('filter')}
          >
            <Ico n="filter" />
            {filterName}
          </button>
          <button
            aria-pressed={previewing}
            aria-label="Show preview"
            title="Show or hide preview (Space)"
            onClick={() => {
              togglePreview();
              search.current?.focus();
            }}
          >
            <Ico n="preview" />
          </button>
          <button
            id="ontop"
            aria-pressed={s.onTop}
            aria-label="Keep on top"
            title="Keep on top"
            onClick={() => {
              run('ontop');
              search.current?.focus();
            }}
          >
            <Ico n="pin" />
          </button>
        </div>
        <div className="more">
          <button
            className={s.paused ? 'on' : ''}
            aria-label="Options"
            title="Options"
            onClick={() => openMenu(optionsMenu(s))}
          >
            {s.paused ? (
              <>
                <Ico n="pause" />
                Paused
              </>
            ) : (
              <Ico n="more" />
            )}
          </button>
        </div>
      </div>
      <div className="stage">
        <div className="clips" role="listbox" aria-label="Clips" ref={clips}>
          <Track
            className="pins"
            label="Pinned"
            s={s}
            rows={page.pins}
            sel={current?.id}
            wide={wide}
            render={nodes}
            from={top ? 0 : page.clips.length}
          />
          <div className="sep" />
          <Track
            box={track}
            label="History"
            s={s}
            rows={page.clips}
            sel={current?.id}
            wide={wide}
            render={nodes}
            from={top ? page.pins.length : 0}
            onEnd={() => void loadMore()}
            empty={
              !view.length && (
                <div className="none">
                  <b>{text || kind ? 'No matching clips' : 'Nothing here yet'}</b>
                  {text || kind
                    ? 'Try fewer letters, or clear the type filter.'
                    : list
                      ? 'Right-click a clip to add it to this list.'
                      : 'Copy something and it shows up here.'}
                </div>
              )
            }
          />
        </div>
        {!cards && (
          <div className="preview">
            {showPane && current && (
              <div className="shown" key={current.id}>
                <Preview c={current} os={os} icons={s} />
                <Foot icons={s} c={current} os={os} list={lists.find(l => l.id === current.list)} now={now} full />
              </div>
            )}
          </div>
        )}
      </div>
      <div className={`hints ${undo || held ? 'show' : ''}`}>
        {undo ? (
          <>
            <span>Clip deleted</span>
            <button onClick={restore}>Undo</button>
          </>
        ) : (
          hints
            .filter(([k]) => k)
            .map(([k, t]) => (
              <span key={t}>
                <kbd>{show(k, os)}</kbd>
                {t}
              </span>
            ))
        )}
      </div>
      <Grips cards={cards} />
      {error && (
        <div className="error" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}

/** Sides and corners to drag. The window has no frame of its own. */
function Grips({ cards }: { cards: boolean }) {
  const busy = useRef(0);
  const down = (edge: string) => (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault(); // keeps the focus in the search
    e.currentTarget.setPointerCapture(e.pointerId);
    busy.current = -1;
    void api.resize('start', edge);
  };
  const move = (edge: string) => () => {
    if (busy.current !== -1) return; // not dragging, or a frame is already on its way
    busy.current = requestAnimationFrame(() => {
      busy.current = -1;
      void api.resize('move', edge);
    });
  };
  const up = (edge: string) => () => {
    if (!busy.current) return;
    if (busy.current > 0) cancelAnimationFrame(busy.current);
    busy.current = 0;
    void api.resize('end', edge);
  };
  return (
    <>
      {(cards ? ['e', 'w'] : ['e', 'w', 's', 'n', 'se', 'sw', 'ne', 'nw']).map(d => (
        <div
          key={d}
          className="grip"
          data-edge={d}
          onPointerDown={down(d)}
          onPointerMove={move(d)}
          onPointerUp={up(d)}
          onPointerCancel={up(d)}
        />
      ))}
    </>
  );
}

function Tabs({
  lists,
  list,
  font,
  pick,
  onMenu,
}: {
  font: number;
  lists: List[];
  list: number | null;
  pick: (id: number | null) => void;
  onMenu: (l: List) => void;
}) {
  const box = useRef<HTMLDivElement>(null),
    pill = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const b = box.current?.querySelector<HTMLElement>('[aria-selected="true"]'),
      p = pill.current;
    if (!b || !p) return;
    p.style.width = `${b.offsetWidth}px`;
    p.style.transform = `translateX(${b.offsetLeft}px)`;
    b.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [list, lists, font]);
  return (
    <div className="lists" role="tablist" ref={box}>
      <span className="pill" ref={pill} />
      <button role="tab" aria-selected={list === null} onClick={() => pick(null)}>
        History
      </button>
      {lists.map(l => (
        <button
          key={l.id}
          role="tab"
          aria-selected={list === l.id}
          onClick={() => pick(l.id)}
          onContextMenu={() => onMenu(l)}
        >
          <i className="dot" style={vars({ '--c': l.color })} />
          {l.name}
        </button>
      ))}
    </div>
  );
}

interface TrackProps {
  label: string;
  className?: string;
  s: Settings;
  rows: Row[];
  from: number;
  sel?: number;
  wide: boolean;
  empty?: React.ReactNode;
  box?: React.RefObject<HTMLDivElement | null>;
  render: (rows: Row[], from: number) => React.ReactNode;
  onEnd?: () => void;
}
/** Scrolls one group of clips and renders only the ones near the view */
function Track({ label, className = '', s, rows, from, sel, wide, empty, box, render, onEnd }: TrackProps) {
  const own = useRef<HTMLDivElement>(null),
    ref = box ?? own;
  const [scroll, setScroll] = useState(0);
  const [room, setRoom] = useState(800);
  const cards = s.style === 'cards';
  // Same numbers as shelf.css: size plus gap
  const step = cards ? (s.dense ? 178 : 194) : rowHeight(s.fontSize, s.dense, s.appNames) + 1,
    gap = cards ? 10 : 1;
  const [a, b] = windowOf(scroll, room, step, rows.length);

  useEffect(() => {
    const t = ref.current!;
    const seen = new ResizeObserver(() => setRoom(cards ? t.clientWidth : t.clientHeight));
    seen.observe(t);
    // Not passive: a normal wheel scrolls the cards sideways
    const wheel = (e: WheelEvent) => {
      if (cards && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
        t.scrollLeft += e.deltaY;
        e.preventDefault();
      }
    };
    t.addEventListener('wheel', wheel, { passive: false });
    return () => {
      seen.disconnect();
      t.removeEventListener('wheel', wheel);
    };
  }, [cards, ref]);

  useEffect(() => {
    if (b > rows.length - 40) onEnd?.();
  });

  const i = rows.findIndex(c => c.id === sel);
  useLayoutEffect(() => {
    const t = ref.current;
    if (!t || i < 0) return;
    const start = i * step,
      end = start + (wide && cards ? 510 : step),
      pad = cards ? 24 : 8;
    const pos = cards ? t.scrollLeft : t.scrollTop,
      size = cards ? t.clientWidth : t.clientHeight;
    const to = start < pos ? start : end + pad > pos + size ? end + pad - size : pos;
    if (to !== pos) t.scrollTo(cards ? { left: to, behavior: 'smooth' } : { top: to });
    // Only when the selection moves, so new clips and scrolling don't pull the view back
  }, [sel, wide, cards, step, ref]); // eslint-disable-line react-hooks/exhaustive-deps

  // The scrollbar is a thin line until something moves
  const rest = useRef(0);
  const scrolled = (t: HTMLDivElement) => {
    setScroll(cards ? t.scrollLeft : t.scrollTop);
    t.dataset.moving = 'true';
    clearTimeout(rest.current);
    rest.current = window.setTimeout(() => {
      delete t.dataset.moving;
    }, 700);
  };

  const space = (n: number) =>
    n > 0 && <div className="gap" style={cards ? { width: n * step - gap } : { height: n * step - gap }} />;
  return (
    <div
      className={`track ${className}`}
      role="group"
      aria-label={label}
      ref={ref}
      onScroll={e => scrolled(e.currentTarget)}
    >
      {rows.length ? (
        <>
          {space(a)}
          {render(rows.slice(a, b), from + a)}
          {space(rows.length - b)}
        </>
      ) : (
        empty
      )}
    </div>
  );
}
