// Writes latest.json, which tells the app where the newest version is
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [dir, repo, tag] = process.argv.slice(2);
const files = readdirSync(dir);
const entry = end => {
  const found = files.filter(f => f.endsWith(end));
  if (found.length !== 1) throw new Error(`Expected one ${end} file, found ${found.length}`);
  return {
    signature: readFileSync(join(dir, `${found[0]}.sig`), 'utf8'),
    url: `https://github.com/${repo}/releases/download/${tag}/${found[0]}`,
  };
};
const mac = entry('.app.tar.gz');
const latest = {
  version: tag.replace(/^v/, ''),
  pub_date: new Date().toISOString(),
  platforms: { 'darwin-aarch64': mac, 'darwin-x86_64': mac, 'windows-x86_64': entry('-setup.exe') },
};
writeFileSync(join(dir, 'latest.json'), JSON.stringify(latest, null, 2));
