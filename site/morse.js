// The app's rules, for the demo on the website. Each part follows a file in
// core/src: keyer.rs, ladder.rs, scoring.rs, compare.rs and calls.rs.

export const CODE = {
  A: '.-', B: '-...', C: '-.-.', D: '-..', E: '.', F: '..-.', G: '--.', H: '....', I: '..', J: '.---',
  K: '-.-', L: '.-..', M: '--', N: '-.', O: '---', P: '.--.', Q: '--.-', R: '.-.', S: '...', T: '-',
  U: '..-', V: '...-', W: '.--', X: '-..-', Y: '-.--', Z: '--..',
  0: '-----', 1: '.----', 2: '..---', 3: '...--', 4: '....-', 5: '.....', 6: '-....', 7: '--...', 8: '---..', 9: '----.',
};

/** Start and end of every tone in `text`, in dots. */
export function tones(text) {
  const out = [];
  let at = 0;
  for (const c of text) {
    for (const mark of CODE[c]) {
      const length = mark === '-' ? 3 : 1;
      out.push([at, at + length]);
      at += length + 1;
    }
    at += 2; // Three dots between letters, one of which is already there.
  }
  return out;
}

const rise = x => (1 - Math.cos(Math.PI * Math.min(1, Math.max(0, x)))) / 2;

/** Sound samples, from -1 to 1. */
export function render(text, wpm, pitch, rate) {
  const dot = 1.2 / wpm, fade = Math.min(dot * .2, .005), marks = tones(text);
  const out = new Float32Array(Math.ceil((marks.at(-1)[1] * dot + fade) * rate) + 1);
  for (const [from, to] of marks) {
    const begins = from * dot, ends = to * dot + fade;
    const last = Math.min(Math.ceil(ends * rate), out.length - 1);
    for (let i = Math.floor(begins * rate); i <= last; i++) {
      const t = i / rate;
      out[i] = rise((t - begins) / fade) * (1 - rise((t - ends + fade) / fade)) * Math.sin(2 * Math.PI * pitch * t);
    }
  }
  return out;
}

/** The speed steps, each about 3% apart. */
export const SPEEDS = (() => {
  const out = [];
  for (let v = 200; v >= 8; v = Math.min(v - 1, Math.round(v / 1.03))) out.unshift(v);
  return out;
})();

export const maxPoints = (wpm, length) => Math.floor(.11556975 * wpm * wpm * Math.sqrt(length + 2));

export function points(max, length, errors, seconds, heardAgain) {
  if (2 * Math.max(0, length - errors) < length) return 0;
  const time = 1 + Math.log(1 + Math.max(0, seconds) / 30);
  return Math.floor(max / time / (1 + errors) ** 2 / (heardAgain ? 2 : 1));
}

/** Errors by position, as they are scored. */
export function errors(sent, typed) {
  let n = 0;
  for (let i = 0; i < Math.max(sent.length, typed.length); i++) n += sent[i] !== typed[i];
  return n;
}

/** Lines up two strings, to show what was really misheard: pairs of [sent, typed]. */
export function align(s, t) {
  const cost = Array.from({ length: s.length + 1 }, () => Array(t.length + 1).fill(0));
  for (let i = s.length; i >= 0; i--) for (let j = t.length; j >= 0; j--) {
    cost[i][j] = i === s.length ? t.length - j : j === t.length ? s.length - i
      : Math.min(cost[i + 1][j + 1] + (s[i] !== t[j]), cost[i + 1][j] + 1, cost[i][j + 1] + 1);
  }
  const out = [];
  let i = 0, j = 0;
  while (i < s.length || j < t.length) {
    if (i < s.length && j < t.length && cost[i][j] === cost[i + 1][j + 1] + (s[i] !== t[j])) out.push([s[i++], t[j++]]);
    else if (i < s.length && cost[i][j] === cost[i + 1][j] + 1) out.push([s[i++], '']);
    else out.push(['', t[j++]]);
  }
  return out;
}

/** Says in words what was misheard. */
export function describe(sent, typed, score) {
  const got = `${score} ${score === 1 ? 'point' : 'points'}.`;
  if (sent === typed) return `Solid copy. ${got}`;
  if (!typed) return 'No answer. 0 points.';
  const marks = align(sent, typed), wrong = marks.filter(([a, b]) => a !== b);
  if (2 * (marks.length - wrong.length) < sent.length) return `Missed. ${got}`;
  return `Missed: ${wrong.map(([a, b]) => !b ? `${a} left out` : !a ? `extra ${b}` : `${a} heard as ${b}`).join(', ')}. ${got}`;
}

// A few of the app's patterns: prefixes, digits and suffix lengths.
const PATTERNS = [
  ['K W N', '0123456789', '23'], ['KA KB WA WD', '0123456789', '23'], ['DL DJ DK', '0123456789', '23'],
  ['G', '0134', '3'], ['M', '01567', '3'], ['GM GW MM', '034', '3'], ['I', '0123456789', '3'],
  ['JA JH', '0123456789', '23'], ['EA', '1234567', '23'], ['F', '4568', '3'], ['SP', '123456789', '23'],
  ['OH', '123456789', '23'], ['SM', '0234567', '3'], ['LA', '123456789', '23'], ['PA', '0123', '23'],
  ['VE', '12345679', '23'], ['VK', '2345678', '23'], ['ZL', '1234', '23'], ['PY', '12345678', '23'],
];

/** A made-up callsign. Any match with a real station is chance. */
export function callsign(random = Math.random) {
  const pick = list => list[Math.floor(random() * list.length)];
  const [prefixes, digits, lengths] = pick(PATTERNS);
  const start = pick(prefixes.split(' ')) + pick(digits), length = +pick(lengths);
  for (;;) {
    let end = '';
    while (end.length < length) end += pick('ABCDEFGHIJKLMNOPQRSTUVWXYZ');
    // Not issued: they clash with Q codes and distress signals.
    if (length < 3 || (end[0] !== 'Q' && end !== 'SOS')) return start + end;
  }
}
