import { describe, expect, it } from 'vitest';
import { badge, folderOf, isPicture, nameOf } from './filetypes';

describe('file types', () => {
  it('knows C# and does not care about case', () => {
    expect(badge('/a/Program.cs')?.text).toBe('C#');
    expect(badge('/a/README.MD')?.text).toBe('M↓');
  });
  it('uses a short unknown extension as it is, and nothing for the rest', () => {
    expect(badge('/a/x.qbl')?.text).toBe('QBL');
    expect(badge('/a/x.something')).toBeNull();
    expect(badge('/a.b/Makefile')).toBeNull();
    expect(badge('/a/.gitignore')).toBeNull();
  });
  it('finds pictures', () => {
    expect(isPicture('/a/B.JPeG')).toBe(true);
    expect(isPicture('/a/b.pdf')).toBe(false);
  });
  it('splits paths from both systems', () => {
    expect([nameOf('/Users/me/a.md'), folderOf('/Users/me/a.md')]).toEqual(['a.md', '/Users/me']);
    expect([nameOf('C:\\docs\\a.md'), folderOf('C:\\docs\\a.md')]).toEqual(['a.md', 'C:\\docs']);
    expect(folderOf('/a.md')).toBe('/');
  });
});
