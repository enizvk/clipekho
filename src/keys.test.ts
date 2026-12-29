import { describe, expect, it } from 'vitest';
import { comboOf, holds, problem, show, type Press } from './keys';

const press = (p: Partial<Press>): Press => ({
  key: '',
  code: '',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...p,
});
const keys = { open: 'mod+shift+v', reset: 'mod+r' };

describe('shortcuts', () => {
  it('follow the physical key, so other alphabets work', () => {
    expect(comboOf(press({ key: 'з', code: 'KeyP', metaKey: true }), 'mac')).toBe('mod+p');
  });
  it('keep Cmd and Ctrl apart on macOS', () => {
    expect(comboOf(press({ key: 'p', code: 'KeyP', ctrlKey: true }), 'mac')).toBe('ctrl+p');
    expect(comboOf(press({ key: 'p', code: 'KeyP', ctrlKey: true }), 'windows')).toBe('mod+p');
    expect(holds(press({ ctrlKey: true }), 'mod', 'mac')).toBe(false);
  });
  it('are shown the way each system writes them', () => {
    expect(show('mod+shift+v', 'mac')).toBe('⇧⌘V');
    expect(show('mod+shift+v', 'windows')).toBe('Ctrl Shift V');
    expect(show('mod', 'mac')).toBe('⌘');
    expect(show('', 'mac')).toBe('');
  });
  it('refuse plain, standard, used and quick paste keys', () => {
    const why = (c: string) => problem(c, 'pin', keys, 'mod', 'mac');
    expect(why('k')).toMatch(/^Add/);
    expect(why('shift+k')).toMatch(/^Add/);
    expect(why('mod+c')).toMatch(/standard/);
    expect(why('mod+3')).toMatch(/quick paste/);
    expect(why('mod+r')).toMatch(/Reset view/);
  });
  it('accept free combos, function keys and the action’s own keys', () => {
    expect(problem('mod+p', 'pin', keys, 'mod', 'mac')).toBe('');
    expect(problem('f8', 'pin', keys, 'mod', 'mac')).toBe('');
    expect(problem('mod+r', 'reset', keys, 'mod', 'mac')).toBe('');
  });
});
