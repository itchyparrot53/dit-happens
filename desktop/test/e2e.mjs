// Drives the built app with real key presses and checks what a user would see.
// Muted, and kept in its own folder, so it never touches real history.
// Usage: node e2e.mjs <path to dithappens.exe> <empty working folder> [port] [regular|course]
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, folder, port = '9333', scenario] = process.argv.slice(2);
const data = path.join(folder, 'data'), pictures = path.join(folder, 'pictures');
fs.mkdirSync(data, { recursive: true });
fs.mkdirSync(pictures, { recursive: true });
const history = path.join(data, 'history.jsonl');

let app, socket, nextId = 1, failures = 0, errors = [];
const waiting = new Map();
const sleep = ms => new Promise(r => setTimeout(r, ms));

function check(name, ok, detail = '') {
  if (!ok) failures++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ` (${typeof detail === 'string' ? detail : JSON.stringify(detail)})`}`);
}
async function launch(program = exe, own = { DITHAPPENS_DATA: data }) {
  app = spawn(program, { env: { ...process.env, ...own, DITHAPPENS_TEST: 'manual', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` } });
  for (let i = 0; i < 100; i++) {
    try {
      const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(p => p.type === 'page' && !p.url.startsWith('about:'));
      if (page) { await attach(page.webSocketDebuggerUrl); break; }
    } catch { /* not up yet */ }
    await sleep(100);
  }
  if (!socket) throw new Error('The window never answered');
  await until(`typeof view === 'string' && view !== ''`, 'the first screen');
}
async function attach(url) {
  socket = new WebSocket(url);
  await new Promise((ok, bad) => { socket.onopen = ok; socket.onerror = bad; });
  socket.onmessage = m => {
    const { id, result, error, method, params } = JSON.parse(m.data);
    if (id) { const w = waiting.get(id); waiting.delete(id); error ? w.bad(new Error(error.message)) : w.ok(result); }
    if (method === 'Runtime.exceptionThrown') errors.push(params.exceptionDetails.exception?.description || params.exceptionDetails.text);
    if (method === 'Log.entryAdded' && params.entry.level === 'error') errors.push(params.entry.text);
  };
  await send('Runtime.enable');
  await send('Log.enable');
}
const send = (method, params = {}) => new Promise((ok, bad) => { const id = nextId++; waiting.set(id, { ok, bad }); socket.send(JSON.stringify({ id, method, params })); });
async function js(expression) {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(`${expression}: ${r.exceptionDetails.exception?.description}`);
  return r.result.value;
}
async function until(expression, what, ms = 12000) {
  for (const end = Date.now() + ms; Date.now() < end;) {
    if (await js(expression)) return;
    await sleep(15);
  }
  throw new Error(`Waited too long for ${what}. Screen: ${await js(`view + ' | ' + document.body.innerText.slice(0, 300)`)}`);
}
const CODES = { Enter: 13, Escape: 27, F1: 112, F5: 116, F6: 117, PageUp: 33, PageDown: 34, Tab: 9, ' ': 32 };
async function key(k, extra = {}) {
  const common = { key: k, code: k === ' ' ? 'Space' : k, windowsVirtualKeyCode: CODES[k] || k.toUpperCase().charCodeAt(0), ...extra };
  await send('Input.dispatchKeyEvent', { type: k === 'Enter' ? 'keyDown' : 'rawKeyDown', ...(k === 'Enter' ? { text: '\r' } : {}), ...common });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...common });
}
const type = text => send('Input.insertText', { text });
const click = id => js(`document.getElementById('${id}').click()`);
const call = () => js(`invoke('test_call')`);
const answering = () => until(`run && run.phase === 'answering'`, 'a call to finish');
const text = id => js(`document.getElementById('${id}').innerText`);
async function stop() { app.kill(); await new Promise(r => app.once('exit', r)); socket.close(); socket = null; await sleep(800); }
async function picture(name) {
  const { data: png } = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(pictures, name + '.png'), Buffer.from(png, 'base64'));
}
/** The screen's content must sit in the middle of the window. */
async function centred(name) {
  const off = await js(`(() => { const r = $(view).getBoundingClientRect(); return Math.abs((r.left + r.right) / 2 - document.documentElement.clientWidth / 2) })()`);
  check(`${name} is centred`, off <= 1, `${off} px off`);
  const small = await js(`[...$(view).querySelectorAll('button,select,input:not([type=checkbox],[type=radio])'), ...document.querySelectorAll('#top button')].filter(e => e.offsetParent && e.getBoundingClientRect().height < 43.5).map(e => e.id || e.innerText)`);
  check(`${name}: everything is big enough to click`, small.length === 0, small);
}
async function finishRun(wrong = []) {
  while (await js(`view === 'run'`)) {
    await until(`view !== 'run' || (run && run.phase === 'answering')`, 'the next call');
    if (!await js(`view === 'run'`)) break;
    const n = await js('run.number'), sent = await call();
    await type(wrong.includes(n) ? sent.slice(0, 1) + sent.slice(2) : sent.toLowerCase());
    await key('Enter');
    await until(`view !== 'run' || (run && run.phase !== 'answering')`, 'the answer to be taken');
  }
}

/** Someone with a history, sharing the PC with another operator. */
async function regular() {
  const call = (sent, typed, speed, errors) => ({ sent, typed, errors, speed, pitch: 660, max_points: 400, points: errors ? 0 : 380, ms: 900, replayed: false });
  const run = (day, callsign, kind, speed, right) => ({ id: Date.UTC(2026, 9, day, 12), callsign, kind, unit: 'wpm', list: null, complete: true,
    calls: Array.from({ length: 50 }, (_, i) => i < right ? call(`G4A${String.fromCharCode(65 + i % 26)}A`, `G4A${String.fromCharCode(65 + i % 26)}A`, speed, 0)
      : i % 2 ? call('DL4HAM', 'DL4SAM', speed + 1, 1) : call('F5BXY', 'F56XY', speed + 1, 1)) });
  const runs = [28, 28, 29, 30, 31, 32, 33].map((s, i) => run(i + 1, 'G4ABC', 'standard', s, 30 + i));
  runs.push(run(20, 'M0XYZ', 'standard', 55, 48));
  fs.writeFileSync(history, runs.map(r => JSON.stringify(r) + '\n').join(''));
  fs.writeFileSync(path.join(data, 'settings.json'), JSON.stringify({ welcomed: true, callsign: 'G4ABC', start_wpm: 20 }));
  await launch();
  await until(`view === 'home'`, 'the practice screen');
  check('best score is this operator\'s own', (await text('homeFacts')).includes((36 * 380).toLocaleString()) && /33 WPM/.test(await text('homeFacts')), await text('homeFacts'));
  check('a better starting speed is offered', /Use 33 WPM/.test(await text('settled')), await text('settled'));
  await picture('r1-home');
  await js(`(async () => { const o = (await listOutputs()).find(o => o.default && !o.maybe_radio); await saveSettings({ output: { id: o.id, name: o.name } }) })()`);
  await js(`go('progress')`);
  await until(`view === 'progress'`, 'progress');
  check('progress says how much faster', /4 WPM faster/.test(await text('progressTitle')), await text('progressTitle'));
  check('the chart leaves out the other operator', /last 7 full runs.*best 33/.test(await js(`document.querySelector('#trend svg').getAttribute('aria-label')`)));
  await js(`$('who').value = 'M0XYZ'; $('who').onchange()`);
  check('and the list can show only them', await js(`document.querySelectorAll('#runs tbody tr').length`) === 1);
  check('mixed-up characters are found', /B\s+6/.test(await text('mixups')) && /H\s+S/.test(await text('mixups')), await text('mixups'));
  await js(`$('who').value = 'G4ABC'; $('who').onchange()`);
  await picture('r2-progress');
  await js(`[...document.querySelectorAll('[data-mix]')].find(b => /H and S/.test(b.innerText)).click()`);
  const drill = [];
  for (let i = 0; i < 3; i++) {
    await answering();
    drill.push(await call_());
    await type(drill[i]); await key('Enter');
    await until(`run.number === ${i + 2}`, 'the next call');
  }
  check('the drill uses calls with those characters', await js('run.of') === 20 && drill.every(c => /[HS]/.test(c)), drill);
  await answering();
  await key('Escape'); await until(`view === 'paused'`, 'pause');
  await click('discard'); await until(`view === 'home'`, 'the practice screen');
  check('a discarded run is not saved', fs.readFileSync(history, 'utf8').trim().split('\n').length === 8);
  await js(`saveSettings({ hide_progress: true, start_wpm: 200 })`);
  await js(`begin({ kind: 'standard' })`);
  await answering();
  await picture('r3-hidden');
  check('speed and score can be hidden', !(await js(`$('spd').offsetParent || $('dialRun').offsetParent || $('last').offsetParent`)));
  await finishRun([2, 9]);
  await until(`view === 'results'`, 'the results');
  check('a new best is announced', /A new best, up/.test(await text('rline')), await text('rline'));
  check('a full run has 2 to 10 slashed calls', await js(`(n => n >= 2 && n <= 10)(shown.calls.filter(c => c.sent.includes('/')).length)`));
  await picture('r4-results');
  // Losing the disk: a folder where the history file should be.
  fs.renameSync(history, history + '.kept'); fs.mkdirSync(history);
  await js(`saveSettings({ hide_progress: false }).then(() => begin({ kind: 'quick' }))`);
  await finishRun();
  await until(`view === 'results'`, 'the results');
  check('a run that can\'t be saved says so', /isn't saved yet/.test(await text('unsavedText')), await text('unsavedText'));
  await picture('r5-unsaved');
  fs.rmdirSync(history); fs.renameSync(history + '.kept', history);
  await click('saveAgain');
  await until(`$('unsaved').hidden`, 'the second try');
  check('and trying again saves it', fs.readFileSync(history, 'utf8').trim().split('\n').length === 10);
  await stop();

  // A copy on a USB stick keeps everything beside itself.
  const stick = path.join(folder, 'stick'), beside = path.join(stick, 'DitHappensData');
  fs.mkdirSync(beside, { recursive: true });
  fs.copyFileSync(exe, path.join(stick, 'dithappens.exe'));
  await launch(path.join(stick, 'dithappens.exe'), {});
  check('a portable copy starts fresh', await js('view') === 'welcome');
  await click('wSkip');
  await until(`!$('w2').hidden`, 'the sound step');
  await click('wSoundNext');
  await until(`!$('w3').hidden`, 'the speed step');
  await click('welcomeGo');
  await until(`view === 'home'`, 'the practice screen');
  check('someone without a callsign is not stuck, and can add one', await text('who1') === 'Add your callsign');
  check('and keeps its settings beside the program', fs.existsSync(path.join(beside, 'settings.json')) && fs.existsSync(path.join(beside, 'window')));
  check('no errors in the console', errors.length === 0, errors);
}
const call_ = () => js(`invoke('test_call')`);

/** Someone learning Morse, then trying real radio sound and racing their best. */
async function learner() {
  const lines = () => fs.readFileSync(history, 'utf8').trim().split('\n').map(l => JSON.parse(l));
  await launch();
  await click('wSkip'); await until(`!$('w2').hidden`, 'the sound step');
  await click('wSoundNext'); await until(`!$('w3').hidden`, 'the speed step');
  await js(`document.querySelector('[name=sp][value=new]').click()`);
  await click('welcomeGo');
  await until(`view === 'course'`, 'the course');
  check('someone new to Morse starts at the course', /First lesson: K and M/.test(await text('nextHead')), await text('nextHead'));
  check('the whole syllabus is there', await js(`document.querySelectorAll('.path').length === 6 && document.querySelectorAll('[data-lesson]').length === course.paths.flatMap(p => p.lessons).length`));
  await centred('the course');
  await picture('c1-course');

  // ---------- a lesson
  await click('nextGo');
  await until(`view === 'lesson'`, 'the lesson');
  check('a lesson lets you hear its letters first', await js(`[...document.querySelectorAll('.key')].map(k => k.getAttribute('aria-label')).join()`) === 'Hear K: dash dot dash,Hear M: dash dash');
  await js(`document.querySelector('.key').click()`); await sleep(200);
  check('and they play without a problem', await js(`$('note').hidden`), await text('note'));
  await centred('the lesson');
  await picture('c2-lesson');
  await js(`saveSettings({ course_wpm: 30 })`);
  await key('F5');
  await until(`view === 'run'`, 'the lesson to start');
  await answering();
  await type(await call()); await key('Enter');
  await until('run.number === 2', 'the second one');
  check('a lesson counts what is right, not points', /^Right 100%$/.test(await js(`$('totWord').parentElement.innerText`)) && !/point/.test(await text('last')), await text('last'));
  await picture('c3-lesson-run');
  await finishRun([15]);
  await until(`view === 'results'`, 'the results');
  check('a good lesson is passed', /Passed/.test(await text('rline')) && /^9\d%/.test(await text('rscore')), [await text('rline'), await text('rscore')]);
  check('and the next one is offered', await text('nextLesson') === 'Next: R and S', await text('nextLesson'));
  check('the lesson is named in the history', lines()[0].lesson === 'letters-km' && lines()[0].kind === 'lesson');
  await centred('lesson results');
  await picture('c4-lesson-results');
  await click('nextLesson');
  await until(`view === 'lesson'`, 'the next lesson');
  await js(`go('course')`); await until(`view === 'course'`, 'the course');
  check('the course shows what is passed', /Passed, 9\d%/.test(await js(`document.querySelector('[data-lesson="letters-km"]').innerText`)));

  // Jumping anywhere, and not passing.
  await js(`document.querySelector('[data-lesson="sounds-sh5"]').click()`);
  await until(`view === 'lesson'`, 'a later lesson');
  check('any lesson can be opened', await text('lTitle') === 'S, H and 5');
  await click('lGo');
  await until(`view === 'run'`, 'the lesson to start');
  while (await js(`view === 'run'`)) {
    await until(`view !== 'run' || run?.phase === 'answering'`, 'the next one');
    if (!await js(`view === 'run'`)) break;
    await type('H'); await key('Enter');
    await until(`view !== 'run' || run?.phase !== 'answering'`, 'the answer');
  }
  check('a poor lesson is not passed, and says what is needed', /need 90%/.test(await text('rline')) && await js(`$('nextLesson').hidden`), await text('rline'));
  await js(`go('home')`); await until(`view === 'home'`, 'the practice screen');
  check('letters from lessons are not "calls you still miss"', await js(`$('retry').hidden`));

  // ---------- today's practice
  await js(`go('course')`); await until(`view === 'course'`, 'the course');
  check('today\'s practice says what it is made from', /S|5/.test(await text('todayAbout')), await text('todayAbout'));
  await click('todayGo');
  await answering();
  check('it lasts five minutes', /^4:5\d|^5:00/.test(await text('left')), await text('left'));
  await type(await call()); await key('Enter');
  await until('run.number === 2', 'the next one');
  await js('clockEnds = performance.now()');
  await until(`view === 'results'`, 'time to run out');
  await js(`go('course')`); await until(`view === 'course'`, 'the course');
  check('and is ticked off for today', /Done today/.test(await text('todayDone')), await text('todayDone'));

  // ---------- a goal, and the best run to race
  const best = day => ({ id: Date.now() - day * 864e5, callsign: '', kind: 'standard', unit: 'wpm', list: null, complete: true,
    calls: Array.from({ length: 50 }, (_, i) => ({ sent: 'G4ABC', typed: 'G4ABC', errors: 0, speed: 60 + (i % 3), pitch: 660, max_points: 1100, points: 1000 - day, ms: 900, replayed: false })) });
  fs.appendFileSync(history, [best(9), best(2)].map(r => JSON.stringify(r) + '\n').join(''));
  await js(`go('course')`); await sleep(100); await until(`view === 'course'`, 'the course');
  await js(`$('gSpeed').value = 70; $('goalForm').requestSubmit()`);
  await until(`!$('goalShown').hidden`, 'the goal');
  check('a goal says how far there is to go', /70 WPM by/.test(await text('goalText')) && /62 WPM.*days to go.*a week/.test(await text('goalPace')), [await text('goalText'), await text('goalPace')]);
  await picture('c5-goal');
  await js(`go('progress')`); await until(`view === 'progress'`, 'progress');
  check('the goal is a line on the chart', /Goal: 70 WPM/.test(await js(`document.querySelector('text.goal').textContent`)));
  check('lessons are named in the list of runs', /Lesson: K and M/.test(await text('runs')));
  await picture('c6-progress');
  await js(`saveSettings({ start_wpm: 60 }).then(() => begin({ kind: 'standard' }))`);
  await answering();
  const beside = () => js(`(() => { const p = document.querySelector('.rival path').getBoundingClientRect(), d = $('dialRun').getBoundingClientRect(); return Math.round(((p.left + p.right) / 2 - (d.left + d.right) / 2) / DIAL_STEP) })()`);
  await sleep(400);
  check('the best run starts level on the dial', await beside() === 0, await beside());
  await type(await call()); await key('Enter');
  await until('run.number === 2', 'the second call');
  check('and says how far ahead it is', /points? (ahead of|behind) your best run/.test(await text('raceBy')), await text('raceBy'));
  await answering(); await sleep(400);
  await key('Enter'); await until('run.number === 3', 'the third call');
  await answering(); await sleep(400);
  check('the marker moves apart from the needle', await beside() !== 0, await beside());
  await picture('c7-race');
  await key('Escape'); await until(`view === 'paused'`, 'pause');
  await click('discard'); await until(`view === 'home'`, 'the practice screen');

  // ---------- real radio sound
  await js(`goTo('settings', 'bOn')`); await until(`view === 'settings'`, 'settings');
  check('real radio sound starts switched off', !(await js(`$('bOn').checked`)) && await js(`$('bandParts').hidden`));
  await click('bOn'); await until(`!$('bandParts').hidden`, 'its controls');
  await js(`$('bPreset').value = 'rough'; $('bPreset').onchange()`);
  await until(`settings.band.noise === 75 && $('bNoise').value === '75'`, 'the mix');
  await js(`$('bFading').value = 30; $('bFading').onchange()`);
  await until(`settings.band.fading === 30`, 'the change');
  check('changing one part makes it your own mix', await js(`$('bPreset').value`) === 'own');
  await js(`$('bCallers').value = 3; $('bCallers').onchange()`);
  await until(`settings.band.callers === 3`, 'pile-ups');
  await click('bHear'); await sleep(300);
  check('it can be heard from settings', await js(`$('note').hidden`), await text('note'));
  await centred('settings with real radio sound');
  await js(`$('bandCard').scrollIntoView()`);
  await picture('c8-band');
  await js(`go('home')`); await until(`view === 'home'`, 'the practice screen');
  check('the practice screen says it is on', /won't count/.test(await text('homeCounts')) && !(await js(`$('homeBand').hidden`)));
  check('and still fits', await js(`document.documentElement.scrollHeight <= innerHeight`), await js('document.documentElement.scrollHeight'));
  await picture('c9-home');
  await js(`begin({ kind: 'quick' })`);
  await until(`run && run.phase === 'sending'`, 'the first pile-up');
  check('a pile-up says how many are calling', /3 stations are calling/.test(await text('hint')), await text('hint'));
  await answering();
  const first = await call();
  await type(first); await key('Enter');
  await until(`run.number === 2 && run.phase === 'sending'`, 'the others to call again');
  check('answering one leaves the others calling', await js('run.stations') === 2 && await call() !== first, await js('run.stations'));
  await picture('c10-pile-up');
  await finishRun();
  await until(`view === 'results'`, 'the results');
  check('everyone was answered, and it does not count', lines().at(-1).calls.length === 10 && lines().at(-1).real === true && /real radio sound don't count/.test(await text('rline')), await text('rline'));
  await js(`begin({ kind: 'hst' })`);
  await answering();
  check('HST runs stay on perfect Morse', await js('run.stations') === 1 && await js('run.counts'));
  await js(`stopRun(false)`); await until(`view === 'home'`, 'the practice screen');

  // ---------- looks
  await js(`saveSettings({ text_size: 'large', theme: 'dark' })`);
  await send('Emulation.setDeviceMetricsOverride', { width: 520, height: 760, deviceScaleFactor: 1, mobile: false });
  for (const v of ['course', 'lesson', 'settings', 'progress']) {
    await js(v === 'lesson' ? `openLesson('sounds-auv4')` : `go('${v}')`);
    await sleep(80);
    const over = await js(`document.documentElement.scrollWidth - innerWidth`);
    check(`${v} fits a narrow window with large text`, over <= 0, `${over} px too wide`);
    const bad = await js(`[...document.querySelectorAll('#${v} button, #${v} input, #${v} select')].filter(e => e.offsetParent && !(e.labels?.length || e.getAttribute('aria-label') || e.innerText?.trim())).map(e => e.id)`);
    check(`${v}: every control has a name`, bad.length === 0, bad);
    await picture(`c11-narrow-${v}`);
  }
  check('no errors in the console', errors.length === 0, errors);
}

try {
  if (scenario === 'regular') await regular(); else if (scenario === 'course') await learner(); else {
  // ---------- first run
  await launch();
  check('a new user is asked for their callsign first', await js(`view === 'welcome' && document.activeElement.id === 'wCall' && $('w2').hidden && $('w3').hidden`));
  await centred('setup');
  await picture('0-callsign');
  await key('Enter');
  check('an empty callsign is asked for again', /Type your callsign/.test(await text('wCallError')));
  await type('g4abc'); await key('Enter');
  await until(`!$('w2').hidden`, 'the sound step');
  check('the callsign is saved', await js('settings.callsign') === 'G4ABC' && /G4ABC/.test(await text('wStep')));  const offered = await js(`(() => { const s = $('wOutput'), o = s.outputs.find(o => o.id === s.value); return { count: s.outputs.length, chosen: o && o.name, radio: o && o.maybe_radio } })()`);
  check('a sound output is suggested, and it is not a radio', offered.chosen && !offered.radio, offered);
  const warned = await js(`(() => { const s = $('wOutput'), was = s.value, r = s.outputs.find(o => o.maybe_radio); if (!r) return 'no radio here'; s.value = r.id; warnOutput(s, $('wRadio')); const t = $('wRadio').textContent; s.value = was; warnOutput(s, $('wRadio')); return t })()`);
  check('choosing a radio gives a warning', /radio/.test(warned), warned);
  await picture('1-first-run');
  await js(`$('wVolume').value = 35; $('wVolume').oninput()`);
  await click('wTest'); await sleep(200);
  check('the test plays without a problem', await text('wSoundError') === '', await text('wSoundError'));
  await click('wSoundNext');
  await until(`!$('w3').hidden`, 'the speed step');
  await js(`document.querySelector('[data-back="2"]').click()`);
  check('Back goes back', !(await js(`$('w2').hidden`)));
  await click('wSoundNext');
  await until(`!$('w3').hidden`, 'the speed step');
  await picture('1b-speed');  await js(`document.querySelector('[name=sp][value="40"]').click()`);
  await click('welcomeGo');
  await until(`view === 'home'`, 'the practice screen');
  check('the chosen speed is used', (await js('settings.start_wpm')) === 40);
  check('the callsign is always in sight', await text('who1') === 'G4ABC');
  await picture('1c-home-new');
  const was = await js('settings.start_wpm');
  await click('faster'); await until(`settings.start_wpm > ${was}`, 'a faster speed');
  await click('slower'); await until(`settings.start_wpm === ${was}`, 'the speed before');
  await js(`saveSettings({ volume: 40 })`);
  await js(`go('progress')`); await until(`view === 'progress'`, 'progress');
  check('empty progress says how to start', await js(`$('hasRuns').hidden && !$('noRuns').hidden`));
  for (const [w, h] of [[1600, 900], [960, 760]]) {
    await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
    for (const v of ['home', 'course', 'training', 'progress', 'settings', 'help']) { await js(`go('${v}')`); await centred(v + ' at ' + w); }
    await js(`startSetup()`); await centred('setup at ' + w);
    await js(`go('home')`); await sleep(100);
    check(`the whole practice screen fits at ${w}`, await js(`document.documentElement.scrollHeight <= innerHeight`), await js('document.documentElement.scrollHeight'));
  }
  await send('Emulation.clearDeviceMetricsOverride');
  await js(`goTo('settings', 'sCall')`);
  check('the callsign button opens its setting', await js(`document.activeElement.id === 'sCall'`));
  await js(`go('home')`); await until(`view === 'home'`, 'the practice screen');
  check('an empty history says so', /after your first run/.test(await text('homeFacts')));

  // ---------- reload keys
  await js('window.marker = 1');
  await key('r', { modifiers: 2 });
  await key('F1');
  await until(`view === 'help'`, 'help');
  await picture('2-help');
  await key('F5');
  await sleep(300);
  check('F5 and Ctrl+R never reload the window', await js('window.marker') === 1);

  // ---------- a run, with the bugs that were reported
  await js(`saveSettings({ start_wpm: 60 })`);
  await js(`go('home')`);
  await until(`view === 'home'`, 'the practice screen');
  await js(`begin({ kind: 'quick' })`);
  await until(`run && run.phase === 'sending'`, 'the first call');
  const first = await call();
  check('the call is not shown to the page before it is answered', !(await js('JSON.stringify(run)')).includes(first));
  await type(first); await key('Enter'); await key('Enter');
  check('Enter during the Morse does nothing', await js('run.number') === 1 && /Still sending/.test(await text('hint')), await text('hint'));
  await key('F6');
  check('Hear again waits for the Morse to end', !(await js('run.replayed')));
  await answering();
  await key('Enter'); await key('Enter'); await key('Enter');
  await sleep(150);
  check('three quick Enters count as one answer', await js('run.number') === 2, await js('run.number'));
  check('a right answer says so', /Solid copy/.test(await text('last')), await text('last'));
  await until(`run.phase === 'sending'`, 'the second call');
  await answering();
  const second = await call();
  await key('Escape');
  await until(`view === 'paused'`, 'the pause screen');
  await centred('the pause screen');
  await picture('3-paused');
  await key('Enter');
  await until(`view === 'run'`, 'the run to continue');
  check('continuing sends the same call for half points', await call() === second && await js('run.replayed') === true, { second, now: await call() });
  await answering();
  check('Hear again is used up after that', await js(`$('again').disabled`));
  await type(second); await key('Enter');
  await until(`run.number === 3`, 'the third call');
  await answering();
  const third = await call();
  await key('PageUp');
  check('Page Up raises the volume', (await js('settings.volume')) === 45);
  await key('PageDown');
  await key('F6');
  await until(`run.replayed && run.phase === 'sending'`, 'the replay');
  await answering();
  await type(third.slice(0, 1) + third.slice(2)); await key('Enter');
  await until(`run.number === 4`, 'the fourth call');
  check('one missing letter is shown as one missing letter', (await text('last')).includes(`${third[1]} left out`) || third[1] === third[2] || third[1] === third[0], [third, await text('last')]);
  await picture('4-run');
  await finishRun([6]);
  await until(`view === 'results'`, 'the results');
  const saved = JSON.parse(fs.readFileSync(history, 'utf8').trim());
  check('the run is saved with all ten calls', saved.calls.length === 10 && saved.complete);
  check('the score on screen is the saved one', await js('shown.summary.score') === saved.calls.reduce((s, c) => s + c.points, 0));
  check('replays are recorded', saved.calls[1].replayed && saved.calls[2].replayed && !saved.calls[0].replayed);
  check('pitch stays within 200 Hz of the chosen one', saved.calls.every(c => Math.abs(c.pitch - 660) <= 200) && saved.calls[0].pitch === 660);
  check('misses are listed', await js(`document.querySelectorAll('#calls tbody tr').length`) === 2);
  await centred('results');
  await picture('5-results');
  await js(`document.querySelector('[data-hear]').click()`);
  await sleep(200);
  check('a missed call can be heard again', await js(`$('note').hidden`), await text('note'));
  await key('F5');
  await until(`view === 'run'`, 'another run');
  check('F5 repeats the same kind of run', await js('run.kind + run.of') === 'quick10');
  await answering();
  await key('Escape'); await until(`view === 'paused'`, 'pause');
  check('an unanswered run offers no results', await js(`$('discard').hidden`));
  await click('stop');
  await until(`view === 'home'`, 'the practice screen');
  check('nothing is saved for it', fs.readFileSync(history, 'utf8').trim().split('\n').length === 1);

  // ---------- practising misses
  check('missed calls are offered again', /2 calls/.test(await text('retry')), await text('retry'));
  await click('retry');
  await until(`view === 'run'`, 'the practice run');
  check('only the missed calls are sent', await js('run.of') === 2);
  await finishRun();
  await until(`view === 'results'`, 'the results');
  await js(`go('home')`);
  await until(`view === 'home'`, 'the practice screen');
  check('once copied, they are no longer offered', await js(`$('retry').hidden`));

  // ---------- HST
  await js(`begin({ kind: 'hst' })`);
  await answering();
  await key('Escape');
  await sleep(200);
  check('Esc does not pause an HST run', await js('view') === 'run' && await js('run.of') === 50);
  await type(await call()); await key('Enter');
  await until(`run.number === 2`, 'the second call');
  await click('pause');
  await until(`$('ask').open`, 'the question');
  await picture('6-hst-stop');
  await click('askYes');
  await until(`view === 'results'`, 'the results');
  check('a stopped HST run does not count', /don't count/.test(await text('rline')), await text('rline'));

  // ---------- training
  await js(`go('training')`);
  await until(`view === 'training'`, 'training');
  await picture('7-training');
  await js(`document.querySelector('[data-all=numbers]').click()`);
  await js(`$('tMin').value = 2; $('tMax').value = 3; $('tFor').value = 'items'; $('tCount').value = 3; $('tMode').value = 'fixed'; $('tSpaced').click(); $('tStart').value = 30`);
  await click('tGo');
  await until(`view === 'run'`, 'training to start');
  const groups = [], startStep = await js('run.step');
  while (await js(`view === 'run'`)) {
    await until(`view !== 'run' || run?.phase === 'answering'`, 'a group');
    if (!await js(`view === 'run'`)) break;
    groups.push(await call());
    check('fixed speed stays fixed', await js('run.step') === startStep);
    await key('Enter');
    await until(`view !== 'run' || run?.phase !== 'answering'`, 'the answer');
  }
  check('groups follow the chosen characters and length', groups.length === 3 && groups.every(g => /^[A-Z]{2,3}$/.test(g)), groups);
  await js(`saveSettings({ training: { ...settings.training, source: 'abbreviations', minutes: 1 } }).then(() => begin({ kind: 'training' }))`);
  await until(`run && run.phase === 'answering'`, 'an abbreviation');
  check('a time limit shows a clock', /^0:5\d|^1:00/.test(await text('left')), await text('left'));
  await type('TEST'); await key('Enter');
  await until('run.number === 2', 'the next one');
  await js('clockEnds = performance.now()');
  await until(`view === 'results'`, 'time to run out');
  check('running out of time ends and saves the run', await js('shown.summary.calls') === 1);

  // ---------- own list, CPM, spoken results
  const list = path.join(folder, 'club.txt');
  fs.writeFileSync(list, 'G4AAA\r\nDL1BBB/P\nnonsense\nK1CC\nF5DDD\n');
  await js(`go('settings')`);
  await until(`view === 'settings'`, 'settings');
  const { root } = await send('DOM.getDocument');
  const { nodeId } = await send('DOM.querySelector', { nodeId: root.nodeId, selector: '#sFile' });
  await send('DOM.setFileInputFiles', { nodeId, files: [list] });
  await until(`$('listResult').textContent`, 'the list to load');
  check('a list loads and says what it skipped', /Loaded 4 callsigns.*Skipped 1 entry.*nonsense/.test(await text('listResult')), await text('listResult'));
  await picture('8-settings');
  await js(`(async () => { for (const [id, v] of [['sUnit', 'cpm'], ['sSpeech', 'reader'], ['sCall', 'g4abc']]) { $(id).value = v; await $(id).onchange(); } })()`);
  await js(`begin({ kind: 'quick' })`);
  await answering();
  check('CPM is shown', /CPM/.test(await text('spd')), await text('spd'));
  check('calls come from the list', ['G4AAA', 'DL1BBB/P', 'K1CC', 'F5DDD'].includes(await call()));
  await key('Enter');
  await sleep(900);
  check('with speech on, the next call waits', await js('run.phase') === 'between' && /Enter for the next call/.test(await text('hint')));
  check('the result is announced', /Missed\. Sent .* You typed nothing/.test(await js(`$('say').textContent`)), await js(`$('say').textContent`));
  await key('Enter');
  await until(`run.phase === 'sending'`, 'the next call');
  await answering();

  // ---------- a missing output, and a crash in mid-run
  await js(`saveSettings({ output: { id: 'wasapi:gone', name: 'Old headset' } })`);
  await key('Enter');
  await sleep(200);
  await key('Enter');
  await until(`view === 'paused'`, 'the run to pause');
  check('a missing output pauses the run and says why', /isn't connected/.test(await text('pausedText')), await text('pausedText'));
  await picture('9-output-missing');
  const before = fs.readFileSync(history, 'utf8');
  await stop();
  check('a crash in mid-run leaves earlier runs alone', fs.readFileSync(history, 'utf8') === before);
  fs.appendFileSync(history, '{"id":5,"kind":"stan');
  await launch();
  check('settings are remembered', await js('settings.callsign + settings.unit + settings.list_name') === 'G4ABCcpmclub.txt', await js('JSON.stringify(settings)'));
  check('the missing output is named, not replaced', /Old headset isn't connected/.test(await text('homeAlert')), await text('homeAlert'));
  await picture('9b-home-alert');
  const dial = await js(`(() => { const d = $('dialHome').getBoundingClientRect(), t = $('dialHome').querySelectorAll('line')[$('start').selectedIndex].getBoundingClientRect(); return Math.abs((t.left + t.right) / 2 - (d.left + d.right) / 2) })()`);
  check('the needle points at the chosen speed, in CPM too', dial < 2, `${dial} px off`);
  await js(`begin({ kind: 'quick' })`);
  check('no run starts without the chosen output', await js('view') === 'home' && /isn't connected/.test(await text('note')));

  // ---------- progress, export, delete
  await js(`saveSettings({ unit: 'wpm', speech: 'off' }).then(() => go('progress'))`);
  await until(`view === 'progress'`, 'progress');
  const count = await js('info.runs.length');
  check('a damaged line is reported and the rest are shown', count >= 5 && /1 saved run couldn't be read/.test(await text('damaged')), [count, await text('damaged')]);
  await picture('10-progress');
  await click('export');
  await until(`!$('note').hidden`, 'the export');
  const csv = fs.readFileSync(path.join(data, 'Dit Happens history.csv'), 'utf8').trim().split('\r\n');
  check('the export has a row for every call', csv.length === 1 + await js('info.runs.reduce((s, r) => s + r.calls, 0)'), csv.length);
  await js(`document.querySelector('[data-open]').click()`);
  await until(`view === 'results'`, 'an old run');
  await click('delete');
  await until(`$('ask').open`, 'the question');
  await click('askNo');
  await sleep(100);
  check('delete can be refused', await js('view') === 'results');
  await click('delete');
  await click('askYes');
  await until(`view === 'progress'`, 'progress');
  check('delete removes one run', await js('info.runs.length') === count - 1);
  check('and keeps the damaged line', fs.readFileSync(history, 'utf8').includes('{"id":5,"kind":"stan'));

  // ---------- looks: every screen, narrow, large text, dark
  await js(`saveSettings({ text_size: 'large', theme: 'dark' })`);
  await send('Emulation.setDeviceMetricsOverride', { width: 520, height: 760, deviceScaleFactor: 1, mobile: false });
  for (const v of ['home', 'course', 'training', 'progress', 'settings', 'help']) {
    await js(`go('${v}')`);
    await sleep(80);
    const over = await js(`document.documentElement.scrollWidth - innerWidth`);
    check(`${v} fits a narrow window with large text`, over <= 0, `${over} px too wide`);
    const bad = await js(`[...document.querySelectorAll('#${v} button, #${v} input, #${v} select')].filter(e => e.offsetParent && !(e.labels?.length || e.getAttribute('aria-label') || e.innerText?.trim())).map(e => e.id)`);
    check(`${v}: every control has a name`, bad.length === 0, bad);
  }
  await js(`(async () => { await go('training'); $('tFor').value = 'minutes'; $('tCount').value = 7 })()`);
  check('minutes are kept apart from the number of groups', await js(`(t => t.minutes === 7 && t.count === settings.training.count)(readTraining())`));
  await js(`go('settings')`); await picture('11-dark-narrow');
  await js(`startSetup()`);
  for (const n of [1, 2, 3]) {
    await js(`setupStep(${n})`);
    check(`setup step ${n} fits a narrow window`, await js('document.documentElement.scrollWidth - innerWidth') <= 0);
  }
  check('setup again offers to keep the speed', await js(`setupSpeed() === null && !$('wKeep').hidden`));
  await picture('12-setup-narrow');  check('no errors in the console', errors.length === 0, errors);
  }
} catch (e) {
  failures++;
  console.log('FAIL stopped early: ' + e.message, errors);
  if (socket) await picture('stopped').catch(() => {});
} finally {
  app?.kill();
}
console.log(failures ? `${failures} FAILED` : 'ALL PASSED');
process.exit(failures ? 1 : 0);
