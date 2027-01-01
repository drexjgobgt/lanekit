# Make LaneKit yours

This page is for people who like to read first. The same six steps are in the program, where the desktop changes while you choose: open **Settings** (<kbd>Win</kbd> + <kbd>I</kbd>) and click **Personalise** at the bottom left. The last step there has **Undo everything from this guide**, so you can try things without worry.

Every change works at once, unless this page says otherwise. Names in **bold** are written as you see them in Settings.

## The six steps

### 1. The look

*Settings → Appearance & Wallpaper → Theme & Look*

- **Colour mode**: *Follow Windows*, *Dark* or *Light*.
- **Themes**: 15 of them. A theme sets the background colours of the Dock, the Notch and every panel.
- **Accent colour**: the colour of active buttons and lines. Take it from *Windows*, from the *Theme*, or choose a *Custom* one.

On the same page: **Notch backdrop**, **Corner style**.

**In a hurry?** *Settings → Appearance & Wallpaper → Looks & Widgets* has six looks that set wallpaper, theme and accent in one click and turn the widgets on. **Put back** returns everything to how it was before the first one. Click a widget there to turn it on or off, and drag it on the desktop to move it.

### 2. Wallpaper

*Settings → Appearance & Wallpaper → Wallpaper*

- Click a picture to apply it. There are 20 paintings and 14 scenes.
- **Your own picture** (in the guide): choose any JPG, PNG, WebP or video. For a whole collection, put the files into the **Picture folder**. They show up on the page by themselves.
- **Live wallpaper** (at the top of the page): choose rain, snow, petals, leaves, fireflies or stars, or **Choose a video** of your own. Amount, speed, wind and dim change while you drag. *None* and **Stop** bring the still picture back.
- **Transition**: *Grow*, *Fade*, *Slices* or *Random*.
- **Change by itself**: *Off*, *15 min*, *1 hour* or *Per desktop*.

<kbd>Shift</kbd> + <kbd>Win</kbd> + <kbd>W</kbd> opens the large picker from anywhere.

### 3. Dock

*Settings → Dock*

- **Position**: *Bottom*, *Left* or *Right*.
- **How the Dock appears**: *Smart Dodge* steps aside for windows, *Win key* waits until you tap <kbd>Win</kbd>, *Edge hover* waits for the pointer at the edge, *Always shown* stays.
- **Dock icon size**, **Magnify icons on hover** and **Largest size**.
- To pin an app, open the app list (<kbd>Alt</kbd> + <kbd>G</kbd>), right-click the app and choose **Keep in Dock**. Drag the icons in the Dock to sort them.

### 4. Notch

*Settings → Notch & Sound*

- **Bar style**: *Notch only* or *Full width*.
- **Shape**: *Notch* grows out of the edge, *Island* floats below it.
- **Width** and **Notch position**.
- **Inside the Notch**: drag the clock, network, CPU, RAM and battery to *Left*, *Right* or *Hidden*.
- **Buttons 1 to 8**: which quick buttons the Control Center shows, and where.

### 5. Motion and sound

| Setting | Where |
|---|---|
| **Animation speed**: *Fast*, *Balanced*, *Calm* | Appearance & Wallpaper → Theme & Look |
| **Animation effects**: *As Windows*, *On*, *Off* | Appearance & Wallpaper → Theme & Look |
| **Window animation**: *Instant*, *Genie*, *Fluid* | Workspace & Windows → Workspace |
| **Show the volume in the Notch** | Controls & Shortcuts → Shortcuts & Search |
| **Scrolling over the Notch**: *Volume*, *Desktops*, *Off* | Notch & Sound |

LaneKit makes no sounds of its own, except when a timer ends.

### 6. Desktops and shortcuts

*Settings → Workspace & Windows → Workspace*, and *Settings → Controls & Shortcuts → Shortcuts & Search*

- **Desktops at start**: 1 to 9. It is used the next time LaneKit starts. <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>`</kbd> adds a desktop right away.
- To change a shortcut, click its keys and press the new ones. <kbd>Backspace</kbd> turns it off, <kbd>Esc</kbd> cancels.

Four shortcuts worth learning first:

| Keys | What it does |
|---|---|
| <kbd>Alt</kbd> + <kbd>Space</kbd> | Search apps, windows, settings and sums |
| <kbd>Win</kbd> + <kbd>Tab</kbd> | Mission Control: every window and desktop |
| <kbd>Alt</kbd> + <kbd>S</kbd> | Next desktop (<kbd>Alt</kbd> + <kbd>A</kbd> goes back) |
| <kbd>Win</kbd> + <kbd>/</kbd> | The list of all shortcuts |

## Three complete setups

Copy one, then change what you do not like. What a table does not name can stay as it is.

### Quiet work

Few colours, little motion, nothing that calls for attention.

| Setting | Choice |
|---|---|
| Colour mode | Dark |
| Themes | Graphite |
| Accent colour | Theme |
| Change by itself (wallpaper) | Off |
| How the Dock appears | Win key |
| Magnify icons on hover | off |
| Inside the Notch | Clock left, Battery right, the rest Hidden |
| Do not disturb | on |
| Announce a new song | off |
| Animation speed | Fast |
| Window animation | Instant |

### Small laptop screen

As much room as possible for the windows.

| Setting | Choice |
|---|---|
| Position (Dock) | Left |
| How the Dock appears | Edge hover |
| Dock icon size | 32 px |
| Largest size | 48 px |
| How it appears (Notch) | Smart |
| Bar style | Notch only |
| Width | Fits its content |
| Inside the Notch | Clock left, Network and Battery right, the rest Hidden |
| Snap layout | Halves |
| Keep away from the screen edges | off |
| Gap between windows | 0 px |

The last three are in *Workspace & Windows → Windows & Rules*.

### Full of colour

Large icons, a bright theme and a new picture every hour.

| Setting | Choice |
|---|---|
| Colour mode | Light |
| Themes | Coral |
| Accent colour | Theme |
| Notch backdrop | Wallpaper |
| Corner style | Pill |
| Transition | Random |
| Change by itself (wallpaper) | 1 hour |
| LaneKit icon style | Glass |
| Dock icon size | 48 px |
| Magnify icons on hover | on |
| Largest size | 80 px |
| Shape | Island |
| Animation effects | On |
| Window animation | Genie |

## Back up or move your settings

All settings are in one file: `%APPDATA%\LaneKit\config.json`. Paste `%APPDATA%\LaneKit` into the address bar of File Explorer to open its folder.

- **Back up**: copy `config.json` to a safe place.
- **Bring back or move to another PC**:
  1. Start LaneKit there once, then quit it with the power button at the bottom of Settings.
  2. Put your `config.json` into `%APPDATA%\LaneKit`, in place of the one that is there.
  3. Start LaneKit again.

Quit first, because LaneKit reads the file only when it starts and writes it again when you change something. If the file is damaged, LaneKit starts with its first settings.

Not in this file: the wallpaper pictures, **Start at sign-in**, and the apps themselves. A pinned app that is not installed on the other PC will not open there.

## Back to Windows' own look

- **For now**: quit LaneKit with the power button at the bottom of Settings. The taskbar, <kbd>Alt</kbd> + <kbd>Tab</kbd> and the touchpad gestures of Windows return.
- **The wallpaper** stays when you quit. To get the old one back, open *Appearance & Wallpaper → Wallpaper* before you quit and click **Bring back** beside **Wallpaper from before LaneKit**.
- **Only a part**: turn off **Turn on the Dock** and the Windows taskbar returns. **Turn on the Notch** and **Turn on LaneKit shortcuts** can be turned off in the same way.
- **LaneKit as it was on the first day**: *System & Log → System → Reset everything*. This also removes your pins, rules and shortcuts, so make a backup first.
- **For good**: turn off **Start at sign-in**, or uninstall LaneKit in Windows **Settings → Apps → Installed apps**.
