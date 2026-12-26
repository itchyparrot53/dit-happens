import { CODE, SPEEDS, align, callsign, describe, errors, maxPoints, points, render, tones } from './morse.js';

const $ = id => document.getElementById(id);
const PITCH = 660, CALLS = 5;

// ---------------------------------------------------------------- sound

let audio, playing;

/** Plays `text`, and calls `done` when it ends unless something else cut in. */
function play(text, wpm, done) {
  hush();
  audio ??= new AudioContext();
  audio.resume();
  const samples = render(text, wpm, PITCH, audio.sampleRate);
  const buffer = audio.createBuffer(1, samples.length, audio.sampleRate);
  buffer.copyToChannel(samples, 0);
  const source = audio.createBufferSource(), volume = audio.createGain();
  volume.gain.value = .4;
  source.buffer = buffer;
  source.connect(volume).connect(audio.destination);
  source.onended = () => { if (playing === source) { playing = null; done?.(); } };
  playing = source;
  // Waking the sound up can swallow the first dot, so leave a moment.
  const at = audio.currentTime + .12;
  source.start(at);
  return at;
}
function hush() {
  const source = playing;
  playing = null;
  source?.stop();
}

const marks = text => [...CODE[text]].map(m => `<i class="${m === '-' ? 'dah' : 'dit'}"></i>`).join('');

// ---------------------------------------------------------------- the dial

const dial = $('dial');
let step = SPEEDS.indexOf(20), best = -1, gap = 0;

function drawDial() {
  // Wide enough that the slow end of the dial never leaves a bare stretch.
  gap = Math.max(36, dial.clientWidth / 25);
  dial.querySelector('.scale').innerHTML = SPEEDS.map((v, i) => `<b class="${i % 3 ? '' : 'long'}" style="left:${i * gap}px">${i % 3 ? '' : v}</b>`).join('')
    + (best < 0 ? '' : `<em style="left:${best * gap}px">your best</em>`);
  tune();
}
function tune() {
  dial.querySelector('.scale').style.transform = `translateX(${dial.clientWidth / 2 - step * gap}px)`;
  $('speed').textContent = $('runSpeed').textContent = `${SPEEDS[step]} WPM`;
  $('slower').disabled = step === 0;
  $('faster').disabled = step === SPEEDS.length - 1;
}
new ResizeObserver(drawDial).observe(dial);

// ---------------------------------------------------------------- five calls

let start = step, phase = 'idle', timer = 0, sent = '', heardAgain = false, clock = 0, sentAt = 0;
let count = 0, right = 0, score = 0;

const hint = text => { $('hint').textContent = text; };

function screen(name) {
  for (const id of ['idle', 'run', 'done']) $(id).hidden = id !== name;
}

function begin() {
  step = start;
  count = right = score = 0;
  best = -1;
  $('last').innerHTML = '';
  $('score').textContent = 0;
  $('entry').value = '';
  drawDial();
  screen('run');
  $('entry').focus({ preventScroll: true });
  $('demo').scrollIntoView({ block: innerWidth > 820 ? 'nearest' : 'start' });
  nextCall();
}

function nextCall() {
  count++;
  sent = callsign();
  heardAgain = false;
  $('call').textContent = count;
  $('again').disabled = false;
  send();
}

function send() {
  phase = 'sending';
  hint('Listen, and type what you hear');
  sentAt = play(sent, SPEEDS[step], () => {
    phase = 'answer';
    clock = performance.now();
    hint('Press Enter to send your answer');
  });
  drawMarks();
}

function drawMarks() {
  $('marks').innerHTML = [...sent].map(c => `<span>${marks(c)}</span>`).join('');
  const lights = [...$('marks').querySelectorAll('i')], times = tones(sent), dot = 1.2 / SPEEDS[step], begun = sentAt, call = sent;
  (function light() {
    if (sent !== call || sentAt !== begun) return;
    const now = (audio.currentTime - begun) / dot;
    lights.forEach((el, i) => el.classList.toggle('on', now >= times[i][0]));
    if (playing && now < times.at(-1)[1]) requestAnimationFrame(light);
    else if (phase !== 'idle') lights.forEach(el => el.classList.add('on'));
  })();
}

function answer(event) {
  event.preventDefault();
  $('entry').focus({ preventScroll: true });
  if (phase === 'sending') return hint('Still sending. Press Enter once it ends.');
  if (phase !== 'answer') return;
  phase = 'between';
  const typed = $('entry').value.toUpperCase().replace(/\s/g, '');
  const wrong = errors(sent, typed);
  const got = points(maxPoints(SPEEDS[step], sent.length), sent.length, wrong, (performance.now() - clock) / 1000, heardAgain);
  score += got;
  if (!wrong) {
    right++;
    if (!heardAgain) best = Math.max(best, step);
  }
  step = Math.min(SPEEDS.length - 1, Math.max(0, step + (wrong ? -1 : 1)));
  $('entry').value = '';
  $('again').disabled = true;
  $('score').textContent = score.toLocaleString('en-GB');
  showLast(typed, wrong, got);
  drawDial();
  hint('');
  timer = setTimeout(count === CALLS ? finish : nextCall, count === CALLS ? 1600 : 900);
}

function showLast(typed, wrong, got) {
  const pairs = align(sent, typed), cell = (c, other, name) => {
    const td = document.createElement('td');
    td.textContent = c;
    if (c !== other) td.className = c ? name : 'missing';
    return td;
  };
  const verdict = document.createElement('p'), table = document.createElement('table');
  verdict.className = wrong ? 'bad' : 'good';
  verdict.textContent = `${describe(sent, typed, got)} ${wrong ? 'Slowing down.' : 'Speeding up.'}`;
  for (const [label, own, other] of [['Sent', 0, 1], ['You typed', 1, 0]]) {
    const row = table.insertRow(), th = document.createElement('th');
    th.scope = 'row';
    th.textContent = label;
    row.append(th, ...pairs.map(p => cell(p[own], p[other], 'x')));
  }
  $('last').replaceChildren(verdict, table);
}

function finish() {
  phase = 'idle';
  $('result').textContent = right === CALLS ? 'Five out of five.' : right ? `${right} out of ${CALLS}.` : 'None this time. It happens.';
  $('resultMore').textContent = best < 0
    ? 'Start slower and turn on the dots and dashes. The app can also teach you a few characters at a time.'
    : `You scored ${score.toLocaleString('en-GB')}, and your fastest clean copy was ${SPEEDS[best]} WPM. A full run in the app is 50 calls.`;
  screen('done');
  $('retry').focus({ preventScroll: true });
}

function stop() {
  if (phase === 'idle') return;
  clearTimeout(timer);
  phase = 'idle';
  hush();
  step = start;
  best = -1;
  drawDial();
  screen('idle');
}

$('begin').onclick = $('retry').onclick = begin;
$('stop').onclick = () => { stop(); $('begin').focus({ preventScroll: true }); };
$('answer').onsubmit = answer;
$('again').onclick = () => {
  $('entry').focus({ preventScroll: true });
  if (phase !== 'answer') return hint('Still sending. You can hear it again once it ends.');
  heardAgain = true;
  $('again').disabled = true;
  send();
};
for (const [id, by] of [['slower', -1], ['faster', 1]]) $(id).onclick = () => { start = step += by; tune(); };
$('showMarks').onchange = e => { $('demo').classList.toggle('withMarks', e.target.checked); if (phase !== 'idle') $('entry').focus({ preventScroll: true }); };
document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); });

// ---------------------------------------------------------------- letters to press

$('keys').innerHTML = Object.keys(CODE).sort((a, b) => /\d/.test(a) - /\d/.test(b) || a.localeCompare(b))
  .map(c => `<button type="button" data-send="${c}" aria-label="Hear ${c}"><b>${c}</b><span>${marks(c)}</span></button>`).join('');
document.addEventListener('click', e => {
  const button = e.target.closest('[data-send]');
  if (!button) return;
  stop();
  document.querySelector('.sounding')?.classList.remove('sounding');
  button.classList.add('sounding');
  play(button.dataset.send, 15, () => button.classList.remove('sounding'));
});

// ---------------------------------------------------------------- the right download

const LATEST = 'https://github.com/itchyparrot53/dit-happens/releases/latest/download/';
const DOWNLOADS = {
  windows: ['Windows', 'DitHappens-windows-setup.exe'],
  mac: ['Mac', 'DitHappens-mac.dmg'],
  linux: ['Linux', 'DitHappens-linux-x64.deb'],
  pi: ['Raspberry Pi', 'DitHappens-linux-arm64.deb'],
};
const agent = navigator.userAgent;
// An iPad says it is a Mac, but no Mac has a touch screen.
const handheld = /Android|iPhone|iPad|CrOS/.test(agent) || (/Mac/.test(agent) && navigator.maxTouchPoints > 1);
const system = handheld ? null : /Windows/.test(agent) ? 'windows' : /Mac/.test(agent) ? 'mac'
  : /Linux.*(aarch64|arm)/.test(agent) ? 'pi' : /Linux/.test(agent) ? 'linux' : null;
if (system) {
  const [name, file] = DOWNLOADS[system];
  for (const link of document.querySelectorAll('[data-download]')) {
    link.href = LATEST + file;
    link.querySelector('span').textContent = `Download for ${name}`;
  }
  $('forOthers').textContent = 'Other computers, and what to press the first time';
  $(system).classList.add('yours');
}
document.documentElement.classList.add('ready');
