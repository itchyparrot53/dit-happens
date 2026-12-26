// Draws the artwork in docs/brand. The drawings are code so that Dit and Dah
// always keep their true proportions: a dah is three dits long, one dit apart.
// Usage: node tools/brand.mjs
import fs from 'node:fs';

const INK = '#0f0f11', PANEL = '#17171a', LINE = '#2a2a2f', TEXT = '#ececea', MUTED = '#a2a2aa';
const AMBER = '#f0c75e', RED = '#d8402f';
const SANS = "'Segoe UI Variable Display','Segoe UI',Inter,system-ui,sans-serif";
const MONO = "'Cascadia Mono',Consolas,Menlo,'DejaVu Sans Mono',monospace";
const MORSE = { A: '.-', D: '-..', E: '.', H: '....', I: '..', N: '-.', P: '.--.', S: '...', T: '-' };

/** One face, centred on x, y. `u` is the length of a dit. */
function face(x, y, u, mood) {
  const eye = u * .15, gap = u * .17, up = y - u * .07, low = y + u * .17, w = u * .055;
  const stroke = `fill="none" stroke="${INK}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"`;
  const both = draw => draw(x - gap) + draw(x + gap);
  const smile = (wide, deep) => `<path d="M${x - wide} ${low}q${wide} ${deep} ${wide * 2} 0" ${stroke}/>`;
  if (mood === 'happy') return both(e => `<path d="M${e - eye * .6} ${up + eye * .35}l${eye * .6} ${-eye * .8}l${eye * .6} ${eye * .8}" ${stroke}/>`) + smile(u * .1, u * .15);
  if (mood === 'asleep') return both(e => `<path d="M${e - eye * .6} ${up}q${eye * .6} ${eye * .55} ${eye * 1.2} 0" ${stroke}/>`) + `<circle cx="${x}" cy="${low}" r="${w * .8}" fill="${INK}"/>`;
  const open = (dx, dy, tall) => both(e => `<rect x="${e + dx - eye * .3}" y="${up + dy - tall / 2}" width="${eye * .6}" height="${tall}" rx="${eye * .3}" fill="${INK}"/>`);
  if (mood === 'missed') return open(0, u * .03, eye * .9) + `<path d="M${x - u * .1} ${low + u * .05}q${u * .05} ${-u * .09} ${u * .1} ${-u * .03}t${u * .1} ${-u * .02}" ${stroke}/>`;
  const look = mood === 'left' ? -u * .05 : mood === 'right' ? u * .05 : 0;
  return open(look, 0, eye * 1.25) + smile(u * .07, u * .08);
}

/** Dit and Dah standing on `floor`, starting at x. */
function pair(x, floor, u, { dit = 'right', dah = 'left', hopDit = 0, hopDah = 0, tilt = 0 } = {}) {
  const body = (left, width, hop, mood, faceX) => {
    const y = floor - u - hop, squash = 1 - Math.min(hop / u, .5) * .6;
    return `<ellipse cx="${left + width / 2}" cy="${floor + u * .05}" rx="${width / 2 * .82 * squash}" ry="${u * .07}" fill="#000" opacity="${.42 * squash}"/>
      <g transform="rotate(${width > u ? tilt : -tilt * 2} ${left + width / 2} ${floor})">
        <rect x="${left}" y="${y}" width="${width}" height="${u}" rx="${u / 2}" fill="url(#body)"/>
        ${face(faceX, y + u / 2, u, mood)}</g>`;
  };
  return body(x, u, hopDit, dit, x + u / 2) + body(x + 2 * u, 3 * u, hopDah, dah, x + 2 * u + u * 1.5);
}

/** Words as dits and dahs, centred on x. */
function tape(text, x, y, u, opacity) {
  let at = 0; const marks = [];
  for (const word of text.split(' ')) {
    for (const letter of word) {
      for (const mark of MORSE[letter]) { const w = mark === '.' ? 1 : 3; marks.push([at, w]); at += w + 1; }
      at += 2;
    }
    at += 4;
  }
  const width = at - 7;
  return `<g fill="${AMBER}" opacity="${opacity}">${marks.map(([a, w]) => `<rect x="${x + (a - width / 2) * u}" y="${y}" width="${w * u}" height="${u}" rx="${u / 2}"/>`).join('')}</g>`;
}

function dial(left, top, width, height) {
  const middle = left + width / 2, step = 42; let marks = '';
  for (let i = -12; i <= 12; i++) {
    const x = middle + i * step, major = i % 3 === 0;
    marks += `<rect x="${x - 1.5}" y="${top}" width="3" height="${major ? 34 : 20}" fill="#2b2415"/>`;
    if (major && Math.abs(i) < 12) marks += `<text x="${x}" y="${top + 72}" text-anchor="middle" font-family="${SANS}" font-weight="600" font-size="27" fill="#2b2415">${26 + i}</text>`;
  }
  return `<g mask="url(#ends)"><rect x="${left}" y="${top}" width="${width}" height="${height}" rx="12" fill="url(#lit)"/>${marks}</g>
    <rect x="${middle - 3}" y="${top}" width="6" height="42" fill="${RED}"/><rect x="${middle - 3}" y="${top + 82}" width="6" height="${height - 82}" fill="${RED}"/>`;
}

const defs = `<defs>
  <linearGradient id="body" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe08a"/><stop offset="1" stop-color="#e9b440"/></linearGradient>
  <linearGradient id="lit" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f3dea0"/><stop offset="1" stop-color="#dfc37c"/></linearGradient>
  <linearGradient id="fade"><stop offset=".1" stop-color="#000"/><stop offset=".24" stop-color="#fff"/><stop offset=".76" stop-color="#fff"/><stop offset=".9" stop-color="#000"/></linearGradient>
  <radialGradient id="glow"><stop offset="0" stop-color="${AMBER}" stop-opacity=".2"/><stop offset="1" stop-color="${AMBER}" stop-opacity="0"/></radialGradient>
  <mask id="ends"><rect width="1280" height="640" fill="url(#fade)"/></mask>
  <filter id="blur" x="-20%" y="-150%" width="140%" height="400%"><feGaussianBlur stdDeviation="34"/></filter>
</defs>`;

const U = 84, FLOOR = 222, START = 640 - 2.5 * U;
const waves = [30, 48, 66].map((r, i) => `<path d="M${START + U / 2 - r * .75} ${FLOOR - U - 24 - r * .62}a${r} ${r} 0 0 1 ${r * 1.5} 0" fill="none" stroke="${AMBER}" stroke-width="4" stroke-linecap="round" opacity="${.75 - i * .24}"/>`).join('');
const hero = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" role="img" aria-label="Dit happens. Copy it anyway.">${defs}
<rect width="1280" height="640" fill="${INK}"/><ellipse cx="640" cy="270" rx="760" ry="330" fill="url(#glow)"/>
<rect x="190" y="216" width="900" height="136" rx="40" fill="${AMBER}" opacity=".34" filter="url(#blur)"/>
${waves}${pair(START, FLOOR, U, { dit: 'happy', dah: 'left', hopDit: 24 })}
${dial(120, FLOOR, 1040, 112)}
<text x="640" y="452" text-anchor="middle" font-family="${SANS}" font-weight="600" font-size="96" letter-spacing="-4" fill="${TEXT}">Dit happens.</text>
<text x="640" y="516" text-anchor="middle" font-family="${MONO}" font-size="40" letter-spacing="-2.4" fill="${MUTED}">Copy it anyway.</text>
${tape('DIT HAPPENS', 640, 578, 6, .55)}
</svg>`;

const moods = [
  ['Listening', 'Here comes a callsign', { dit: 'right', dah: 'left' }, (x, y) => [16, 28].map((r, i) => `<path d="M${x - r * .75} ${y - r * .62}a${r} ${r} 0 0 1 ${r * 1.5} 0" fill="none" stroke="${AMBER}" stroke-width="3" stroke-linecap="round" opacity="${.8 - i * .35}"/>`).join('')],
  ['Got it', 'One step faster', { dit: 'happy', dah: 'happy', hopDit: 26, hopDah: 12 }, () => ''],
  ['Missed it', 'One step slower. Dit happens.', { dit: 'missed', dah: 'missed', tilt: 4 }, () => ''],
  ['Off the air', '73, see you tomorrow', { dit: 'asleep', dah: 'asleep' }, (x, y) => `<g font-family="${MONO}" fill="${AMBER}"><text x="${x + 14}" y="${y - 2}" font-size="17" opacity=".8">z</text><text x="${x + 27}" y="${y - 18}" font-size="22" opacity=".5">z</text></g>`],
];
const meet = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 340" role="img" aria-label="Dit and Dah in four moods">${defs}
<rect width="1280" height="340" fill="${INK}"/>${moods.map(([name, what, pose, extra], i) => {
  const x = 24 + i * 310, u = 44, start = x + 151 - 2.5 * u, floor = 186;
  return `<rect x="${x}" y="24" width="302" height="292" rx="14" fill="${PANEL}" stroke="${LINE}"/><ellipse cx="${x + 151}" cy="${floor - 30}" rx="150" ry="90" fill="url(#glow)"/>
  ${pair(start, floor, u, pose)}${extra(start + u / 2, floor - u - 12)}
  <text x="${x + 24}" y="262" font-family="${SANS}" font-weight="600" font-size="22" fill="${TEXT}">${name}</text>
  <text x="${x + 24}" y="290" font-family="${SANS}" font-size="17" fill="${MUTED}">${what}</text>`;
}).join('')}</svg>`;

fs.mkdirSync('docs/brand', { recursive: true });
fs.writeFileSync('docs/brand/readme-hero.svg', hero + '\n');
fs.writeFileSync('docs/brand/dit-and-dah.svg', meet + '\n');
console.log('Drew docs/brand/readme-hero.svg and docs/brand/dit-and-dah.svg');
