# How the code fits together

```mermaid
graph LR
  UI["Screens<br/>desktop/ui"] -->|start, answer, replay| APP["Desktop app<br/>desktop/src-tauri"]
  APP --> CORE["Rules<br/>core"]
  APP -->|Morse samples| SOUND["Sound output"]
  APP --> FILES[("history.jsonl<br/>settings.json")]
```

| Folder | Contents |
|---|---|
| `core/` | The rules: scoring, speeds, callsigns, runs, and Morse as sound samples |
| `desktop/src-tauri/` | The window, files and sound output, using [Tauri](https://tauri.app) and [cpal](https://github.com/RustAudio/cpal) |
| `desktop/ui/` | The screens, in plain HTML, CSS and JavaScript. No framework and no build step |
| `desktop/test/` | Programs that use the built app the way a person would |
| `reference-data/` | Results recorded from RufzXP, to check the scoring |
| `tools/` | Helpers for making a release |

## Rules we keep

1. **`core` never touches the screen, disk, clock or sound card.** Time and chance are passed in. That makes it easy to test, and to use in a web version one day.
2. **The screens hold no rules.** They show what the Rust side tells them. The call being sent never reaches the page until it has been answered.
3. **Sound goes only where the user chose.** The output may be a radio, so on any failure the run pauses. Nothing ever falls back to another output. See `audio.rs`.
4. **Saved runs are never rewritten,** except to delete one, and then the old file is kept as `history.bak`. A damaged line is skipped and reported, not thrown away.
5. **Nothing goes online.**
6. **Lesson names never change.** Each lesson in `course.rs` has an id that is saved with its runs, and progress through the course is worked out from those runs. Titles and descriptions can change freely.
7. **Only perfect Morse counts.** A run with real radio sound is marked `real` and never becomes a best score, so scores still compare with RufzXP.

## Differences between systems

| | Windows | Mac | Linux |
|---|---|---|---|
| Web view | WebView2 | WebKit | WebKitGTK |
| Sound | WASAPI | Core Audio | PulseAudio or PipeWire, else ALSA |
| Output unplugged | Reported by the system | Reported by the system | Checked before each call |
| Computer's voice | Yes | Yes | Usually missing |

## Testing

```sh
cargo test --workspace
```

These two need a built app. Both are silent, and use their own folders, so your own scores are safe.

```sh
node desktop/test/smoke.mjs target/release/dithappens
node desktop/test/e2e.mjs target/release/dithappens.exe some/empty/folder
```

The first works everywhere. The second is for Windows only and tries nearly every feature. Add `9334 regular` for its second set of checks, and `9335 course` for the course and real radio sound.

| Setting | Effect |
|---|---|
| `DITHAPPENS_TEST=auto` | Mutes the app, does one 50-call run by itself, and adds a silent sound output for computers without a sound card |
| `DITHAPPENS_TEST=manual` | Mutes the app and lets a test script see the call being sent |
| `DITHAPPENS_DATA` | The folder to use instead of the usual one |
| `DITHAPPENS_MARKS` | A file that receives timing marks |

No test can tell whether Morse sounds right. If you change `keyer.rs`, `band.rs` or `audio.rs`, please listen to it.
