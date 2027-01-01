<div align="center">

<img src="docs/images/banner.png" alt="LaneKit: a Dock, a Notch and Mission Control for Windows 11">

<br><br>

[![Latest release](https://img.shields.io/github/v/release/drexjgobgt/lanekit?style=for-the-badge&color=2340F0&labelColor=0D1117)](https://github.com/drexjgobgt/lanekit/releases/latest)
[![Windows 11](https://img.shields.io/badge/Windows-11-0A84D8?style=for-the-badge&labelColor=0D1117)](#install)
[![Rust](https://img.shields.io/badge/Rust-2021-EF6A1F?style=for-the-badge&labelColor=0D1117&logo=rust&logoColor=white)](app/Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-5B2BD1?style=for-the-badge&labelColor=0D1117)](LICENSE)

**One native program written in Rust. No Electron, no admin rights, no account, no tracking.**

[**Download**](https://github.com/drexjgobgt/lanekit/releases/latest) · [Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Performance](#performance) · [FAQ](#faq) · [Contributing](#contributing)

<br>

<img src="docs/images/hero.gif" width="880" alt="Alt+Tab, Control Center and Mission Control in LaneKit">

</div>

## Features

<table>
  <tr>
    <td width="33%" valign="top"><img src="docs/icons/dock.svg" width="44" alt=""><br><b>Dock</b><br><sub>Magnification, running dots, live windows. Drag files over it from one app to another.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/notch.svg" width="44" alt=""><br><b>Notch</b><br><sub>Clock, battery, desktops and live messages. A notch or a floating island, only as wide as its content.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/control.svg" width="44" alt=""><br><b>Control Center</b><br><sub>Notifications, controls, media and the state of your PC side by side, in one pane of glass.</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/icons/switcher.svg" width="44" alt=""><br><b>Alt+Tab</b><br><sub>A switcher of its own with live pictures of your windows. Hold and tap, or point and click.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/mission.svg" width="44" alt=""><br><b>Mission Control</b><br><sub>Every window and desktop at a glance, on <kbd>Win</kbd> + <kbd>Tab</kbd>. Up to nine desktops.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/snap.svg" width="44" alt=""><br><b>Window snapping</b><br><sub>Halves, quarters and centre with <kbd>Win</kbd> + arrows. Windows glide to their place.</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/icons/apps.svg" width="44" alt=""><br><b>App list</b><br><sub>Sorted by kind, letter or use. Search as you type, uninstall with the bin on a tile.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/running.svg" width="44" alt=""><br><b>What is running</b><br><sub>An arrow in the Dock lists background apps and open windows, with the memory each one takes.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/search.svg" width="44" alt=""><br><b>Search</b><br><sub>Apps, open windows, settings, folders and sums from one box, with a picture you choose beside it.</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/icons/tools.svg" width="44" alt=""><br><b>Tools</b><br><sub>Screen capture with text recognition, clipboard history, drawing, zoom, key remaps and macros.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/wallpaper.svg" width="44" alt=""><br><b>4K wallpapers</b><br><sub>20 hand-painted pictures, 14 scenes painted by code, and your own folder.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/motion.svg" width="44" alt=""><br><b>Motion</b><br><sub>Three springs behind every animation. Turn any of them round halfway, or switch them all off.</sub></td>
  </tr>
  <tr>
    <td width="33%" valign="top"><img src="docs/icons/live.svg" width="44" alt=""><br><b>Live wallpaper</b><br><sub>A video of your own, or rain, snow, petals, leaves, fireflies and stars over any wallpaper.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/shelf.svg" width="44" alt=""><br><b>Shelf</b><br><sub>Drag files, words, links or pictures to the top edge. They wait there until you drag them out.</sub></td>
    <td width="33%" valign="top"><img src="docs/icons/pin.svg" width="44" alt=""><br><b>Pinned windows</b><br><sub>Keep a window in front and see through it, with <kbd>Alt</kbd> + <kbd>T</kbd> and a slider on its tab.</sub></td>
  </tr>
</table>

> [!TIP]
> LaneKit speaks **English** and **Indonesian**. Switch in Settings, no restart needed.

### New in 1.1.0

- **Looks**: six moods, each one click. Wallpaper, panel colour and accent change together, and one click puts everything back.
- **Widgets on the desktop**: a clock with the way of the sun, the song, your habits of the week, a countdown and a photo. They are off until you want them, lie behind every window, and draw nothing while covered. Drag them where you like.
- **Tasks and focus** in the Control Center: write a list, start 25 minutes from one of its lines, and the Notch holds new messages until the time is over. Windows' own pop-ups still appear.
- **Lyrics** that follow the song, in the Control Center and on the song widget. Click a line to go there. Off until you turn it on.
- **Discord**: messages show who wrote and how many wait. While Discord uses the microphone, a card has its volume, a button for the microphone and the way back to Discord.
- **Fixed**: the first message after an empty notification list was not announced in the Notch.
- **Fixed**: with an app stretched over the whole screen but not maximized, such as Discord, the Dock did not come when the pointer touched the edge. Films and games in full screen still keep it away.
- **Fixed**: two fingers on a touchpad turned the volume, the desktops, the wallpaper picker and the search list far too fast. They now move as far as a mouse wheel, and sideways works in the picker.

### New in 1.0.2

- **Live wallpaper**: play a video of your own behind the desktop icons, or let rain, snow, petals, leaves, fireflies or stars fall over any wallpaper. You set how much, how fast, the wind and how dark. It stands still while windows cover the desktop, while the screen is off, and on battery if you like.
- **Shelf**: drag something to the top edge and the Notch opens to hold it. Drag it out into another app when you need it. Pin what should stay.
- **Pinned windows**: <kbd>Alt</kbd> + <kbd>T</kbd> keeps a window in front and puts a small tab on it with a slider for its opacity. Quit LaneKit and the window is as it was before.
- **Speaker and microphone keys**: <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>O</kbd> goes to the next speaker, <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> mutes every microphone, and the Notch shows it.
- **A Dock that hides only for a reason**: windows you cannot see or click no longer push it away.

### New in 1.0.1

- **Volume of the player itself**, apart from the volume of the PC, on the song card. For music in a browser it sets the whole browser.
- **A new song card**: your cover, blurred, behind the title and the buttons.
- **A note for each day** in the calendar, kept on your PC only.
- **Sunrise and sunset of a city you choose** in **Settings → Wallpaper**. LaneKit does not read your location.
- **Fixed**: letters of other scripts and emoji showed as empty boxes.

### New in 1.0

- **A new Control Center**: three columns of frosted glass below the Notch. Notifications on the left, switches, sliders and eight quick buttons in the middle, media, stats and calendar on the right.
- **Files from app to app over the Dock**: drag a file onto an icon and wait a moment. That app's window comes to the front, and you drop the file where you want it. With several windows you choose from the pictures. <kbd>Esc</kbd> cancels and brings the first window back.
- **Clipboard history inside the panel** instead of a window of its own.
- **Night light** among the quick buttons. **Settings → Notch & Sound** decides which eight you see.
- **Fixed**: 0.9.0 could stop by itself in a rare case.

The Control Center can no longer be rearranged tile by tile.

### New in 0.9

- **A Dock you can work with**: rest the pointer on an icon to see its windows live, go to one or close it. Drop a file on an icon to open it in that app. The icon says how many notifications wait.
- **Tray menus**: the three dots behind the arrow in the Dock open an app's own tray menu. Nothing is put into Explorer.
- **Landscapes that follow the hour**: the 14 landscapes LaneKit paints go from dawn to night with your sun, at most every five minutes. The Dock and the Notch catch the same light.
- **A Notch with a string of light**: its lower edge swings when a message comes or the pointer brushes it, and a small sun on it shows the hour, the volume or the charge.
- **Lighter**: about 50 MB of memory at rest instead of 72, and half the processor time to open the app list.

### New in 0.8.3

- **Pictures in Search and the Notch**: ten that come along, your own, or the wallpaper of your desktop, with opacity and more to set.
- **Snapping without a stutter**: the window glides while its app draws the new size once.
- **Wallpaper picker**: the chosen picture fills the screen, and the row has no end.
- **Fixes**: panels no longer flash white when they first open, and one click on the arrow in the Dock no longer closes the list and opens it again.

### New in 0.8.2

- **Updates**: LaneKit tells you about a new version and installs it in one press, or by itself if you allow it.
- **A smooth Dock beside the list of running apps**: it stood still while that list was open. Fixed in the build of 28 December 2026.
- **Alt+Tab with pictures**: each window as a card you can also click.
- **Real app icons**: Store apps and apps that Windows shows without an icon now have theirs.
- **More reliable swipes**: quick three-finger flicks count, and Windows' own gestures no longer open on top.
- **Calmer Notch and Dock**, and [a guide to make LaneKit yours](docs/PERSONALISE.md).

### New in 0.8

- **Arrange the Control Center**: drag, resize, add and remove tiles. Sound, power mode, timer and power open as pages out of their tile.
- **A Notch that fits**: songs, chargers, timers and notifications show up in it.
- **What is running**: background apps behind an arrow in the Dock.
- **20 paintings in 4K** by David Revoy, and a picker that scrolls through them.
- **A new app list**, new logo and icons, calmer motion, and a second language.

The full list is in the [release notes](https://github.com/drexjgobgt/lanekit/releases/latest).

## A closer look

<table>
  <tr>
    <td width="50%"><img src="docs/images/mission.png" alt="Mission Control"><br><b>Mission Control</b><br><sub>Every window and desktop at a glance</sub></td>
    <td width="50%"><img src="docs/images/apps.png" alt="App list"><br><b>App list</b><br><sub>All apps by kind, letter or use</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/search.png" alt="Search"><br><b>Search</b><br><sub>Apps, windows, settings and sums</sub></td>
    <td><img src="docs/images/running.png" alt="What is running"><br><b>What is running</b><br><sub>Opens from the arrow in the Dock</sub></td>
  </tr>
</table>

### Control Center

<img src="docs/images/panel.png" alt="The Control Center: notifications, controls, media and system monitor">

Click the Notch or press <kbd>Alt</kbd> + <kbd>B</kbd>.

<table>
  <tr>
    <td width="25%"><img src="docs/images/stats.png" alt="The Stats tab"><br><b>Stats</b><br><sub>What your PC does, and which apps are busiest</sub></td>
    <td width="25%"><img src="docs/images/clipboard.png" alt="Clipboard history in the panel"><br><b>Clipboard</b><br><sub>Type to find, <kbd>Enter</kbd> to paste</sub></td>
    <td width="25%"><img src="docs/images/sound.png" alt="Sound page"><br><b>Sound</b><br><sub>Click the speaker: pick one, set each app</sub></td>
    <td width="25%"><img src="docs/images/calendar.png" alt="The Calendar tab"><br><b>Calendar</b><br><sub>Sun hours and a note for each day</sub></td>
  </tr>
</table>

Scroll on the Notch for the volume or the next desktop. Middle click plays or pauses.

### Looks and widgets

<img src="docs/images/looks.jpg" alt="The Lake look with its widgets on the desktop">

Click the palette in the Control Center, or open **Settings → Appearance & Wallpaper → Looks & Widgets**.

<table>
  <tr>
    <td width="33%"><img src="docs/images/tasks.png" alt="The Tasks tab with a focus that runs"><br><b>Tasks and focus</b><br><sub>Kept on your PC only</sub></td>
    <td width="33%"><img src="docs/images/lyrics.png" alt="The words of the song under the player"><br><b>Lyrics</b><br><sub>The line that is sung stays in the middle</sub></td>
    <td width="33%"><img src="docs/images/call.png" alt="The card of a Discord call above the messages"><br><b>Discord</b><br><sub>A call, and who wrote</sub></td>
  </tr>
</table>

### Make it yours

<table>
  <tr>
    <td width="50%"><img src="docs/images/settings.png" alt="Settings"><br><b>15 themes</b><br><sub>Light and dark, with a live preview</sub></td>
    <td width="50%"><img src="docs/images/picker.jpg" alt="Wallpaper picker"><br><b>Wallpaper picker</b><br><sub><kbd>Shift</kbd> + <kbd>Win</kbd> + <kbd>W</kbd>, in four layouts</sub></td>
  </tr>
</table>

<img src="docs/images/icons.png" alt="The Solid, Glass and Flat icon styles">

<sub>Three icon styles, drawn for LaneKit: Solid, Glass and Flat.</sub>

Click **Personalise** in Settings for a guide in six steps, or read [Make LaneKit yours](docs/PERSONALISE.md) with three complete setups.

### Pictures in Search and the Notch

<img src="docs/images/pictures.jpg" alt="Search with a picture beside and behind the results, and the Control Center with one on top and behind">

Ten anime-style paintings come with LaneKit. You can also use any picture on your PC, the pictures in your wallpaper folder, or whatever is on your desktop right now. Search and the Notch each have their own.

- **Three layouts**: beside the results, on top, or behind everything. The Notch has the last two.
- **Opacity, blur and zoom**, and you drag the picture in the preview to choose the part you see.
- **Always readable**: LaneKit measures how bright the picture is and dims what lies behind the letters just enough.

Settings → Appearance & Wallpaper → Pictures in Search & Notch. One switch turns them off.

### Live wallpaper

<img src="docs/images/live.gif" width="760" alt="Petals, rain, snow and fireflies over four wallpapers">

Settings → Appearance & Wallpaper → Wallpaper shows every change at once in a small copy of your desktop. Videos can be MP4, MOV, WebM or WMV. Put them in your wallpaper folder and they join the collection.

### Shelf and pinned windows

<table>
  <tr>
    <td width="50%"><img src="docs/images/shelf.png" alt="The shelf under the Notch with a file, a picture, words, a link and a folder"><br><b>Shelf</b><br><sub>Drag to the top edge, or press <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd></sub></td>
    <td width="50%"><img src="docs/images/pin.png" alt="A pinned window with its tab and the slider for its opacity"><br><b>Pinned windows</b><br><sub><kbd>Alt</kbd> + <kbd>T</kbd> pins, <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Y</kbd> changes the opacity</sub></td>
  </tr>
</table>

### 4K wallpapers

<img src="docs/images/wallpapers.jpg" alt="The 20 paintings that come with LaneKit">

<sub>Paintings by <a href="https://www.davidrevoy.com">David Revoy</a>, licensed <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a>, cropped to 16:9.</sub>

## Install

1. **[Download LaneKit-Setup.exe](https://github.com/drexjgobgt/lanekit/releases/latest/download/LaneKit-Setup.exe).**
2. Run it. It installs for your account only and never asks for administrator rights.

LaneKit needs 64-bit Windows 11 and nothing else. Setup offers to start it when you sign in, and you can change that later in **Settings → System & Log → Start at sign-in**. LaneKit tells you in the Notch when a new version is out. **Settings → System & Log → Updates** installs it, or lets LaneKit do that by itself while you are away. You can also run the newer setup over the old one. Your settings stay.

> [!NOTE]
> The setup is not signed yet, so Windows may show "Windows protected your PC". Choose **More info → Run anyway** if you trust it, compare the file with `SHA256SUMS.txt` on the [release page](https://github.com/drexjgobgt/lanekit/releases/latest), or build it yourself.

<details>
<summary><b>Build from source</b></summary>

<br>

It takes a few minutes the first time. You need:

- [Rust](https://rustup.rs) (stable)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the C++ workload

```powershell
git clone https://github.com/drexjgobgt/lanekit
cd lanekit\app
cargo build --release
.\target\release\lanekit.exe
```

`tools\release.ps1 -Out <folder> -Iscc <path to ISCC.exe>` builds the setup with [Inno Setup](https://jrsoftware.org/isinfo.php). Without `-Iscc` it makes a zip.

</details>

<details>
<summary><b>Uninstall</b></summary>

<br>

Open Windows **Settings → Apps → Installed apps**, find LaneKit and choose **Uninstall**. It quits LaneKit, brings the taskbar back and asks whether to delete your settings too.

If you used the 0.8.0 zip, turn off **Start at sign-in**, quit with the power button at the bottom of Settings, then delete the folder.

</details>

## Shortcuts

| Keys | Action |
|---|---|
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | Switch windows on this desktop |
| <kbd>Win</kbd> + <kbd>Tab</kbd> | Mission Control |
| <kbd>Alt</kbd> + <kbd>Space</kbd> | Search |
| <kbd>Alt</kbd> + <kbd>G</kbd> | App list |
| <kbd>Delete</kbd> in the app list | Uninstall the selected app, after a question |
| <kbd>Win</kbd> | Show the Dock, or close whatever is open |
| <kbd>Win</kbd> + <kbd>B</kbd> | What is running |
| <kbd>Alt</kbd> + <kbd>B</kbd> / <kbd>Alt</kbd> + <kbd>N</kbd> | Control Center / notifications |
| <kbd>Win</kbd> + arrows | Snap a window |
| <kbd>Alt</kbd> + <kbd>1</kbd>…<kbd>9</kbd> | Go to a desktop |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd>…<kbd>9</kbd> | Send a window to a desktop |
| <kbd>Alt</kbd> + <kbd>T</kbd> / <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>Y</kbd> | Keep a window in front / change its opacity |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> | Shelf |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>O</kbd> / <kbd>M</kbd> | Next speaker / mute every microphone |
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
| Processor use at rest | 0.3 to 1 % of one core |
| Private memory at rest | 50 MB |
| Live wallpaper with an effect, 60 pictures a second | 7 to 14 % of one core, 70 MB more |
| Live wallpaper with a Full HD video | about 12 % of one core, 200 MB more |
| Live wallpaper behind windows | 0 % |
| Private memory after every panel was opened and closed | 80 to 100 MB |
| Size of the program | 12 MB, plus 25 MB of pictures |

Every animation uses one of three springs, follows your input, and can be turned round halfway without a jump. Set **Animations** to *Off* and nothing moves.

## Privacy and safety

- **Your keys stay on your PC.** LaneKit uses a low-level keyboard hook for its shortcuts and never sends what you type anywhere. To help find bugs it keeps the last 160 events of <kbd>Alt</kbd>, <kbd>Win</kbd>, <kbd>Tab</kbd>, <kbd>Shift</kbd>, <kbd>Esc</kbd> and the arrow keys in memory. They reach a file only when you run `--cmd state <file>`.
- **Once a day LaneKit asks GitHub for the latest release.** The request carries the name "LaneKit" and nothing about you or your PC, though GitHub sees your IP address, as any website does. With **Tell me about new versions** and **Update by itself** both off, it asks only when you press **Check now**. An update is installed only if its size and SHA-256 match what GitHub lists.
- **Lyrics are off until you turn them on.** Then the title, artist and length of each song go to [lrclib.net](https://lrclib.net), which sees your IP address too. Nothing else is sent, and with lyrics off nothing is.
- **Tasks and habits** are one file on your PC, `%APPDATA%\LaneKit\tasks.json`.
- **Discord**: LaneKit reads Windows' own lists of notifications and of programs that use a microphone. It does not touch Discord, its files or your account.
- **Clipboard history lives in memory** and is gone when you quit.
- **Windows goes back to how it was.** LaneKit can hide the taskbar and take over touchpad gestures. It notes the original settings first, and a small guardian process restores them even if LaneKit is killed.
- **Settings** are one file, `%APPDATA%\LaneKit\config.json`.

## FAQ

<details>
<summary><b>Does it replace the Windows taskbar and Alt+Tab?</b></summary>

<br>

While it runs, yes. LaneKit hides the taskbar if you want it to and answers <kbd>Alt</kbd> + <kbd>Tab</kbd> and <kbd>Win</kbd> + <kbd>Tab</kbd> itself. Quit it and Windows is back to how it was. Nothing is injected into Explorer.

</details>

<details>
<summary><b>What if it crashes?</b></summary>

<br>

A small guardian process watches it. If LaneKit is killed, the guardian restores the taskbar and the touchpad settings.

</details>

<details>
<summary><b>Does it work with games?</b></summary>

<br>

Shortcuts pause while an exclusive full-screen game runs. You can turn that off in Settings.

</details>

<details>
<summary><b>Why does Alt+Tab look like the Windows one in some windows?</b></summary>

<br>

Those windows run as administrator. Windows keeps keys and touchpad swipes there away from normal programs, and LaneKit does not ask for admin rights. When Windows then opens its own Start or Task View, LaneKit closes it and shows the Dock or Mission Control instead, so you may see a short flash.

</details>

<details>
<summary><b>Can I turn the animations off?</b></summary>

<br>

Yes. Set **Animations** to *Off* and nothing moves.

</details>

## Limitations

- Tested on one PC only: Windows 11, a single 1920×1080 monitor at 125 % scale.
- Windows that run as administrator keep the normal Windows shortcuts. Only <kbd>Win</kbd> and <kbd>Win</kbd> + <kbd>Tab</kbd> still lead to LaneKit, after a short flash.
- Shortcuts pause while an exclusive full-screen game runs. You can turn this off.
- An app's own tray menu opens from the list behind the arrow, when the app answers. 9 of 10 apps tried did; Spotify did not. LaneKit does not reach into Explorer: it asks the app itself.
- The Control Center shows processor, memory and graphics load. It has no temperature: Windows gives none to a program without admin rights on the PC we tested.
- Files dragged over the Dock were tried between Explorer, Chrome, VS Code and Discord. Windows that run as administrator do not accept them.
- The volume on the song card is the one Windows keeps for each app. A slider inside the player is separate, and the two multiply. The card has no slider while Windows knows no sound of that player.
- Emoji are drawn in one colour.
- The live wallpaper covers the main screen only. An MP4 stops for about a tenth of a second when it starts over. Which videos play depends on Windows: HEVC needs its extension from the Store.
- Windows that run as administrator cannot be pinned.
- Notification counts come from Windows' own list. An app that sends no Windows notifications has no count.
- Choosing a speaker uses a Windows interface that Microsoft has not documented. A Windows update could break it.
- The call card knows that Discord uses a microphone, not who is in the call. A microphone test in Discord looks the same.
- Not every song has lyrics, and some are timed badly. Widgets lie on the main screen only.
- Not tested yet: several monitors, touchpad gestures with real fingers, 120 Hz screens, the live wallpaper on a graphics card other than Intel.

## How it is built

| File in `app/src` | What it does |
|---|---|
| `switch.rs` | Decides what every Alt+Tab and Win+Tab key press means |
| `hotkeys.rs` | Keyboard hook and shortcuts |
| `wm.rs`, `glide.rs` | Virtual desktops, window rules and snapping |
| `overlay.rs` | Mission Control, Alt+Tab, shortcut list |
| `apps.rs`, `tray.rs`, `traymenu.rs`, `finder.rs` | App list, what is running, tray menus, search and clipboard |
| `dock.rs`, `notch.rs`, `control.rs` | Dock, Notch, Control Center |
| `peek.rs`, `drops.rs`, `badge.rs` | Live windows over an icon, files dropped on it, its number |
| `day.rs`, `glow.rs` | Where the sun stands, and its light on the Dock and the Notch |
| `live.rs`, `living.rs` | What falls in a live wallpaper, and the process that paints it behind the icons |
| `looks.rs`, `desk.rs` | The looks, and the widgets on the desktop |
| `deeds.rs`, `lyrics.rs`, `calls.rs` | Tasks and habits, the words of a song, and a call in Discord |
| `rack.rs`, `pin.rs` | The shelf in the Notch, and pinned windows |
| `glass.rs`, `meter.rs` | The frosted glass, and the readings in the system monitor |
| `sound.rs` | Speakers, microphone and volume per app |
| `motion.rs`, `fx.rs` | The three springs behind every animation, and the full-screen effects |
| `touchpad.rs`, `native.rs` | Swipes, and taking the place of Windows' own Task View and Start |
| `guard.rs` | The guardian that restores Windows |
| `update.rs` | Looks for new versions and installs them |

The interface is drawn with [egui](https://github.com/emilk/egui). The logo and icons are generated by `tools/ikon` (`npm install`, then `node buat.js` and `node fitur.js`).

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
.\tools\tests\susur.ps1  -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\klikdock.ps1 -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\gambar.ps1 -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
```

If LaneKit is useful to you, a star helps others find it.

## Credits

The 4K wallpapers and the pictures in Search and the Notch are by David Revoy, mostly from his webcomic [Pepper&Carrot](https://www.peppercarrot.com), under CC BY 4.0. Titles, sources and changes are in [CREDITS.txt](app/assets/wallpapers/CREDITS.txt). The artist does not endorse LaneKit.

The look and workflow are inspired by SnapyLane. LaneKit is a separate project. It is not affiliated with SnapyLane and contains none of its code or assets.

## License

[MIT](LICENSE) for the code. The pictures in `app/assets/wallpapers` stay under CC BY 4.0.

<div align="right"><a href="#features">Back to top</a></div>
