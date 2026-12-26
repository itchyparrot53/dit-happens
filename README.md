# Dit Happens

[![CI](../../actions/workflows/ci.yml/badge.svg)](../../actions/workflows/ci.yml)
[![Licence: GPL v3 or later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

**Get faster at copying callsigns in Morse code.** You hear a callsign and type it. Get it right and the next one is faster. Miss it and the next one is slower. You soon settle at the edge of what you can copy, which is where practice helps most.

Free, works offline, and needs no account. For Windows, Mac and Linux.

![The practice screen, with a tuning dial showing the starting speed and a large Start button](docs/images/practice.png)

## Download

| Your computer | Get this |
|---|---|
| **Windows** 10 or 11 | [Installer](../../releases/latest/download/DitHappens-windows-setup.exe), or [portable zip](../../releases/latest/download/DitHappens-windows-portable.zip) to run without installing |
| **Mac** with macOS 12 or later, Apple or Intel | [Disk image](../../releases/latest/download/DitHappens-mac.dmg) |
| **Linux** | [AppImage](../../releases/latest/download/DitHappens-linux-x64.AppImage) for most systems, [.deb](../../releases/latest/download/DitHappens-linux-x64.deb) for Ubuntu, Debian and Mint, [.rpm](../../releases/latest/download/DitHappens-linux-x64.rpm) for Fedora |
| **Raspberry Pi** and other 64-bit ARM Linux | [AppImage](../../releases/latest/download/DitHappens-linux-arm64.AppImage), [.deb](../../releases/latest/download/DitHappens-linux-arm64.deb) or [.rpm](../../releases/latest/download/DitHappens-linux-arm64.rpm) |

**Your computer will probably warn you the first time**, because the downloads aren't signed yet. The [installation guide](docs/install.md) shows what you'll see and what to press.

> **This is an early version.** The Mac and Linux versions are built and tested automatically, but we haven't heard from anyone using them yet. If something is wrong, [please say so](../../issues/new/choose).

## What it does

- **Three sensible ways to start:** a full run of 50 calls, a quick 10, or just the calls you still miss
- **Shows what you misheard:** "A left out" or "B heard as 6", and you can hear any call again
- **Remembers everything:** your speed over time, and which characters you mix up, with practice for each pair
- **Training your way:** choose the characters, abbreviations or your own callsign list, with longer gaps for learners
- **Same scoring as RufzXP,** checked against 218 calls recorded from it. There is an HST championship mode too
- **Careful with radios:** it plays only on the sound output you choose, and warns you if that looks like a transceiver
- **Easy to use:** large text, light and dark, everything by keyboard, and results read aloud if you want

| | |
|---|---|
| ![During a run: a large box to type in, with the last answer compared letter by letter below it](docs/images/run.png) | ![Progress: a chart of speed over time and a list of characters that get mixed up](docs/images/progress.png) |

## First run

1. Open Dit Happens and enter your callsign, or choose "I don't have one yet".
2. Play the test sound and set a comfortable volume.
3. Pick a rough speed, then press **Start 50 calls** or **F5**.

| Key | What it does |
|---|---|
| `Enter` | Send your answer |
| `F5` | Start, or go again |
| `F6` | Hear the call again, for half points |
| `Esc` | Pause |
| `Page Up`, `Page Down` | Volume |

The [user guide](docs/guide.md) covers the rest.

## Your data

Everything stays on your computer, in plain files you can open and back up. The app never goes online. The [user guide](docs/guide.md#where-your-files-are) says where the files are.

## Build it yourself

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or later, and [Tauri's requirements](https://v2.tauri.app/start/prerequisites/) for your system. Linux also needs `libasound2-dev`, `libdbus-1-dev` and `patchelf`.

```sh
cd desktop
npm ci
npx tauri build
```

The program appears in `target/release`, and the installers in `target/release/bundle`.

## Help out

You don't have to write code. Telling us how the Morse sounds, or what confused you, is just as useful. See [CONTRIBUTING.md](CONTRIBUTING.md).

| To find out about | Read |
|---|---|
| Installing, and warnings | [docs/install.md](docs/install.md) |
| Using it | [docs/guide.md](docs/guide.md) |
| The scoring formula | [docs/scoring.md](docs/scoring.md) |
| How the code fits together | [docs/architecture.md](docs/architecture.md) |
| Making a release | [docs/releasing.md](docs/releasing.md) |
| What changed | [CHANGELOG.md](CHANGELOG.md) |

## Thanks

Dit Happens exists because of **RufzXP**, by Mathias Kolpe DL4MM and Alessandro Vitiello IV3XYM, which has trained and tested fast operators for two decades. This is a separate program, written from scratch, and is not connected with or endorsed by them. Scores here don't count on [the RufzXP world list](http://www.rufzxp.net/).

## Licence

[GNU General Public License](LICENSE), version 3 or later. You may use, share and change it. If you pass on a changed version, share its source under the same licence.
