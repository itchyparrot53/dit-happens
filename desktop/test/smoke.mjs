// Starts a built app and lets it do a silent 50-call run by itself. Works on
// Windows, Mac and Linux, with or without a sound card.
// Usage: node smoke.mjs <path to the program>
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const LIMIT_MS = 180_000;
const program = path.resolve(process.argv[2]);
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'dithappens-smoke-'));
const data = path.join(folder, 'data'), marks = path.join(folder, 'marks.txt');
const posix = process.platform !== 'win32';

const app = spawn(program, {
  stdio: 'inherit',
  // An AppImage starts the app as a second program. As a group, both can be stopped.
  detached: posix,
  env: {
    ...process.env,
    DITHAPPENS_TEST: 'auto',
    DITHAPPENS_DATA: data,
    DITHAPPENS_MARKS: marks,
    // Build machines have no graphics card and no FUSE.
    WEBKIT_DISABLE_DMABUF_RENDERER: '1',
    APPIMAGE_EXTRACT_AND_RUN: '1',
  },
});
let closed = null;
app.on('error', e => { closed = e.message; });
app.on('exit', code => { closed ??= `it closed with code ${code}`; });

function stop(problem) {
  try { posix ? process.kill(-app.pid) : app.kill(); } catch { /* already closed */ }
  console.log(problem ? `FAIL ${problem}` : 'ok   the app started, finished a 50-call run and saved it');
  process.exit(problem ? 1 : 0);
}

const began = Date.now();
setInterval(() => {
  const seen = fs.existsSync(marks) ? fs.readFileSync(marks, 'utf8') : '';
  if (seen.includes('autorun-done')) {
    if (!seen.includes('calls=50 correct=25')) return stop(`unexpected result: ${seen}`);
    const runs = fs.readFileSync(path.join(data, 'history.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line));
    if (runs.length !== 1 || runs[0].calls.length !== 50 || !runs[0].complete) return stop('the run was not saved properly');
    return stop();
  }
  if (closed) return stop(`the app did not stay open: ${closed}`);
  if (Date.now() - began > LIMIT_MS) return stop(seen.includes('ready') ? 'the run never finished' : 'the window never became ready');
}, 250);
