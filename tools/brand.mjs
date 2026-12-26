// Draws the logo and the README picture in docs/brand.
// The logo is the letter D in Morse code: one long, two short.
// Usage: node tools/brand.mjs
import fs from 'node:fs';

const PAPER = '#f7f9f6', EDGE = '#d5dcd6', INK = '#17211d', SOFT = '#3f4c45', CREAM = '#f4db93';
const SANS = "'Segoe UI Variable Display','Segoe UI',Inter,system-ui,sans-serif";

/** The logo, `size` wide, with its top left corner at x, y. */
function logo(x, y, size, corner = .22) {
  const u = size / 9, left = x + u, top = y + size / 2 - u / 2;
  const mark = (at, length) => `<rect x="${left + at * u}" y="${top}" width="${length * u}" height="${u}" rx="${u / 2}" fill="${INK}"/>`;
  return `<rect x="${x}" y="${y}" width="${size}" height="${size}" rx="${size * corner}" fill="${CREAM}"/>${mark(0, 3)}${mark(4, 1)}${mark(6, 1)}`;
}

const svg = (width, height, label, body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" role="img" aria-label="${label}">${body}</svg>\n`;

const hero = svg(1280, 540, 'Dit Happens. Hear a callsign. Type it. Get faster.', `
<rect x="1" y="1" width="1278" height="538" rx="16" fill="${PAPER}" stroke="${EDGE}" stroke-width="2"/>
${logo(565, 72, 150)}
<text x="640" y="350" text-anchor="middle" font-family="${SANS}" font-weight="600" font-size="112" letter-spacing="-3" fill="${INK}">Dit Happens</text>
<text x="640" y="434" text-anchor="middle" font-family="${SANS}" font-size="46" fill="${SOFT}">Hear a callsign. Type it. Get faster.</text>
`);

fs.mkdirSync('docs/brand', { recursive: true });
fs.writeFileSync('docs/brand/logo.svg', svg(1024, 1024, 'Dit Happens logo', logo(0, 0, 1024)));
fs.writeFileSync('docs/brand/readme-hero.svg', hero);
console.log('Drew docs/brand/logo.svg and docs/brand/readme-hero.svg');
