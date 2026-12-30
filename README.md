# Flash Keyboard

<p align="center"><img src="assets/icon.png" alt="Flash Keyboard logo" width="128"></p>

A Windows app for the **Ajazz AK820 Pro** keyboard, made to replace the Ajazz software. Change the lights,
colour each key, remap keys, record macros, put your own GIF on the screen, and save it all as named profiles.

Written in Rust. Free, no ads, and no account. It goes online only to check GitHub for a newer version, which you can turn off.

![Lighting page](docs/screenshots/lighting.png)

## What it does

### Lighting
Choose from 20 effects, with colour, rainbow, brightness, speed and direction. Changes go to the keyboard straight away,
and the drawing shows roughly what the effect looks like.

If colours look pale on your keyboard, turn up **Colour strength**. It works on colours you pick, on this page and on Key colours.
Rainbow colours are made by the keyboard itself, so they don't change.

### Key colours
Paint each key its own colour, with shortcuts for WASD and arrows, or fill the whole keyboard. Save up to 10 colours of
your own, shared by every page.

![Key colours page](docs/screenshots/key-colours.png)

### Keys
Make a key do something else, on its own or while holding Fn: another key, a shortcut, media and volume, a mouse click, a macro, or nothing.
Changed keys are highlighted. A key swapped for another shows its new name on the drawing; point at any changed key to see what it does.

Switch between **UK** and **US** at the top of the page. This changes the layout Windows types with, so it applies to every
keyboard on the PC. The `\` key types `\` and `|` on both once you've sent your keys.
That leaves UK without a key for `#` and `~`, so you can put them on another key, such as Fn + 3.

![Keys page](docs/screenshots/keys.png)

### Macros
Record key presses, or add text, pauses and mouse clicks yourself. Play a macro once, a set number of times, while held, or
until pressed again. Text works with UK and US keyboard layouts.

Or start from a **template**: open an app or website, type some text, repeat a key, take a screenshot, lock the PC and more.
Fill in the blank, choose a key, and it's ready to send.

![Macros page](docs/screenshots/macros.png)

### Screen
Put a picture or GIF on the keyboard's screen. Zoom, drag it into place and change the speed. The keyboard holds 140 frames,
so for longer GIFs you can keep one section or use the whole GIF less smoothly.

![Screen page](docs/screenshots/screen.png)

### Profiles
Save a GIF and lighting, with its own colour strength, under a name, and switch both in one click or from the tray icon. A profile can include your
key colours, key changes and macros too. Export your profiles to a file to back them up or move them to another PC.

![Profiles page](docs/screenshots/profiles.png)

### Settings
Sleep timer (1, 5, 10, 15, 20 or 30 minutes, or never), Fn key mode, key response level, and blocking the Windows key, Alt + Tab or Alt + F4. Light, dark or automatic
theme, start with Windows, tray icon and update check.

![Settings page](docs/screenshots/settings.png)

There is also **Undo last send**, which puts back what the app last sent, and a warning if the Ajazz software is open.

## What works on which connection

| | USB cable | 2.4G dongle | Bluetooth |
|---|---|---|---|
| Lighting | Yes | Yes | No |
| Keys, macros and keyboard settings | Yes | Yes | No |
| Set the clock | Yes | Yes | No |
| A colour for each key | Yes | No | No |
| Pictures and GIFs | Yes | No | No |

If you use a profile on the dongle, the lights change and the rest waits. The app offers to send it when you plug in the cable.

## Good to know

- The keyboard can't be asked what is on it, so the app shows what **it** last sent.
- Sending keys replaces every key change on the keyboard, including ones made in the Ajazz software.
- The keyboard has no 10, 15 or 20 minute sleep setting. For those, the app puts it to sleep when the PC hasn't been used, so the app must be running and the keyboard on 2.4G.
- Battery level isn't shown: on the keyboard this was tested with, the dongle always reported 0.
- On 2.4G the screen may go back to the clock. Your GIF is still there: press **Fn + Del** to show it.
- To put the keyboard back to factory settings, hold **Fn + Space** for 3 to 5 seconds.
- It's made for the AK820 **Pro**, the one with a screen. Other models aren't supported.

## Install

Download `FlashKeyboard-Setup-<version>.exe` from [Releases](https://github.com/planetpannett/flash-keyboard/releases) and run it.
It installs just for you, so it doesn't ask for an administrator. Windows may show a blue "Windows protected your PC" message
because the app isn't signed; choose **More info**, then **Run anyway**.

Running a newer setup updates the app and keeps your settings. Uninstall it from Windows **Apps**.
For a silent install, add `/silent`.

Your settings, pictures and profiles are in `%APPDATA%\FlashKeyboard`.

## Build it yourself

Double-click **build.bat**. You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools. It makes the app and the
setup wizard in the `dist` folder. **run_demo.bat** opens the app with sample data and sends nothing to a keyboard.

## Credits

- Keyboard code based on [ak820-rs](https://github.com/deddroid/ak820-rs) by deddroid (MIT)
- Notes on picture slots and screen pages from ak820-studio by usharik (MIT)
- Fonts: Inter and Space Grotesk (SIL Open Font License)
- Built by Claude

Not made or approved by Ajazz. MIT License, see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).
