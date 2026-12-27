<div align="center">

<img src="docs/logo.png" width="112" alt="LaneKit logo">

# LaneKit

**A Dock, a Notch, Mission Control and a better Alt+Tab for Windows 11.**

One native program written in Rust. No Electron, no admin rights, no account.

[![Windows 11](https://img.shields.io/badge/Windows-11-2340F0?style=flat-square)](#install)
[![Latest release](https://img.shields.io/github/v/release/drexjgobgt/lanekit?style=flat-square&color=2340F0)](https://github.com/drexjgobgt/lanekit/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-2021-B7410E?style=flat-square&logo=rust&logoColor=white)](app/Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3FA66A?style=flat-square)](LICENSE)
[![Last commit](https://img.shields.io/github/last-commit/drexjgobgt/lanekit?style=flat-square&color=5B6B8C)](https://github.com/drexjgobgt/lanekit/commits/main)

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Performance](#performance) · [Privacy](#privacy-and-safety) · [Contributing](#contributing)

<img src="docs/images/hero.gif" width="860" alt="Alt+Tab, Control Center and Mission Control in LaneKit">

</div>

## Features

| | |
|---|---|
| **Dock** | Magnification, running dots, drag to reorder, pinned apps. Hides when a window covers it. |
| **Notch** | Clock, battery, desktops and live messages for music, charging, timers and notifications. It grows only as wide as it needs to. |
| **Control Center** | Tiles you arrange yourself, with sound per app, speaker choice, power modes, timers and a file shelf. |
| **Alt+Tab and Win+Tab** | LaneKit's own switcher and Mission Control. The Windows versions return when you quit. |
| **Virtual desktops** | Up to nine, with a slide you can reverse halfway. Send windows between them from the keyboard. |
| **Window snapping** | Halves, quarters and centre with <kbd>Win</kbd> + arrows. Windows glide to their place. |
| **App list** | Every app over a soft picture of your wallpaper. Kinds, most used first, letters at the side, search as you type. <kbd>Win</kbd> closes it. |
| **What is running** | The arrow in the Dock lists apps in the background and apps with windows, with the memory each one takes. Open or end them from there. |
| **Search** | Apps, open windows, settings, folders and sums from one box. |
| **Tools** | Screen capture with text recognition, clipboard history, drawing on screen, zoom, key remaps and macros. |
| **Wallpapers** | 20 hand-painted 4K pictures in a manga style, 14 scenes painted by code, plus your own folder. |
| **Themes** | 15 colour themes, light and dark, three icon styles. |
| **Two languages** | English and Indonesian. Switch in Settings, no restart. |

<table>
  <tr>
    <td width="50%"><img src="docs/images/mission.png" alt="Mission Control"><br><sub><b>Mission Control</b>: every window and desktop at a glance</sub></td>
    <td width="50%"><img src="docs/images/panel.png" alt="Control Center"><br><sub><b>Control Center</b>: opens from the Notch</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/apps.png" alt="App list"><br><sub><b>App list</b>: all apps by kind, letter or use</sub></td>
    <td><img src="docs/images/running.png" alt="What is running"><br><sub><b>What is running</b>: opens from the arrow in the Dock</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/search.png" alt="Search"><br><sub><b>Search</b>: apps, windows, settings and sums</sub></td>
    <td><img src="docs/images/settings.png" alt="Settings"><br><sub><b>Settings</b>: nearly everything can be changed</sub></td>
  </tr>
</table>

<img src="docs/images/dock.png" alt="The LaneKit Dock">

### 4K wallpapers

<img src="docs/images/wallpapers.jpg" alt="The 20 paintings that come with LaneKit">

Paintings by [David Revoy](https://www.davidrevoy.com), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), cropped to 16:9. Press <kbd>Shift</kbd> + <kbd>Win</kbd> + <kbd>W</kbd> to pick one.

### Make the Control Center yours

<table>
  <tr>
    <td width="50%"><img src="docs/images/arrange.png" alt="Arranging the Control Center"><br><sub><b>Arrange</b>: drag, resize, add and remove</sub></td>
    <td width="50%"><img src="docs/images/sound.png" alt="Sound page"><br><sub><b>Sound</b>: pick a speaker, set each app</sub></td>
  </tr>
</table>

- **23 tiles and sliders.** Click the pencil, then drag to reorder. One click brings the first arrangement back.
- **Pages open out of their tile.** Sound, power mode, timer and power each have one, and go back into the tile they came from.
- **Notch or island.** Choose the shape, the width, and what stands on the left and right.
- **Scroll on the Notch** for the volume or the next desktop. Middle click plays or pauses.
- **Messages where you look.** A new song, a charger or a notification shows in the Notch. Each kind can be turned off.

## Install

1. Download the zip from the [latest release](https://github.com/drexjgobgt/lanekit/releases/latest).
2. Unpack it to a folder you will keep, such as `C:\Apps\LaneKit`. Leave the `wallpapers` folder beside the program.
3. Run `lanekit.exe`.

LaneKit needs 64-bit Windows 11 and nothing else. The program is not signed, so Windows may show "Windows protected your PC". Choose **More info → Run anyway** if you trust it, compare the zip with `SHA256SUMS.txt`, or build it yourself.

To start it with Windows, turn on **Settings → System & Log → Start at sign-in**. To quit, use the power button at the bottom of Settings, or run `lanekit.exe --cmd quit`. To remove it, turn that setting off, quit, then delete the folder and `%APPDATA%\LaneKit`.

### Build from source

It takes a few minutes the first time. You need:

- [Rust](https://rustup.rs) (stable)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the C++ workload

```powershell
git clone https://github.com/drexjgobgt/lanekit
cd lanekit\app
cargo build --release
.\target\release\lanekit.exe
```

## Shortcuts

| Keys | Action |
|---|---|
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | Switch windows on this desktop |
| <kbd>Win</kbd> + <kbd>Tab</kbd> | Mission Control |
| <kbd>Alt</kbd> + <kbd>Space</kbd> | Search |
| <kbd>Alt</kbd> + <kbd>G</kbd> | App list |
| <kbd>Win</kbd> | Show the Dock, or close whatever is open |
| <kbd>Win</kbd> + <kbd>B</kbd> | What is running |
| <kbd>Alt</kbd> + <kbd>B</kbd> / <kbd>Alt</kbd> + <kbd>N</kbd> | Control Center / notifications |
| <kbd>Win</kbd> + arrows | Snap a window |
| <kbd>Alt</kbd> + <kbd>1</kbd>…<kbd>9</kbd> | Go to a desktop |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd>…<kbd>9</kbd> | Send a window to a desktop |
| <kbd>Shift</kbd> + <kbd>Win</kbd> + <kbd>W</kbd> | Pick a wallpaper |
| <kbd>Win</kbd> + <kbd>/</kbd> | Show all shortcuts |

Most of them can be changed in Settings.

## Performance

Measured from outside the app on an Intel i5-1235U laptop with a 60 Hz screen, on the release build.

| | |
|---|---|
| Alt+Tab, key press to first picture | 135 ms |
| Control Center, command to first movement | 33 ms |
| Repeated frames in Dock, Control Center, Mission Control and desktop slides | 0 |
| Desktop slide, time between frames | 16.7 ms median, 20.3 ms worst |
| Processor use at rest | 0.5 to 0.7 % of one core |
| Private memory at rest | 57 MB |
| Size of the program | 11 MB, plus 22 MB of wallpapers |

Every animation uses one of three springs, follows your input, and can be turned round halfway without a jump. Set **Animations** to *Off* and nothing moves.

## Privacy and safety

- **Your keys stay on your PC.** LaneKit uses a low-level keyboard hook for its shortcuts and sends nothing anywhere. To help find bugs it keeps the last 160 events of <kbd>Alt</kbd>, <kbd>Win</kbd>, <kbd>Tab</kbd>, <kbd>Shift</kbd>, <kbd>Esc</kbd> and the arrow keys in memory. They reach a file only when you run `--cmd state <file>`.
- **Clipboard history lives in memory** and is gone when you quit.
- **Windows goes back to how it was.** LaneKit can hide the taskbar and take over touchpad gestures. It notes the original settings first, and a small guardian process restores them even if LaneKit is killed.
- **Settings** are one file, `%APPDATA%\LaneKit\config.json`.

## Limitations

- Tested on one PC only: Windows 11, a single 1920×1080 monitor at 125 % scale.
- Windows that run as administrator keep the normal Windows shortcuts.
- Shortcuts pause while an exclusive full-screen game runs. You can turn this off.
- The arrow in the Dock opens or ends a background app. An app's own tray menu is not available there, because LaneKit does not reach into Explorer.
- Choosing a speaker uses a Windows interface that Microsoft has not documented. A Windows update could break it.
- Not tested yet: several monitors, touchpad gestures with real fingers, 120 Hz screens, switching speakers on a PC with more than one.

## How it is built

| File in `app/src` | What it does |
|---|---|
| `switch.rs` | Decides what every Alt+Tab and Win+Tab key press means |
| `hotkeys.rs` | Keyboard hook and shortcuts |
| `wm.rs`, `glide.rs` | Virtual desktops, window rules and snapping |
| `overlay.rs` | Mission Control, Alt+Tab, shortcut list |
| `apps.rs`, `tray.rs`, `finder.rs` | App list, what is running, search and clipboard |
| `dock.rs`, `notch.rs`, `control.rs` | Dock, Notch, Control Center |
| `sound.rs` | Speakers, microphone and volume per app |
| `motion.rs`, `fx.rs` | The three springs behind every animation, and the full-screen effects |
| `guard.rs` | The guardian that restores Windows |

The interface is drawn with [egui](https://github.com/emilk/egui). The logo and icons are generated by `tools/ikon` (`npm install`, then `node buat.js`).

## Contributing

Bug reports and pull requests are welcome. Please say which Windows build, scale and monitors you use, because those are the parts tested the least.

```powershell
cd app
cargo test
```

The live tests in `tools/tests` use the real keyboard and mouse. Close LaneKit first and leave the PC alone while they run:

```powershell
.\tools\tests\live.ps1   -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\switch.ps1 -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk -What random -Count 100
.\tools\tests\baru.ps1   -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\atur.ps1   -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\gerak.ps1  -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
```

## Credits

The 4K wallpapers are by David Revoy, mostly from his webcomic [Pepper&Carrot](https://www.peppercarrot.com), under CC BY 4.0. Titles, sources and changes are in [CREDITS.txt](app/assets/wallpapers/CREDITS.txt). The artist does not endorse LaneKit.

The look and workflow are inspired by SnapyLane. LaneKit is a separate project. It is not affiliated with SnapyLane and contains none of its code or assets.

## License

[MIT](LICENSE) for the code. The pictures in `app/assets/wallpapers` stay under CC BY 4.0.
