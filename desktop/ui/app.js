'use strict';
// The screens. Rules, scores, files and sound all live in the Rust side; this
// file only shows what it is told and passes on what the user does.

const $ = id => document.getElementById(id);
const T = window.__TAURI__;
const invoke = (name, args) => T.core.invoke(name, args);
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const num = n => Math.round(n).toLocaleString();
const plural = (n, one, many) => `${num(n)} ${n === 1 ? one : many || one + 's'}`;
const NEXT_CALL_MS = 350;
const VOLUME_STEP = 5;
/** The computer's voice. Missing from most Linux systems. */
const voice = window.speechSynthesis;

let settings, steps, characters, info = null, testMode = null;
let view = '';
// The run on screen: its latest state, and what the user is waiting for.
let run = null, lastRequest = null, waitingForEnter = false, busy = false;
// Set when a very short sound ends before we are told that it started.
let endedEarly = false;
let nextTimer = 0, soundTimer = 0, clockTimer = 0, clockEnds = 0;
let shown = null, showAllCalls = false;
// The syllabus and how far the user has come, and the lesson being looked at.
let course = null, lessonId = '';

// ---------------------------------------------------------------- speeds

const unitName = () => settings.unit === 'cpm' ? 'CPM' : 'WPM';
const ladder = () => steps[settings.unit];
const toWpm = v => settings.unit === 'cpm' ? v / 5 : v;
const speedText = wpm => `${Math.round(settings.unit === 'cpm' ? wpm * 5 : wpm)} ${unitName()}`;
const nearest = wpm => ladder().reduce((b, v, i, a) => Math.abs(toWpm(v) - wpm) < Math.abs(toWpm(a[b]) - wpm) ? i : b, 0);

function fillSpeeds(select, wpm) {
  const chosen = nearest(wpm);
  select.replaceChildren(...ladder().map((v, i) => new Option(`${v} ${unitName()}`, toWpm(v), false, i === chosen))
    .filter((o, i) => toWpm(ladder()[i]) <= 200 || i === chosen));
}

// ---------------------------------------------------------------- the dial

const DIAL_STEP = 34;

function drawDial(el, racing = false) {
  const wide = settings.unit === 'cpm' ? 4 : 3;
  let s = '';
  ladder().forEach((v, i) => {
    const labelled = i % wide === 0, x = i * DIAL_STEP;
    s += `<line x1="${x}" x2="${x}" y1="0" y2="${labelled ? 30 : 18}" stroke="currentColor" stroke-width="2"/>`;
    if (labelled) s += `<text x="${x}" y="56" text-anchor="middle" font-size="21" font-weight="600" fill="currentColor">${v}</text>`;
  });
  if (racing) s += '<g class="rival"><path d="M-8 88h16l-8-14z" fill="currentColor"/><text x="14" y="86" font-size="14" fill="currentColor">your best run</text></g>';
  else if (info && info.fastest_wpm) {
    const x = nearest(info.fastest_wpm) * DIAL_STEP;
    s += `<path d="M${x - 8} 88h16l-8-14z" fill="currentColor"/><text x="${x + 14}" y="86" font-size="14" fill="currentColor">your best</text>`;
  }
  el.innerHTML = `<svg><g class="scale">${s}</g></svg><div class="needle"></div>`;
}
function tune(el, step) {
  const scale = el.querySelector('.scale').style;
  // A dial that has just been drawn starts in place; after that it slides.
  scale.transition = scale.transform ? '' : 'none';
  scale.transform = `translateX(${el.clientWidth / 2 - step * DIAL_STEP}px)`;
}

// ---------------------------------------------------------------- moving about

const VIEWS = ['welcome', 'home', 'course', 'lesson', 'training', 'run', 'paused', 'results', 'progress', 'settings', 'help'];

function show(name) {
  view = name;
  VIEWS.forEach(v => { $(v).hidden = v !== name; });
  document.body.dataset.view = name;
  $('top').hidden = ['run', 'paused', 'welcome'].includes(name);
  document.querySelectorAll('nav button').forEach(b =>
    b.dataset.go === (name === 'lesson' ? 'course' : name) ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'));
  if (name !== 'run') $(name).querySelector('h1').focus({ preventScroll: true });
  scrollTo(0, 0);
}
async function go(name) {
  notice();
  if (name === 'home') await openHome();
  if (name === 'course') await openCourse();
  if (name === 'training') openTraining();
  if (name === 'progress') await openProgress();
  if (name === 'settings') await openSettings();
  show(name);
  if (name === 'home') tune($('dialHome'), nearest(settings.start_wpm));
}
/** Opens a screen with one of its controls ready to use. */
async function goTo(name, id) {
  await go(name);
  if (!id) return;
  $(id).scrollIntoView({ block: 'center' });
  $(id).focus();
}
function notice(text, kind = 'bad') {
  $('note').hidden = !text;
  $('note').className = 'note ' + kind;
  $('note').textContent = text || '';
}
/** Asks before something that cannot be undone. */
function ask(question, detail, yes, no) {
  $('askTitle').textContent = question;
  $('askText').textContent = detail;
  $('askYes').textContent = yes;
  $('askNo').textContent = no;
  $('ask').returnValue = 'no';
  $('ask').showModal();
  return new Promise(done => $('ask').addEventListener('close', () => done($('ask').returnValue === 'yes'), { once: true }));
}
async function saveSettings(changes) {
  Object.assign(settings, changes);
  try {
    settings = await invoke('save_settings', { settings });
  } catch (e) {
    notice(`Your settings couldn't be saved. ${e}`);
  }
  applyLook();
}
function applyLook() {
  document.documentElement.dataset.theme = settings.theme;
  document.documentElement.dataset.size = settings.text_size;
  $('who1').textContent = settings.callsign || 'Add your callsign';
  $('who1').classList.toggle('empty', !settings.callsign);
  $('who1').setAttribute('aria-label', settings.callsign ? `Your callsign, ${settings.callsign}. Change it` : 'Add your callsign');
}

// ---------------------------------------------------------------- first run

async function startSetup() {
  $('wCall').value = settings.callsign;
  $('wKeep').hidden = !settings.welcomed;
  if (settings.welcomed) {
    $('wKeep').querySelector('b').textContent = speedText(settings.start_wpm);
    $('wKeep').querySelector('input').checked = true;
  }
  showVolume();
  await fillOutputs($('wOutput'), $('wRadio'));
  notice();
  show('welcome');
  setupStep(1);
}
function setupStep(n) {
  [1, 2, 3].forEach(i => { $('w' + i).hidden = i !== n; });
  document.querySelectorAll('.steps i').forEach((bar, i) => bar.classList.toggle('done', i < n));
  $('wStep').textContent = `${n === 1 ? 'Welcome to Dit Happens. ' : settings.callsign ? `Hello, ${settings.callsign}. ` : ''}Step ${n} of 3`;
  $('wCallError').textContent = $('wSoundError').textContent = '';
  if (n === 1) $('wCall').focus();
  else $('w' + n).querySelector('h1').focus();
}
async function setupCallsign(typed) {
  await saveSettings({ callsign: typed });
  setupStep(2);
}
/** The speed picked in setup, or null to leave it as it is. */
function setupSpeed() {
  const value = document.querySelector('[name=sp]:checked').value;
  return value === 'keep' ? null : value === 'new' ? 12 : +value;
}
/** Plays a test, putting any problem next to the button that was pressed. */
async function setupTest(wpm) {
  $('wSoundError').textContent = '';
  const problem = await playTest($('wOutput'), $('wRadio'), wpm);
  if (problem) { setupStep(2); $('wSoundError').textContent = problem; }
}

// ---------------------------------------------------------------- practice screen

async function loadOverview() {
  try {
    info = await invoke('overview');
  } catch (e) {
    info = { runs: [], best: null, fastest_wpm: null, last: null, mix_ups: [], still_missed: 0, damaged: 0, race: null, goal: null };
    notice(`Your history couldn't be read. ${e}`);
  }
}
async function openHome() {
  await loadOverview();
  fillSpeeds($('start'), settings.start_wpm);
  drawDial($('dialHome'));
  const { best, fastest_wpm, last, still_missed } = info;
  $('how').hidden = !!last;
  $('homeCourse').hidden = !!info.runs.length;
  $('homeBand').hidden = !settings.band.on;
  $('homeCounts').textContent = settings.band.on ? "With real radio sound, so it won't count" : 'Counts towards your best score';
  $('homeFacts').innerHTML = best === null && !last
    ? '<span class="muted">Your best score and fastest copy will show here after your first run.</span>'
    : fact('Your best score', best === null ? 'None yet' : num(best)) +
      fact('Fastest clean copy', fastest_wpm ? speedText(fastest_wpm) : 'None yet') +
      (last ? fact('Last run', num(last.score)) : '');
  $('retry').hidden = !still_missed;
  $('retry').querySelector('span').textContent = `The ${plural(still_missed, 'call')} you still miss`;
  const settled = last && last.calls >= 10 && Math.abs(nearest(last.settled_wpm) - nearest(settings.start_wpm)) > 3;
  $('settled').hidden = !settled;
  if (settled) {
    $('settled').textContent = `Use ${speedText(last.settled_wpm)}, where you settled last time`;
    $('settled').onclick = async () => { await saveSettings({ start_wpm: last.settled_wpm }); go('home'); };
  }
  $('homeCalls').textContent = settings.use_list ? `Callsigns from ${settings.list_name}.` : 'Made-up callsigns from around the world.';
  await showOutput();
}
const fact = (label, value) => `<div><span class="muted">${esc(label)}</span><b>${esc(value)}</b></div>`;

const RADIO_WARNING = 'This looks like a radio. If its transmitter is set to follow sound (VOX or data mode), practice Morse could go on the air.';

/** Says where sound goes, or warns above the start buttons if that needs attention. */
async function showOutput() {
  const list = await listOutputs();
  const chosen = settings.output;
  const found = chosen && list.find(o => o.id === chosen.id);
  const problem = !chosen ? 'No sound output chosen yet.'
    : !found ? `${chosen.name} isn't connected. Connect it, or choose another.`
    : found.maybe_radio ? `Sound plays on ${found.name}. ${RADIO_WARNING}` : '';
  $('homeAlert').hidden = !problem;
  $('homeAlert').querySelector('span').textContent = problem;
  $('homeSound').textContent = problem ? '' : `Sound plays on ${found.name}.`;
}
async function listOutputs() {
  try { return await invoke('outputs'); } catch { return []; }
}

// ---------------------------------------------------------------- choosing a sound output

/** Fills a list of outputs. Never picks a radio on the user's behalf. */
async function fillOutputs(select, warning) {
  const list = await listOutputs();
  const chosen = settings.output;
  const options = [];
  let value = chosen ? chosen.id : '';
  if (chosen && !list.some(o => o.id === chosen.id)) options.push(new Option(`${chosen.name} (not connected)`, chosen.id));
  if (!chosen) {
    const usual = list.find(o => o.default && !o.maybe_radio);
    if (usual) value = usual.id;
    else options.push(new Option(list.length ? 'Choose one' : 'No sound output found', ''));
  }
  options.push(...list.map(o => new Option(o.name + (o.default ? ', default' : ''), o.id)));
  select.replaceChildren(...options);
  select.value = value;
  select.outputs = list;
  warnOutput(select, warning);
}
function warnOutput(select, warning) {
  const o = select.outputs.find(o => o.id === select.value);
  warning.textContent = o && o.maybe_radio ? RADIO_WARNING : '';
}
async function useOutput(select, warning) {
  warnOutput(select, warning);
  const o = select.outputs.find(o => o.id === select.value);
  if (o) await saveSettings({ output: { id: o.id, name: o.name } });
  return !!o || !!settings.output;
}

// ---------------------------------------------------------------- a run

/** The best run, while racing against it. */
let racing = null;

async function begin(request) {
  if (busy) return;
  busy = true;
  endedEarly = false;
  notice();
  try {
    run = await invoke('start_run', { request });
  } catch (e) {
    notice(e);
    return;
  } finally {
    busy = false;
  }
  lastRequest = request;
  waitingForEnter = false;
  await loadOverview();
  const lesson = run.kind === 'lesson';
  racing = run.counts && settings.race ? info.race : null;
  drawDial($('dialRun'), !!racing);
  $('nWord').hidden = lesson;
  $('totWord').textContent = lesson ? 'Right' : 'Score';
  $('againWord').textContent = lesson ? 'Hear again' : 'Hear again, half points';
  $('raceBy').textContent = '';
  $('raceBy').hidden = !racing;
  document.body.classList.toggle('hideProgress', settings.hide_progress);
  $('last').innerHTML = '<p class="muted">After each answer, you will see what was sent.</p>';
  $('entry').value = '';
  $('pause').firstChild.textContent = run.can_pause ? 'Pause' : 'Stop';
  $('pause').querySelector('kbd').hidden = !run.can_pause;
  setClock();
  show('run');
  await nextCall();
}
function setRun(state) {
  run = state;
  $('n').textContent = run.number;
  $('of').textContent = run.of;
  $('ofPart').hidden = run.time_left !== null;
  $('spd').textContent = `${run.speed} ${unitName()}`;
  $('tot').textContent = run.kind !== 'lesson' ? num(run.score) : run.accuracy === null ? '–' : percent(run.accuracy);
  showRace();
  $('again').disabled = run.replayed || run.phase !== 'answering';
  tune($('dialRun'), run.step);
}
/** Moves the best run's marker to the same call, and says who is ahead. */
function showRace() {
  if (!racing) return;
  const answered = run.phase === 'finished' ? run.of : run.number - 1;
  const rival = $('dialRun').querySelector('.rival'), wpm = racing.wpm[run.number - 1];
  rival.classList.toggle('gone', wpm === undefined);
  if (wpm !== undefined) rival.style.transform = `translateX(${nearest(wpm) * DIAL_STEP}px)`;
  if (!answered || racing.score[answered - 1] === undefined) return;
  const ahead = run.score - racing.score[answered - 1];
  $('raceBy').textContent = ahead === 0 ? 'Level with your best run' : `${plural(Math.abs(ahead), 'point')} ${ahead > 0 ? 'ahead of' : 'behind'} your best run`;
}
async function nextCall() {
  clearTimeout(nextTimer);
  waitingForEnter = false;
  await listen(() => invoke('next_call'));
}
/** Runs a command that starts a sound, and shows the result. */
async function listen(command) {
  let state;
  try {
    state = await command();
  } catch (e) {
    return soundFailed(e);
  }
  if (!state) return;
  setRun(state);
  if (state.phase === 'sending' && endedEarly) soundEnded();
  else if (state.phase === 'sending') {
    hint(state.stations > 1 ? `${state.stations} stations are calling. Type any one of them`
      : state.number === 1 ? 'Listen, and type what you hear' : 'Listen');
    // If the sound never ends, something is wrong with the output.
    clearTimeout(soundTimer);
    soundTimer = setTimeout(() => soundFailed('The sound output stopped responding.'), state.sound_seconds * 1000 + 4000);
  }
  endedEarly = false;
  $('entry').focus();
}
const hint = text => { $('hint').textContent = text; };

T.event.listen('sent', () => {
  if (run && run.phase === 'sending') soundEnded();
  else endedEarly = true;
});
function soundEnded() {
  clearTimeout(soundTimer);
  run.phase = 'answering';
  $('again').disabled = run.replayed;
  hint('Press Enter to send your answer');
}
T.event.listen('sound-failed', e => { if (view === 'run') soundFailed(e.payload); });

async function answer() {
  if (waitingForEnter) {
    voice?.cancel();
    return nextCall();
  }
  if (busy || !run || run.phase === 'between') return;
  if (run.phase === 'sending') return hint('Still sending. Press Enter once it ends.');
  busy = true;
  try {
    const before = run.step;
    const got = await invoke('answer', { typed: $('entry').value });
    if (!got) return;
    $('entry').value = '';
    setRun(got.run);
    const said = describe(got.call);
    // Points mean nothing in a lesson.
    const verdict = (got.run.kind === 'lesson' ? said.replace(/ [\d,.\s]+ points?\.$/, '') : said) + (got.run.step > before ? ' Speeding up.' : got.run.step < before ? ' Slowing down.' : '');
    $('last').innerHTML = `<p class="verdict ${got.call.errors ? 'bad' : 'good'}">${esc(verdict)}</p>${comparison(got.call.marks)}`;
    if (got.finished) return finish(got.finished);
    if (settings.speech === 'off') {
      hint('');
      nextTimer = setTimeout(nextCall, NEXT_CALL_MS);
    } else {
      waitingForEnter = true;
      hint('Press Enter for the next call');
      speak(got.call.errors ? `Missed. Sent ${spell(got.call.sent)}. You typed ${got.call.typed ? spell(got.call.typed) : 'nothing'}.`
        : `Solid copy. ${got.call.points} points.`);
    }
  } catch (e) {
    notice(e);
  } finally {
    busy = false;
  }
}
const SAY = { '/': 'slash', '.': 'stop', ',': 'comma', '?': 'question mark', '=': 'equals' };
const spell = text => [...text].map(c => SAY[c] || c).join(' ');

function speak(text) {
  if (settings.speech === 'voice' && voice) {
    voice.cancel();
    voice.speak(new SpeechSynthesisUtterance(text));
  } else {
    // A screen reader only reads the region when its text changes.
    $('say').textContent = '';
    setTimeout(() => { $('say').textContent = text + ' Press Enter for the next call.'; }, 50);
  }
}

/** Says in words what was misheard. */
function describe(call) {
  const points = plural(call.points, 'point');
  if (!call.errors) return `Solid copy. ${points}.`;
  if (!call.typed) return 'No answer. 0 points.';
  const wrong = call.marks.filter(m => m.sent !== m.typed);
  const right = call.marks.length - wrong.length;
  // Too different to compare letter by letter.
  if (2 * right < call.sent.length) return `Missed. ${points}.`;
  const parts = wrong.map(m => !m.typed ? `${m.sent} left out` : !m.sent ? `extra ${m.typed}` : `${m.sent} heard as ${m.typed}`);
  const shifted = call.errors > wrong.length ? ` It counts as ${call.errors} errors, because the letters after it moved.` : '';
  return `Missed: ${parts.join(', ')}.${shifted} ${points}.`;
}
function comparison(marks) {
  const cell = (c, m) => {
    const kind = m.sent === m.typed ? '' : !m.typed ? 'missing' : !m.sent ? 'extra' : 'x';
    return `<td class="${kind}">${c ? esc(c) : '<span aria-label="nothing">–</span>'}</td>`;
  };
  return `<table class="cmp"><tr><th scope="row">Sent</th>${marks.map(m => cell(m.sent, m)).join('')}</tr>
    <tr><th scope="row">You typed</th>${marks.map(m => cell(m.typed, m)).join('')}</tr></table>`;
}

async function hearAgain() {
  if (run && run.phase === 'answering' && !run.replayed) await listen(() => invoke('replay'));
  $('entry').focus();
}

async function pause() {
  if (!run || run.phase === 'finished') return;
  if (!run.can_pause) return stopHst();
  const was = run.phase, heardTwice = run.replayed;
  const state = await invoke('pause', { soundFailed: false });
  if (!state) return;
  leaveRun();
  run = state;
  showPaused('Paused', was === 'between' ? 'The next call is ready when you are.'
    : heardTwice && was === 'answering' ? "You've heard this call twice, so you'll go straight back to your answer."
    : run.kind === 'lesson' ? 'The same one will be sent again.'
    : 'The same call will be sent again, for half points, just like Hear again.');
}
async function soundFailed(why) {
  if (!run || run.phase === 'finished') return;
  const state = await invoke('pause', { soundFailed: true });
  leaveRun();
  if (state) run = state;
  showPaused('Sound stopped', `${why} Your run is paused and you haven't lost any points.`);
}
function leaveRun() {
  clearTimeout(nextTimer);
  clearTimeout(soundTimer);
  clearInterval(clockTimer);
  voice?.cancel();
  waitingForEnter = false;
}
function showPaused(title, text) {
  $('pausedTitle').textContent = title;
  $('pausedText').textContent = text;
  $('stop').textContent = run.number > 1 ? 'Stop and see results' : 'Stop';
  $('discard').hidden = run.number === 1;
  show('paused');
  $('cont').focus();
}
async function resume() {
  let state;
  try {
    state = await invoke('resume');
  } catch (e) {
    return soundFailed(e);
  }
  if (!state) return;
  if (state.phase === 'sending') $('entry').value = '';
  show('run');
  await listen(async () => state);
  setClock();
  if (state.phase === 'answering') hint('Press Enter to send your answer');
  if (state.phase === 'between') await nextCall();
}
async function stopHst() {
  const stop = await ask('Stop this run?', 'Calls you have answered are saved, but an unfinished run can\'t be a best score.', 'Stop the run', 'Keep going');
  if (stop && view === 'run') stopRun(true);
  else $('entry').focus();
}
async function stopRun(save) {
  leaveRun();
  const finished = await invoke('stop_run', { save });
  run = null;
  if (finished) await finish(finished);
  else if (lastRequest && lastRequest.kind === 'lesson') openLesson(lastRequest.id);
  else go({ training: 'training', today: 'course' }[lastRequest && lastRequest.kind] || 'home');
}

function setClock() {
  clearInterval(clockTimer);
  $('clock').hidden = run.time_left === null;
  if (run.time_left === null) return;
  clockEnds = performance.now() + run.time_left * 1000;
  const tick = async () => {
    const left = Math.max(0, Math.ceil((clockEnds - performance.now()) / 1000));
    $('left').textContent = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
    if (left > 0 || busy) return;
    clearInterval(clockTimer);
    await stopRun(true);
    if (view !== 'results') notice("Time's up. No answers were given, so nothing was saved.", 'plain');
  };
  clockTimer = setInterval(tick, 250);
  tick();
}

async function finish(finished) {
  leaveRun();
  run = null;
  if (finished.run.summary.lesson) await loadCourse();
  showResults(finished.run, finished);
  const last = finished.run.calls[finished.run.calls.length - 1];
  if (settings.end_signal && settings.speech === 'off' && finished.run.summary.complete) {
    // The Morse for "end of message". Missing it matters to nobody.
    invoke('play_sample', { text: '+', wpm: wpmOf(finished.run, last), pitch: last.pitch }).catch(() => {});
  }
}

// ---------------------------------------------------------------- results

const KINDS = { standard: '50 calls', quick: 'Quick 10', hst: 'HST rules', training: 'Training', review: 'Practising misses', lesson: 'Lesson', daily: "Today's practice" };
const percent = share => `${Math.floor(share * 100 + 1e-9)}%`;
/** What a run was, in a few words. */
const kindText = s => (s.lesson && titles[s.lesson] ? `Lesson: ${titles[s.lesson]}` : KINDS[s.kind]) + (s.real && !s.lesson ? ', real radio sound' : '');
const wpmOf = (detail, call) => detail.unit === 'cpm' ? call.speed / 5 : call.speed;
const dateText = id => new Date(id).toLocaleString(undefined, { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });

/** `finished` is present when the run has just ended. */
function showResults(detail, finished) {
  shown = detail;
  const { summary, calls } = detail;
  const missed = calls.filter(c => c.errors), saved = !(finished && finished.save_error);
  const lesson = !!summary.lesson;
  $('rhead').textContent = `${kindText(summary)}, ${dateText(summary.id)}${summary.complete ? '' : ', stopped early'}`;
  $('rscore').innerHTML = lesson ? `${percent(summary.accuracy)} <small>right</small>` : `${num(summary.score)} <small>${summary.score === 1 ? 'point' : 'points'}</small>`;
  $('rline').textContent = lesson ? lessonVerdict(detail) : verdictFor(summary, finished);
  const onward = finished && detail.passed && course && course.next;
  $('nextLesson').hidden = !onward;
  if (onward) {
    $('nextLesson').textContent = `Next: ${titles[course.next]}`;
    $('nextLesson').onclick = () => openLesson(course.next);
  }
  $('traceBlock').hidden = lesson;
  $('unsaved').hidden = saved;
  if (!saved) $('unsavedText').textContent = `This run isn't saved yet. ${finished.save_error}`;
  $('fix').hidden = !missed.length || !saved;
  $('fix').textContent = missed.length === 1 ? `Practise the ${lesson ? 'one' : 'call'} you missed` : `Practise the ${missed.length} you missed`;
  $('fix').onclick = () => begin({ kind: 'missed', run: summary.id });
  $('goAgain').hidden = !finished;
  // The most useful button stands out: on to the next lesson, or the misses.
  $('fix').classList.toggle('main', !onward && !lesson && !$('fix').hidden);
  $('goAgain').classList.toggle('main', !onward && (lesson || $('fix').hidden));
  $('delete').hidden = !saved;
  const speeds = calls.map(c => wpmOf(detail, c)), times = calls.map(c => c.ms).sort((a, b) => a - b);
  $('rfacts').innerHTML = fact('Correct', `${summary.correct} of ${summary.calls}`) +
    (lesson ? fact('Each letter at', speedText(Math.max(...speeds))) :
    fact('Fastest clean copy', summary.fastest_wpm ? speedText(summary.fastest_wpm) : 'None') +
    fact('Slowest to fastest', `${speedText(Math.min(...speeds)).split(' ')[0]} to ${speedText(Math.max(...speeds))}`)) +
    fact('Usual time to answer', `${(times[times.length >> 1] / 1000).toFixed(1)} s`);
  $('trace').innerHTML = trace(detail);
  showAllCalls = !missed.length;
  drawCalls();
  show('results');
}
function lessonVerdict({ summary, passed }) {
  if (!summary.complete) return 'Stopped early. Finish a lesson to pass it.';
  if (passed) return course && !course.next ? "Passed, and that's every lesson in the course." : 'Passed.';
  return `Not quite. You need ${percent(course ? course.pass : 0.9)} to pass, and it's fine to go over it again.`;
}
function verdictFor(s, finished) {
  if (s.kind === 'daily') return s.complete ? "That's today's practice done." : 'Every bit helps. Come back for the rest any time.';
  if (s.kind === 'training' || s.kind === 'review') return "Practice like this doesn't count towards your best score.";
  if (s.real) return "Runs with real radio sound don't count towards your best score.";
  if (!s.complete) return "Runs stopped early don't count towards your best score.";
  if (s.kind === 'quick') return "Short runs are for practice and don't count towards your best score.";
  if (!finished) return `You settled at about ${speedText(s.settled_wpm)}.`;
  const best = finished.previous_best;
  if (best === null) return 'Your first full run. This is the score to beat.';
  if (s.score > best) return `A new best, up ${plural(s.score - best, 'point')}.`;
  if (s.score === best) return 'Exactly equal to your best.';
  if (s.score > best * 0.9) return `${plural(best - s.score, 'point')} short of your best.`;
  return `You settled at about ${speedText(s.settled_wpm)}.`;
}
function drawCalls() {
  const rows = shown.calls.filter(c => showAllCalls || c.errors);
  const missed = shown.calls.some(c => c.errors);
  $('callsTitle').textContent = shown.summary.lesson ? (!missed ? 'Every one was solid copy' : showAllCalls ? 'Everything sent' : 'What you missed')
    : !missed ? 'Every call was solid copy' : showAllCalls ? 'All calls' : 'Calls you missed';
  $('allCalls').hidden = !missed;
  $('allCalls').textContent = showAllCalls ? 'Show only misses' : 'Show all calls';
  $('calls').innerHTML = `<table class="list"><thead><tr><th>Sent</th><th>You typed</th><th>What happened</th><th>Speed</th><th>Points</th><th>Time</th><th><span class="sr">Hear it</span></th></tr></thead><tbody>${
    rows.map(c => `<tr><td class="c">${esc(c.sent)}</td><td class="c">${typedText(c)}</td><td>${esc(what(c))}</td><td>${speedText(wpmOf(shown, c))}</td><td>${num(c.points)}</td><td>${(c.ms / 1000).toFixed(1)} s</td>
      <td><button class="btn small" data-hear="${shown.calls.indexOf(c)}" aria-label="Hear ${esc(c.sent)}">Hear</button></td></tr>`).join('')}</tbody></table>`;
}
const typedText = c => !c.typed ? '<span class="muted">nothing</span>' : c.marks.map(m =>
  m.sent === m.typed ? esc(m.typed) : !m.typed ? '<span class="missing">–</span>' : `<span class="${m.sent ? 'x' : 'extra'}">${esc(m.typed)}</span>`).join('');
function what(c) {
  const twice = c.replayed ? 'heard twice' : '';
  if (!c.errors) return twice || 'correct';
  const said = describe(c).replace(/^Missed: |^Missed\. |^No answer\. /, '').split('. ')[0].replace(/\.$/, '');
  const words = !c.typed ? 'no answer' : /points?$/.test(said) ? 'mostly wrong' : said;
  return twice ? `${words}; ${twice}` : words;
}
/** Charts are drawn at their real width, so their text stays readable. */
function chartWidth() {
  const main = document.querySelector('main'), edge = getComputedStyle(main);
  return Math.max(320, main.clientWidth - parseFloat(edge.paddingLeft) - parseFloat(edge.paddingRight));
}
function trace(detail) {
  const W = chartWidth(), H = 220, speeds = detail.calls.map(c => Math.round(wpmOf(detail, c) * (settings.unit === 'cpm' ? 5 : 1)));
  const low = Math.min(...speeds), high = Math.max(...speeds), room = Math.max(2, (high - low) * 0.1);
  const x = i => 50 + i * (W - 70) / Math.max(1, speeds.length - 1);
  const y = v => H - 28 - (v - low + room) * (H - 48) / (high - low + 2 * room);
  const label = v => `<text x="8" y="${y(v) + 4}">${v}</text>`;
  return `<svg class="chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="Speed ran from ${speeds[0]} to ${speeds[speeds.length - 1]} ${unitName()}, highest ${high}">
    ${label(high)}${high === low ? '' : label(low)}
    <polyline fill="none" stroke="var(--control)" stroke-width="1.5" points="${speeds.map((v, i) => `${x(i)},${y(v)}`).join(' ')}"/>
    ${detail.calls.map((c, i) => c.errors
      ? `<path d="M${x(i) - 5} ${y(speeds[i]) - 5}l10 10m0-10l-10 10" stroke="var(--bad)" stroke-width="2.5"/>`
      : `<circle cx="${x(i)}" cy="${y(speeds[i])}" r="5" fill="var(--good)"/>`).join('')}
    <text x="${W / 2}" y="${H - 7}" text-anchor="middle">Dot: correct. Cross: missed.</text></svg>`;
}
async function saveAgain() {
  try {
    await invoke('save_again');
    $('unsaved').hidden = true;
    $('delete').hidden = false;
    $('fix').hidden = !shown.calls.some(c => c.errors);
    notice('Your run is saved.', 'plain');
  } catch (e) {
    $('unsavedText').textContent = `This run still isn't saved. ${e}`;
  }
}
async function copyResults() {
  const s = shown.summary;
  const text = [`Dit Happens, ${dateText(s.id)}: ${num(s.score)} points, ${s.correct} of ${s.calls} correct`,
    ...shown.calls.map((c, i) => `${i + 1}\t${c.sent}\t${c.typed}\t${speedText(wpmOf(shown, c))}\t${c.points}`)].join('\n');
  try {
    await navigator.clipboard.writeText(text);
    notice('Results copied. You can paste them anywhere.', 'plain');
  } catch {
    notice("The results couldn't be copied.");
  }
}
async function deleteRun() {
  if (!await ask('Delete this run?', `${dateText(shown.summary.id)}, ${plural(shown.summary.score, 'point')}. This can't be undone here.`, 'Delete run', 'Keep it')) return;
  try {
    await invoke('delete_run', { id: shown.summary.id });
  } catch (e) {
    return notice(`The run couldn't be deleted. ${e}`);
  }
  await go('progress');
  notice('Run deleted.', 'plain');
}

// ---------------------------------------------------------------- progress

let operator = null, allRuns = false;

async function openProgress() {
  await loadOverview();
  if (!course) await loadCourse();
  const names = [...new Set(info.runs.map(r => r.callsign))].sort();
  if (operator === null || !names.includes(operator)) operator = names.length > 1 && names.includes(settings.callsign) ? settings.callsign : '*';
  $('whoRow').hidden = names.length < 2;
  $('who').replaceChildren(new Option('Everyone', '*'), ...names.map(n => new Option(n || 'No callsign', n)));
  $('who').value = operator;
  drawProgress();
  $('mixups').innerHTML = info.mix_ups.length
    ? `<table class="list"><thead><tr><th>Sent</th><th>You typed</th><th>Times</th><th><span class="sr">Practise</span></th></tr></thead><tbody>${
      info.mix_ups.map((m, i) => `<tr><td class="c">${esc(m.sent)}</td><td class="c">${esc(m.typed)}</td><td>${m.count}</td><td><button class="btn small" data-mix="${i}">Practise ${esc(m.sent)} and ${esc(m.typed)}</button></td></tr>`).join('')}</tbody></table>`
    : '<p class="muted">None yet. A pair shows here once you\'ve mixed it up twice.</p>';
  $('retry2').hidden = !info.still_missed;
  $('retry2').textContent = `Practise ${plural(info.still_missed, 'call')} you still miss`;
  $('damaged').hidden = !info.damaged;
  $('damaged').textContent = `${plural(info.damaged, 'saved run')} couldn't be read. The original is still in your history file.`;
}
function drawProgress() {
  const empty = !info.runs.length && !info.damaged;
  $('noRuns').hidden = !empty;
  $('hasRuns').hidden = empty;
  const runs = info.runs.filter(r => operator === '*' || r.callsign === operator);
  const scored = runs.filter(r => r.counts && r.fastest_wpm).reverse().slice(-30);
  $('progressTitle').textContent = headline(scored);
  $('trend').innerHTML = scored.length > 1 ? trend(scored)
    : '<div class="card muted">Finish two 50-call runs and your speed over time will show here.</div>';
  const rows = allRuns ? runs : runs.slice(0, 20);
  $('runs').innerHTML = runs.length ? `<table class="list"><thead><tr><th>Date</th><th>Type</th><th>Score</th><th>Correct</th><th>Fastest clean</th><th><span class="sr">Open</span></th></tr></thead><tbody>${
    rows.map(r => `<tr><td>${dateText(r.id)}</td><td>${esc(kindText(r))}${r.complete ? '' : ', stopped early'}</td><td>${r.lesson ? percent(r.accuracy) : num(r.score)}</td><td>${r.correct} of ${r.calls}</td><td>${r.fastest_wpm ? speedText(r.fastest_wpm) : 'None'}</td>
      <td><button class="btn small" data-open="${r.id}" aria-label="Open run from ${dateText(r.id)}">Open</button></td></tr>`).join('')}</tbody></table>`
    : '<p class="muted">Your runs will be listed here.</p>';
  $('moreRuns').hidden = rows.length === runs.length;
  $('moreRuns').textContent = `Show all ${runs.length} runs`;
  $('export').hidden = !info.runs.length;
}
function headline(scored) {
  if (scored.length < 6) return 'Your progress';
  const mean = list => list.reduce((sum, r) => sum + r.fastest_wpm, 0) / list.length;
  const gain = mean(scored.slice(-3)) - mean(scored.slice(0, 3));
  if (gain < 1) return 'Your progress';
  return `You're copying ${speedText(gain)} faster than when this chart starts`;
}
function trend(runs) {
  const W = chartWidth(), H = 220, d = runs.map(r => Math.round(r.fastest_wpm * (settings.unit === 'cpm' ? 5 : 1)));
  const goal = settings.goal && Math.round(settings.goal.wpm * (settings.unit === 'cpm' ? 5 : 1));
  const low = Math.min(...d), high = Math.max(...d), span = Math.max(1, Math.max(high, goal || 0) - low);
  const x = i => 60 + i * (W - 100) / (d.length - 1), y = v => H - 45 - (v - low) * (H - 85) / span;
  const day = r => new Date(r.id).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
  const line = v => `<line x1="60" x2="${W - 40}" y1="${y(v)}" y2="${y(v)}" stroke="var(--line)"/><text x="14" y="${y(v) + 4}">${v}</text>`;
  return `<svg class="chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="Fastest clean copy in your last ${d.length} full runs: first ${d[0]}, latest ${d[d.length - 1]}, best ${high} ${unitName()}${goal ? `, goal ${goal}` : ''}">
    ${line(high)}${high === low ? '' : line(low)}
    ${goal && goal >= low ? `<line class="goal" x1="60" x2="${W - 40}" y1="${y(goal)}" y2="${y(goal)}"/><text class="goal" x="64" y="${y(goal) - 8}">Goal: ${speedText(settings.goal.wpm)} by ${dayText(settings.goal.due)}</text>` : ''}
    <polyline fill="none" stroke="var(--good)" stroke-width="3" points="${d.map((v, i) => `${x(i)},${y(v)}`).join(' ')}"/>
    ${d.map((v, i) => `<circle cx="${x(i)}" cy="${y(v)}" r="4.5" fill="var(--good)"/>`).join('')}
    <text x="60" y="${H - 12}">${day(runs[0])}</text><text x="${W - 40}" y="${H - 12}" text-anchor="end">${day(runs[runs.length - 1])}</text></svg>`;
}
async function openRun(id) {
  try {
    if (!course) await loadCourse();
    showResults(await invoke('run_detail', { id }));
  } catch (e) {
    notice(e);
  }
}
async function exportCsv() {
  try {
    notice(`Saved to ${await invoke('export_csv')}`, 'plain');
  } catch (e) {
    notice(`The export didn't work. ${e}`);
  }
}

// ---------------------------------------------------------------- course

const DAY = 86_400_000;
const GOALS = [10, 12, 15, 18, 20, 22, 25, 28, 30, 32, 35, 40, 45, 50, 60, 70, 80, 100];
const dayText = ms => new Date(ms).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: new Date(ms).getFullYear() === new Date().getFullYear() ? undefined : 'numeric' });
/** Lesson names, by id. */
let titles = {};

async function loadCourse() {
  try {
    course = await invoke('course_view');
    titles = Object.fromEntries(course.paths.flatMap(p => p.lessons).map(l => [l.id, l.title]));
  } catch (e) {
    course = null;
    notice(`The course couldn't be opened. ${e}`);
  }
}
async function openCourse() {
  await loadOverview();
  await loadCourse();
  if (!course) return;
  const { next, today, practised } = course, tried = Object.keys(course.standings).length > 0;
  const lesson = next && lessons().find(l => l.id === next);
  $('nextHead').textContent = !next ? 'Every lesson passed' : `${tried ? 'Next lesson' : 'First lesson'}: ${lesson.title}`;
  $('nextAbout').textContent = !next ? 'Well done. Go back to any lesson to keep it fresh.' : lesson.about;
  $('nextGo').hidden = !next;
  $('nextGo').textContent = tried ? 'Carry on' : 'Start here';
  $('todayAbout').textContent = todayText(today);
  const days = new Set(practised.map(id => new Date(id).toDateString()));
  const week = Array.from({ length: 7 }, (_, i) => new Date(Date.now() - i * DAY).toDateString()).filter(d => days.has(d)).length;
  const done = days.has(new Date().toDateString());
  $('todayDone').textContent = done ? `Done today. ${plural(week, 'day')} in the last seven.` : week ? `${plural(week, 'day')} in the last seven.` : '';
  $('todayGo').textContent = done ? 'Do five more minutes' : 'Start five minutes';
  $('cSpeed').replaceChildren(...[12, 15, 18, 20, 22, 25, 30].map(v => new Option(speedText(v), v)));
  $('cSpeed').value = settings.course_wpm;
  if (!$('cSpeed').value) $('cSpeed').prepend(new Option(speedText(settings.course_wpm), settings.course_wpm, true, true));
  drawGoal();
  $('paths').innerHTML = course.paths.map((p, i) => {
    const passed = p.lessons.filter(l => (course.standings[l.id] || {}).passed).length;
    return `<section class="path" aria-labelledby="path${i}"><div class="titleRow"><h3 id="path${i}">${i + 1}. ${esc(p.title)}</h3><span class="muted">${passed} of ${p.lessons.length} passed</span></div>
      <p class="muted">${esc(p.about)}</p><ol class="lessons">${p.lessons.map(l => {
        const s = course.standings[l.id], state = s && s.passed ? 'passed' : s ? 'tried' : l.id === next ? 'next' : '';
        const words = s && s.passed ? `Passed, ${percent(s.best)}` : s ? `Best ${percent(s.best)}` : l.id === next ? 'Up next' : 'Not tried';
        return `<li><button class="tile ${state}" data-lesson="${esc(l.id)}"><b>${esc(l.title)}</b><span>${words}</span></button></li>`;
      }).join('')}</ol></section>`;
  }).join('');
}
const lessons = () => course.paths.flatMap(p => p.lessons);
const inWords = list => list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} and ${list[list.length - 1]}`;
function todayText({ learning, characters: hard, missed }) {
  const on = hard.length ? `extra ${inWords(hard)}` : '';
  if (learning) return `Five minutes on the characters you've learned${on ? `, with ${on}` : ''}.`;
  const back = missed ? `${plural(missed, 'call')} you still miss` : '';
  const parts = [back, on].filter(Boolean);
  return parts.length ? `Five minutes of callsigns, with ${parts.join(' and ')}.`
    : 'Five minutes of callsigns. Once you have a few runs, it will be made from what you find hard.';
}

function drawGoal() {
  const { goal } = settings, state = info.goal;
  $('goalForm').hidden = !!goal;
  $('goalShown').hidden = !goal;
  if (!goal) {
    const now = info.fastest_wpm || 0;
    const ahead = GOALS.filter(v => v > now);
    $('gSpeed').replaceChildren(...(ahead.length ? ahead : [Math.ceil(now / 10) * 10 + 10]).map(v => new Option(speedText(v), v)));
    $('gSpeed').value = GOALS.find(v => v >= now + 4) || $('gSpeed').value;
    return;
  }
  const now = state && state.now_wpm, left = Math.ceil((goal.due - Date.now()) / DAY), reached = state && state.reached;
  $('goalText').textContent = reached ? `You did it: ${speedText(goal.wpm)}, copied cleanly in a full run.` : `Copy callsigns at ${speedText(goal.wpm)} by ${dayText(goal.due)}.`;
  const from = goal.from_wpm ? Math.min(goal.from_wpm, goal.wpm - 1) : 0;
  $('goalBar').value = reached ? 1 : now ? Math.max(0, Math.min(1, (now - from) / (goal.wpm - from))) : 0;
  const more = goal.wpm - (now || 0);
  $('goalPace').textContent = reached ? 'Time for a new one?'
    : !now ? 'Finish a run of 50 calls to see how far you are.'
    : left < 1 ? `The day has passed. Your recent best is ${speedText(now)}. Set a new date and carry on.`
    : more <= 0 ? 'You have been this fast before. Do it once more to reach your goal.'
    : `Your recent best is ${speedText(now)}, with ${plural(left, 'day')} to go. ${left >= 14 ? `That's about ${(more * (settings.unit === 'cpm' ? 5 : 1) / (left / 7)).toFixed(1)} ${unitName()} a week.` : ''}`;
}
async function setGoal() {
  const due = new Date();
  due.setMonth(due.getMonth() + +$('gWhen').value);
  await saveSettings({ goal: { wpm: +$('gSpeed').value, set: Date.now(), due: due.getTime(), from_wpm: info.goal ? info.goal.now_wpm : info.fastest_wpm } });
  await loadOverview();
  drawGoal();
  $('goalClear').focus();
}

async function openLesson(id) {
  notice();
  await loadCourse();
  if (!course) return;
  const all = lessons(), at = all.findIndex(l => l.id === id), lesson = all[at];
  const path = course.paths.find(p => p.lessons.includes(lesson));
  const s = course.standings[id];
  lessonId = id;
  $('lPath').textContent = `${path.title}, lesson ${path.lessons.indexOf(lesson) + 1} of ${path.lessons.length}`;
  $('lTitle').textContent = lesson.title;
  $('lAbout').textContent = lesson.about;
  const few = lesson.characters.length > 0 && lesson.characters.length <= 7;
  $('lHear').hidden = !few;
  $('lKeys').innerHTML = few ? [...lesson.characters].map(c => {
    const marks = [...course.patterns[c]];
    return `<button class="key" data-key="${esc(c)}" aria-label="Hear ${esc(SAY[c] || c)}: ${marks.map(m => m === '-' ? 'dash' : 'dot').join(' ')}"><b>${esc(c)}</b><span aria-hidden="true">${marks.map(m => `<i class="${m === '-' ? 'dah' : 'dit'}"></i>`).join('')}</span></button>`;
  }).join('') : '';
  $('lFacts').innerHTML = fact('To copy', lesson.count) + fact(lesson.wpm ? 'Speed' : 'Each letter at', speedText(lesson.wpm || settings.course_wpm)) +
    fact('To pass', percent(course.pass)) + fact('Your best', s ? percent(s.best) : 'Not tried');
  $('lBefore').hidden = at === 0;
  $('lAfter').hidden = at === all.length - 1;
  $('lBefore').onclick = () => openLesson(all[at - 1].id);
  $('lAfter').onclick = () => openLesson(all[at + 1].id);
  show('lesson');
}
const startLesson = () => begin({ kind: 'lesson', id: lessonId });

// ---------------------------------------------------------------- training

const SETS = { letters: /[A-Z]/, numbers: /[0-9]/, symbols: /[^A-Z0-9]/ };

function openTraining() {
  const t = settings.training;
  $('tSource').querySelector('[value=list]').disabled = !settings.list_name;
  $('tSource').value = t.source === 'list' && !settings.list_name ? 'callsigns' : t.source;
  for (const [name, set] of Object.entries(SETS)) {
    $(name).innerHTML = [...characters].filter(c => set.test(c)).map(c =>
      `<button type="button" class="chip" data-char="${esc(c)}" aria-pressed="${t.characters.includes(c)}">${esc(c)}</button>`).join('');
  }
  $('tMin').value = t.min_len;
  $('tMax').value = t.max_len;
  $('tSeparate').checked = t.separate;
  $('tFor').value = t.minutes ? 'minutes' : 'items';
  $('tCount').value = t.minutes || t.count;
  $('tSlashed').value = t.slashed_percent;
  $('tMode').value = t.speed_mode;
  fillSpeeds($('tStart'), t.start_wpm);
  $('tSpaced').checked = t.letter_wpm > 0;
  $('tLetters').value = t.letter_wpm || 18;
  trainingParts();
}
function trainingParts() {
  const source = $('tSource').value;
  $('forGroups').hidden = source !== 'groups';
  $('forCalls').hidden = source !== 'callsigns' && source !== 'list';
  $('lettersRow').hidden = !$('tSpaced').checked;
  $('tFor').options[0].textContent = { groups: 'groups', abbreviations: 'abbreviations' }[source] || 'callsigns';
  $('tCount').max = $('tFor').value === 'minutes' ? 59 : 999;
  document.querySelectorAll('[data-all]').forEach(b => {
    b.firstChild.textContent = [...$(b.dataset.all).children].every(c => c.getAttribute('aria-pressed') === 'true') ? 'Clear all' : 'Select all';
  });
}
function readTraining() {
  const n = (id, low, high) => Math.min(high, Math.max(low, Math.round(+$(id).value) || low));
  const min = n('tMin', 1, 12), timed = $('tFor').value === 'minutes';
  return {
    source: $('tSource').value,
    characters: [...document.querySelectorAll('.chip[aria-pressed=true]')].map(b => b.dataset.char).join(''),
    min_len: min, max_len: Math.max(min, n('tMax', 1, 12)), separate: $('tSeparate').checked,
    count: timed ? settings.training.count : n('tCount', 1, 999), minutes: timed ? n('tCount', 1, 59) : 0, slashed_percent: n('tSlashed', 0, 100),
    speed_mode: $('tMode').value, start_wpm: +$('tStart').value, letter_wpm: $('tSpaced').checked ? n('tLetters', 8, 60) : 0,
  };
}
async function startTraining() {
  await saveSettings({ training: readTraining() });
  await begin({ kind: 'training' });
}

// ---------------------------------------------------------------- settings

/** Settings that are a plain value in one control. */
const PLAIN = { sPitch: 'pitch', sVary: 'vary_pitch', sEnd: 'end_signal', sCall: 'callsign', sUnit: 'unit', sTheme: 'theme', sSize: 'text_size', sHide: 'hide_progress', sRace: 'race', sSpeech: 'speech' };

/** Real radio sound: its sliders, and some mixes to start from. */
const BAND = { bNoise: 'noise', bFading: 'fading', bNearby: 'nearby', bUneven: 'uneven' };
const MIXES = {
  quiet: { noise: 25, fading: 15, nearby: 10, uneven: 20 },
  busy: { noise: 50, fading: 50, nearby: 50, uneven: 40 },
  rough: { noise: 75, fading: 70, nearby: 60, uneven: 60 },
};
function showBand() {
  const { band } = settings;
  $('bOn').checked = band.on;
  $('bandParts').hidden = !band.on;
  for (const [id, key] of Object.entries(BAND)) {
    $(id).value = band[key];
    $(id).nextElementSibling.textContent = `${band[key]}%`;
  }
  const same = Object.keys(MIXES).find(m => Object.entries(MIXES[m]).every(([key, value]) => band[key] === value));
  $('bPreset').value = same || 'own';
  $('bCallers').value = band.callers;
}
async function changeBand(changes) {
  await saveSettings({ band: { ...settings.band, ...changes } });
  showBand();
}

async function openSettings() {
  for (const [id, key] of Object.entries(PLAIN)) {
    if ($(id).type === 'checkbox') $(id).checked = settings[key];
    else $(id).value = settings[key];
  }
  $('sSpeech').querySelector('[value=voice]').disabled = !voice;
  showVolume();
  showBand();
  $('sCalls').value = settings.use_list ? 'list' : 'made';
  $('sCalls').querySelector('[value=list]').disabled = !settings.list_name;
  $('sCalls').querySelector('[value=list]').textContent = settings.list_name || 'My own list (load one first)';
  $('listResult').textContent = '';
  await fillOutputs($('sOutput'), $('sRadio'));
}
function showVolume() {
  $('sVolume').value = $('wVolume').value = settings.volume;
  document.querySelectorAll('[data-volume]').forEach(el => { el.textContent = `${settings.volume}%`; });
}
/** Plays a sample on the output chosen in `select`. Returns what went wrong, if anything. */
async function playTest(select, warning, wpm) {
  if (!await useOutput(select, warning)) return 'Choose a sound output first.';
  try {
    await invoke('play_sample', { text: 'VVV TEST', wpm, pitch: null });
    return '';
  } catch (e) {
    return String(e);
  }
}
async function loadList(file) {
  if (!file) return;
  if (file.size > 5_000_000) return notice('That file is too big for a callsign list.');
  try {
    const got = await invoke('load_list', { name: file.name, text: await file.text() });
    settings = got.settings;
    await openSettings();
    const skipped = got.skipped ? ` Skipped ${got.skipped === 1 ? '1 entry that isn\'t a callsign' : num(got.skipped) + ' entries that aren\'t callsigns'}, such as ${got.examples.map(([line, text]) => `"${text}" on line ${line}`).slice(0, 2).join(' and ')}.` : '';
    $('listResult').textContent = `Loaded ${plural(got.calls, 'callsign')}.${skipped}`;
  } catch (e) {
    notice(e);
  }
}
let volumeTimer = 0;
function changeVolume(value) {
  settings.volume = Math.max(0, Math.min(100, value));
  showVolume();
  if (view === 'run') hint(`Volume ${settings.volume}%`);
  clearTimeout(volumeTimer);
  volumeTimer = setTimeout(() => saveSettings({}), 60);
}

// ---------------------------------------------------------------- wiring

function wire() {
  const click = (id, action) => { $(id).onclick = action; };
  document.querySelectorAll('[data-go]').forEach(b => { b.onclick = () => goTo(b.dataset.go, b.dataset.at); });
  document.querySelectorAll('[data-run]').forEach(b => { b.onclick = () => begin({ kind: b.dataset.run }); });
  $('start').onchange = async () => { await saveSettings({ start_wpm: +$('start').value }); tune($('dialHome'), nearest(settings.start_wpm)); };
  const step = by => {
    const to = $('start').selectedIndex + by;
    if (to < 0 || to >= $('start').options.length) return;
    $('start').selectedIndex = to;
    $('start').onchange();
  };
  click('slower', () => step(-1));
  click('faster', () => step(1));
  click('hearStart', () => invoke('play_sample', { text: 'VVV TEST', wpm: +$('start').value, pitch: null }).then(() => notice(), notice));

  // First run
  $('w1').onsubmit = e => {
    e.preventDefault();
    const typed = $('wCall').value.trim();
    if (/[a-z0-9]/i.test(typed)) return setupCallsign(typed);
    $('wCallError').textContent = 'Type your callsign, or choose "I don\'t have one yet".';
    $('wCall').focus();
  };
  click('wSkip', () => setupCallsign(''));
  document.querySelectorAll('[data-back]').forEach(b => { b.onclick = () => setupStep(+b.dataset.back); });
  $('wOutput').onchange = () => useOutput($('wOutput'), $('wRadio'));
  $('wVolume').oninput = () => changeVolume(+$('wVolume').value);
  click('wTest', () => setupTest(settings.start_wpm));
  click('wSoundNext', async () => {
    // With no output at all, setup can still be finished; the practice screen says what is missing.
    if (!await useOutput($('wOutput'), $('wRadio')) && $('wOutput').outputs.length) {
      $('wSoundError').textContent = 'Choose a sound output first.';
    } else setupStep(3);
  });
  click('hear', () => setupTest(setupSpeed() || settings.start_wpm));
  click('welcomeGo', async () => {
    const wpm = setupSpeed(), beginner = document.querySelector('[name=sp]:checked').value === 'new';
    await saveSettings({ welcomed: true, ...(wpm && { start_wpm: wpm, training: { ...settings.training, start_wpm: wpm } }) });
    go(beginner ? 'course' : 'home');
  });

  // Run
  $('entry').onkeydown = e => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    if (!e.repeat) answer();
  };
  click('again', hearAgain);
  click('pause', pause);
  click('cont', resume);
  click('stop', () => stopRun(true));
  click('discard', () => stopRun(false));

  // Results
  click('goAgain', () => begin(lastRequest));
  click('allCalls', () => { showAllCalls = !showAllCalls; drawCalls(); });
  click('delete', deleteRun);
  click('saveAgain', saveAgain);
  click('copyResults', copyResults);
  $('calls').onclick = e => {
    const b = e.target.closest('[data-hear]');
    if (!b) return;
    const c = shown.calls[b.dataset.hear];
    invoke('play_sample', { text: c.sent, wpm: wpmOf(shown, c), pitch: c.pitch }).then(() => notice(), notice);
  };

  // Progress
  $('who').onchange = () => { operator = $('who').value; drawProgress(); };
  $('runs').onclick = e => { const b = e.target.closest('[data-open]'); if (b) openRun(+b.dataset.open); };
  $('mixups').onclick = e => {
    const b = e.target.closest('[data-mix]');
    if (b) { const m = info.mix_ups[b.dataset.mix]; begin({ kind: 'mixup', sent: m.sent, typed: m.typed }); }
  };
  click('moreRuns', () => { allRuns = true; drawProgress(); });
  click('export', exportCsv);

  // Course
  click('nextGo', () => openLesson(course.next));
  click('todayGo', () => begin({ kind: 'today' }));
  $('goalForm').onsubmit = e => { e.preventDefault(); setGoal(); };
  click('goalClear', async () => { await saveSettings({ goal: null }); await loadOverview(); drawGoal(); $('gSpeed').focus(); });
  $('cSpeed').onchange = () => saveSettings({ course_wpm: +$('cSpeed').value });
  $('paths').onclick = e => { const b = e.target.closest('[data-lesson]'); if (b) openLesson(b.dataset.lesson); };
  $('lKeys').onclick = e => {
    const b = e.target.closest('[data-key]');
    if (b) invoke('play_sample', { text: b.dataset.key, wpm: settings.course_wpm, pitch: null }).then(() => notice(), notice);
  };
  click('lGo', startLesson);

  // Training
  $('training').onchange = e => {
    if (e.target.id === 'tFor') $('tCount').value = $('tFor').value === 'minutes' ? 5 : settings.training.count;
    trainingParts();
  };
  $('training').onclick = e => {
    const chip = e.target.closest('.chip'), all = e.target.closest('[data-all]');
    if (chip) chip.setAttribute('aria-pressed', chip.getAttribute('aria-pressed') !== 'true');
    if (all) {
      const chips = [...$(all.dataset.all).children], on = chips.some(c => c.getAttribute('aria-pressed') !== 'true');
      chips.forEach(c => c.setAttribute('aria-pressed', on));
    }
    if (chip || all) trainingParts();
  };
  click('tGo', startTraining);

  // Settings
  for (const [id, key] of Object.entries(PLAIN)) {
    $(id).onchange = async () => {
      const el = $(id);
      await saveSettings({ [key]: el.type === 'checkbox' ? el.checked : key === 'pitch' ? +el.value : el.value });
      if (key === 'callsign') el.value = settings.callsign;
    };
  }
  $('sOutput').onchange = () => useOutput($('sOutput'), $('sRadio'));
  $('sVolume').oninput = () => changeVolume(+$('sVolume').value);
  click('sTest', async () => notice(await playTest($('sOutput'), $('sRadio'), settings.start_wpm)));
  $('bOn').onchange = () => changeBand({ on: $('bOn').checked });
  $('bPreset').onchange = () => { if (MIXES[$('bPreset').value]) changeBand(MIXES[$('bPreset').value]); };
  $('bCallers').onchange = () => changeBand({ callers: +$('bCallers').value });
  for (const [id, key] of Object.entries(BAND)) {
    $(id).oninput = () => { $(id).nextElementSibling.textContent = `${$(id).value}%`; };
    $(id).onchange = () => changeBand({ [key]: +$(id).value });
  }
  click('bHear', () => invoke('play_band').then(() => notice(), notice));
  click('setupAgain', startSetup);
  $('sCalls').onchange = () => saveSettings({ use_list: $('sCalls').value === 'list' });
  click('sLoad', () => $('sFile').click());
  $('sFile').onchange = () => { loadList($('sFile').files[0]); $('sFile').value = ''; };

  addEventListener('keydown', onKey);
  addEventListener('resize', () => {
    if (view === 'home') tune($('dialHome'), nearest(settings.start_wpm));
    if (view === 'run' && run) tune($('dialRun'), run.step);
  });
}
function onKey(e) {
  if ($('ask').open) return;
  const inRun = view === 'run' || view === 'paused';
  const keys = {
    F1: () => { if (!inRun && settings.welcomed) go('help'); },
    F5: () => {
      if (view === 'home') begin({ kind: 'standard' });
      if (view === 'training') startTraining();
      if (view === 'lesson') startLesson();
      if (view === 'results' && !$('goAgain').hidden) begin(lastRequest);
    },
    F6: () => { if (view === 'run') hearAgain(); },
    Escape: () => { if (view === 'run' && run && run.can_pause) pause(); },
    PageUp: inRun && (() => changeVolume(settings.volume + VOLUME_STEP)),
    PageDown: inRun && (() => changeVolume(settings.volume - VOLUME_STEP)),
  };
  // The window is a browser underneath: F5 and Ctrl+R would reload it.
  const reload = (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r';
  if (reload || keys[e.key]) e.preventDefault();
  if (keys[e.key] && !e.repeat) keys[e.key]();
  else if (keys[e.key] && e.key.startsWith('Page')) keys[e.key]();
}

async function main() {
  const boot = await invoke('boot');
  settings = boot.settings;
  steps = { wpm: boot.wpm_steps, cpm: boot.cpm_steps };
  characters = boot.characters;
  testMode = boot.test;
  $('version').textContent = boot.version;
  applyLook();
  wire();
  if (settings.welcomed || testMode === 'auto') await go('home');
  else await startSetup();
  requestAnimationFrame(() => requestAnimationFrame(() => invoke('log_mark', { name: 'ready' })));
  if (testMode === 'auto') autorun();
}

/** A silent 50-call run without a user, for measuring speed and memory. */
async function autorun() {
  await saveSettings({ start_wpm: 200 });
  await begin({ kind: 'standard' });
  let turn = 0;
  const watch = setInterval(async () => {
    if (view === 'results') {
      clearInterval(watch);
      invoke('log_mark', { name: `autorun-done calls=${shown.summary.calls} correct=${shown.summary.correct}` });
    } else if (run && run.phase === 'answering' && !busy) {
      const sent = await invoke('test_call');
      if (!sent || run.phase !== 'answering') return;
      $('entry').value = turn++ % 2 ? sent : sent.slice(0, -1);
      answer();
    }
  }, 40);
}

main().catch(e => { document.body.textContent = `Dit Happens couldn't start. ${e}`; });
