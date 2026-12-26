// Helpers for the release workflow. Run from the project folder.
//   node tools/release.mjs version          print the version
//   node tools/release.mjs check <tag>      fail unless the tag and changelog match it
//   node tools/release.mjs notes            print the release notes
//   node tools/release.mjs package <name>   gather finished downloads into dist/
//                                           <name>: windows, mac, linux-x64 or linux-arm64
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [command, argument] = process.argv.slice(2);
const version = fs.readFileSync('Cargo.toml', 'utf8').match(/^version = "(.+)"$/m)[1];

function fail(message) {
  console.error(message);
  process.exit(1);
}

/** This version's part of the changelog. */
function changes() {
  const parts = fs.readFileSync('CHANGELOG.md', 'utf8').split(/^## /m);
  const mine = parts.find(p => p.split(/\s/)[0] === version);
  if (!mine) fail(`CHANGELOG.md has no "## ${version}" section.`);
  return mine.slice(mine.indexOf('\n')).trim();
}

function notes() {
  return `${changes()}

## Which file do I need?

| Computer | Download |
|---|---|
| Windows 10 or 11 | \`DitHappens-windows-setup.exe\` |
| Windows, without installing | \`DitHappens-windows-portable.zip\` |
| Mac, Apple or Intel, macOS 12 or later | \`DitHappens-mac.dmg\` |
| Ubuntu, Debian, Mint | \`DitHappens-linux-x64.deb\` |
| Fedora | \`DitHappens-linux-x64.rpm\` |
| Any other recent Linux | \`DitHappens-linux-x64.AppImage\` |
| Raspberry Pi and other 64-bit ARM Linux | the same, with \`arm64\` in the name |

These files aren't signed yet, so your computer will probably warn you the first time. [Here's what to press](https://github.com/itchyparrot53/dit-happens/blob/main/docs/install.md).

\`SHA256SUMS.txt\` lets you check that a download is complete. \`THIRD-PARTY-LICENSES.txt\` lists the open source software inside.`;
}

/** The one file in `folder` that ends with `ending`. */
function built(folder, ending) {
  const found = fs.readdirSync(folder).filter(f => f.endsWith(ending));
  if (found.length !== 1) fail(`Expected one ${ending} in ${folder}, found ${found.length}.`);
  return path.join(folder, found[0]);
}

function gather(name) {
  const release = name === 'mac' ? 'target/universal-apple-darwin/release' : 'target/release';
  const bundle = path.join(release, 'bundle');
  // Names carry no version, so links to the latest release never change.
  const keep = (from, ending) => fs.copyFileSync(from, path.join('dist', `DitHappens-${name}${ending}`));
  fs.mkdirSync('dist', { recursive: true });
  if (name === 'windows') {
    // An older version's installer may still be there from an earlier build.
    keep(built(path.join(bundle, 'nsis'), `_${version}_x64-setup.exe`), '-setup.exe');
    portable(path.join(release, 'dithappens.exe'));
  } else if (name === 'mac') {
    keep(built(path.join(bundle, 'dmg'), '.dmg'), '.dmg');
  } else if (name === 'linux-x64' || name === 'linux-arm64') {
    keep(built(path.join(bundle, 'deb'), '.deb'), '.deb');
    keep(built(path.join(bundle, 'rpm'), '.rpm'), '.rpm');
    keep(built(path.join(bundle, 'appimage'), '.AppImage'), '.AppImage');
  } else {
    fail(`Unknown computer: ${name}`);
  }
  console.log(fs.readdirSync('dist').join('\n'));
}

/** A zip that runs from any folder and keeps everything beside itself. */
function portable(exe) {
  const top = 'dist/portable/Dit Happens';
  fs.rmSync('dist/portable', { recursive: true, force: true });
  fs.mkdirSync(path.join(top, 'DitHappensData'), { recursive: true });
  fs.copyFileSync(exe, path.join(top, 'Dit Happens.exe'));
  fs.copyFileSync('LICENSE', path.join(top, 'LICENSE.txt'));
  fs.writeFileSync(path.join(top, 'DitHappensData', 'About this folder.txt'),
    'Your settings and scores are kept in this folder. Keep it next to "Dit Happens.exe".\r\n');
  // The tar that comes with Windows can write zip files.
  execFileSync(path.join(process.env.SystemRoot, 'System32', 'tar.exe'),
    ['-a', '-c', '-f', path.resolve('dist/DitHappens-windows-portable.zip'), '-C', 'dist/portable', 'Dit Happens']);
  fs.rmSync('dist/portable', { recursive: true });
}

if (command === 'version') console.log(version);
else if (command === 'check') {
  if (argument !== `v${version}`) fail(`The tag is ${argument}, but Cargo.toml says ${version}.`);
  changes();
  console.log(`Ready to release ${version}`);
} else if (command === 'notes') console.log(notes());
else if (command === 'package') gather(argument);
else fail('Use version, check, notes or package.');
