# Helping with Dit Happens

Thank you. Most of what we need isn't code.

## Without writing code

- **Use it, and tell us where you hesitated.** That is where it isn't clear enough.
- **Listen.** Does the Morse sound right at your speed? Any clicks?
- **Try it on a Mac, on Linux or with a screen reader.** These have had the least use.

[Open an issue](../../issues/new/choose) for any of these. Issues are public, so leave out anything private.

## With code

1. For anything big, open an issue first, so we can agree before you spend your time.
2. Build it as the [README](README.md#build-it-yourself) says, and read [how the code fits together](docs/architecture.md).
3. Before you send a pull request:

   ```sh
   cargo fmt
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

GitHub then checks it on Windows, Mac and Linux.

**What we look for**

- It works from the keyboard and with a screen reader.
- It uses plain words. Many people using this read English as a second language.
- It keeps scores the same as before.
- It adds a package only if there's no simple way without.

**What we can't accept**

- Anything taken from RufzXP: its code, files, pictures or callsign list. It is free to use, but not open source.
- Lists of real callsigns whose owner hasn't allowed sharing.
- Anything that sends information about the user anywhere.

Contributions are shared under the project's licence, the GPL, version 3 or later.

## Be kind

Be patient and polite, above all with beginners. Everyone started at 5 WPM. People who are unpleasant to others will be asked to stop, and blocked if they don't.
