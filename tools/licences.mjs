// Prints the licences of the Rust packages built into the app.
// Usage: node tools/licences.mjs > THIRD-PARTY-LICENSES.txt
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;
const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'],
  { maxBuffer: 256 * 1024 * 1024 }));

const texts = new Map(); // licence text -> packages that use it
const lines = [];
for (const p of metadata.packages.filter(p => p.source).sort((a, b) => a.name.localeCompare(b.name))) {
  const label = `${p.name} ${p.version}`;
  lines.push(`${label}: ${p.license || 'see its licence file'}${p.repository ? `, ${p.repository}` : ''}`);
  const folder = path.dirname(p.manifest_path);
  for (const file of fs.readdirSync(folder).filter(f => LICENCE_FILE.test(f))) {
    const full = path.join(folder, file);
    if (!fs.statSync(full).isFile()) continue;
    const text = fs.readFileSync(full, 'utf8').replaceAll('\r\n', '\n').trim();
    texts.set(text, [...(texts.get(text) || []), label]);
  }
}

console.log(`Dit Happens is built with the open source packages below. It is itself licensed
under the GNU General Public License, version 3 or later. The list covers every
supported system, so some packages are not in every download.

${lines.join('\n')}
`);
for (const [text, users] of texts) {
  console.log(`${'='.repeat(78)}\n${users.join(', ')}\n${'='.repeat(78)}\n\n${text}\n`);
}
