# Installing Dit Happens

Only download it from this project's [Releases page](../../../releases/latest).

**Why the warning?** Windows and macOS warn about programs whose maker hasn't paid for, or been granted, a certificate. Dit Happens doesn't have one yet. The warning means "we don't know who made this", not "this is harmful". The source is public, and the downloads are built from it by GitHub, not on someone's own computer.

## Windows 10 and 11

1. Download [DitHappens-windows-setup.exe](../../../releases/latest/download/DitHappens-windows-setup.exe) and open it.
2. If you see "Windows protected your PC", choose **More info**, then **Run anyway**.
3. Press **Install**. It doesn't need administrator rights.

The app uses WebView2, which is part of Windows 11 and up-to-date Windows 10. If it's missing, the installer fetches it from Microsoft.

**To remove it:** Settings, Apps, Dit Happens, Uninstall. Your scores are kept, unless you tick the box to delete them.

### Without installing, or on a USB stick

1. Download [DitHappens-windows-portable.zip](../../../releases/latest/download/DitHappens-windows-portable.zip).
2. Right-click it and choose **Extract All**. Don't run the app from inside the zip.
3. Open `Dit Happens.exe`.

Your scores and settings are kept in the `DitHappensData` folder beside the program, so keep the two together.

## Mac (macOS 12 or later)

The same download works on Apple and Intel Macs.

1. Download [DitHappens-mac.dmg](../../../releases/latest/download/DitHappens-mac.dmg), open it, and drag Dit Happens to Applications.
2. Open Dit Happens. macOS will refuse, because the app isn't registered with Apple. Close the message.
3. Open **System Settings**, then **Privacy & Security**. Scroll down and press **Open Anyway**.
4. Confirm with **Open**. You only do this once. ([Apple's own instructions](https://support.apple.com/en-us/102445))

On a Mac laptop, hold **Fn** to use F5 and F6. To reach buttons with Tab, turn on **Keyboard navigation** in System Settings, Keyboard.

**To remove it:** drag it from Applications to the Bin.

## Linux

It needs a system from about 2022 or later: Ubuntu 22.04, Debian 12, Mint 21, a current Fedora, or newer. On a Raspberry Pi, use 64-bit Raspberry Pi OS (Bookworm or later) and the files with `arm64` in the name.

**Ubuntu, Debian, Mint, Raspberry Pi OS**

```sh
sudo apt install ./DitHappens-linux-x64.deb
```

**Fedora**

```sh
sudo dnf install ./DitHappens-linux-x64.rpm
```

**Anything else: AppImage**

```sh
chmod +x DitHappens-linux-x64.AppImage
./DitHappens-linux-x64.AppImage
```

If it says FUSE is missing, install your system's FUSE 2 package (`libfuse2` on Ubuntu 22.04, `libfuse2t64` on 24.04), or add `--appimage-extract-and-run` to the command.

## If something goes wrong

| Problem | Try this |
|---|---|
| No sound | Settings, Sound: check the output and volume, then press **Test sound** |
| "Your chosen sound output isn't connected" | Connect it, or pick another. The app never switches by itself, in case the other one is a radio |
| An empty window on Linux | Start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1` in front of the command. This is a known problem with some graphics drivers |
| Linux shows only odd names like "plughw" | Your system has no PulseAudio or PipeWire. Those give proper names and let several programs play at once |

Still stuck? [Tell us](../../../issues/new/choose).

## Check a download

Each release has a `SHA256SUMS.txt`. To compare, run one of these and look for the same long number:

```powershell
Get-FileHash DitHappens-windows-setup.exe
```

```sh
shasum -a 256 DitHappens-mac.dmg
sha256sum DitHappens-linux-x64.AppImage
```

## Updating

The app doesn't check for updates. To update, install the new version over the old one. Your scores stay.
