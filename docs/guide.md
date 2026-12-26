# User guide

## A run

1. Set your starting speed on the **Practice** screen. **Hear it** plays a sample.
2. Press **Start 50 calls** (or F5), or **Quick 10** for a warm-up.
3. Listen, type what you hear, and press **Enter**. You can type while it is still sending, but Enter only counts once the call has finished.
4. The next call follows at once: one step faster if you were right, one step slower if not.

Capital letters don't matter. If "/" is hard to reach, a dash works too. Pressing Enter with nothing typed counts as a miss.

**Hear again (F6)** repeats the call once, for half points. The clock starts again.

**Pause (Esc)** stops the run. When you continue, the same call is sent again for half points, so pausing is never a way to gain. If the sound itself fails, you lose nothing.

## Results

You see your score, a chart of your speed, and the calls you missed. **Hear** plays any call again at its original speed. **Practise the ones you missed** sends just those, a little slower.

*Fastest clean copy* is the fastest call you got right first time, without hearing it again.

Only complete runs of 50 calls count towards your best score. Quick runs, training and practice don't.

## Progress

Your speed over time, the characters you mix up, and every run you've done. A pair such as H and S appears once you've confused it twice, with a button to practise it. **Export as CSV** saves everything for a spreadsheet, in your Downloads folder.

If several people share the computer, each can enter their own callsign, and Progress can show one at a time.

## Training

| Setting | What it means |
|---|---|
| **Practise** | Groups of characters you choose, common abbreviations and Q codes, made-up callsigns, or your own list |
| **After each answer** | Let the speed go up and down, only up, or stay the same |
| **Longer gaps between letters** | Each letter is sent quickly, with extra space between them. This helps learners hear a letter's sound instead of counting dots |
| **Finish after** | A number of groups, or a number of minutes |

**HST** follows championship rules: 50 calls, five of them with a slash, and no pausing.

## Practising your own callsigns

In Settings, under **Callsigns to practise**, load a text file with one callsign per line. Super Check Partial files (`.scp`) from contest programs work too. Scores from your own list are kept apart, because an easy list would make them unfair.

The built-in callsigns are made up from real national patterns. Any match with a real station is chance.

## With a radio connected

Many radios appear on your computer as a sound output, often named "USB Audio CODEC". Morse sent there could go on the air if the radio is set to transmit when it hears sound.

Dit Happens never chooses such an output for you, warns you if you do, and never moves from the output you chose to another. **The surest protection is to switch off VOX and data modes, or the radio, before you practise.**

On Linux, if you unplug your headphones, the system itself may move the call being sent to another output. The app notices before the next call and pauses.

## With a screen reader

In Settings, set **Read each result aloud** to **With my screen reader**. The next call then waits for Enter, so speech never covers the Morse. Everything works from the keyboard. We'd especially like to [hear from blind operators](../../../issues/new/choose) about what could be better.

## Where your files are

| System | Folder |
|---|---|
| Windows | `%APPDATA%\app.dithappens.desktop` |
| Windows, portable | `DitHappensData`, beside the program |
| Mac | `~/Library/Application Support/app.dithappens.desktop` |
| Linux | `~/.local/share/app.dithappens.desktop` |

`history.jsonl` holds your runs and `settings.json` your settings. To move to another computer, close the app and copy the folder. A folder called `DitHappensData` beside the program also works for a Linux AppImage.
