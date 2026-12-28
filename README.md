<div align="center">

<img src="art/title.webp" alt="The unlokd title screen: a flashlight sweeps over a dark field, power lines and a house with one lit window" width="880">

**An achievement unlocker for Xbox and PC games.**<br>
Free, open source and written in Rust.

[![Windows](https://img.shields.io/badge/platform-Windows-e9ece9?style=flat-square&labelColor=0a0c0c)](#get-started)
[![Rust](https://img.shields.io/badge/built%20with-Rust-e9ece9?style=flat-square&labelColor=0a0c0c)](https://www.rust-lang.org)
[![MIT](https://img.shields.io/badge/license-MIT-e9ece9?style=flat-square&labelColor=0a0c0c)](LICENSE)

[**Download**](https://github.com/KlugesBuch1/unlokd/releases) &nbsp;·&nbsp; [Get started](#get-started) &nbsp;·&nbsp; [Supported games](#supported-games) &nbsp;·&nbsp; [FAQ](#faq) &nbsp;·&nbsp; [Build](#build-from-source)

</div>

> [!WARNING]
> Unlocking achievements outside normal play can break the Xbox terms of service and put your account at risk.

## Features

<table>
  <tr>
    <td width="50%" valign="top"><b>Unlock achievements</b><br>One at a time, or everything left in a game at once.</td>
    <td width="50%" valign="top"><b>Auto Unlock</b><br>Works through a game over time, in the order and with the pauses of a gamertag you pick.</td>
  </tr>
  <tr>
    <td valign="top"><b>Spoofing</b><br>Shows you as playing a game and adds to its time played.</td>
    <td valign="top"><b>Stats</b><br>Changes the stats a game keeps about you.</td>
  </tr>
  <tr>
    <td valign="top"><b>Every game</b><br>Finds Xbox One, Xbox Series and PC games by name or Title ID.</td>
    <td valign="top"><b>Gamerpics</b><br>Saves the gamerpic of any gamertag.</td>
  </tr>
</table>

<div align="center">
<br>
<img src="art/games.jpg" alt="Your games as a grid of covers, with the chosen one shown large" width="880">
<br>
<img src="art/auto-unlock.jpg" alt="Auto Unlock working through a game" width="880">
<br>
<sub>The pictures show demo data. The game covers belong to their publishers.</sub>
</div>

## Get started

1. **Download** unlokd from [Releases](https://github.com/KlugesBuch1/unlokd/releases), or [build it yourself](#build-from-source).
2. **Sign in** with your Microsoft account.
3. **Pick a game** under *Games*. *Your games* has the ones you played, *All games* searches the rest.
4. **Unlock** from there, or choose *Open in Auto Unlock*.

> [!TIP]
> Spoofing and Auto Unlock need the Xbox PC app, open and signed in. The *Unlock all* button is hidden until you turn it on in *Settings*.

## Supported games

| Type | How it unlocks | Works |
| :-- | :-- | :-: |
| **Title-based** | Through the Xbox achievements service | Yes |
| **Event-based** | When Xbox receives the right event for that achievement | If mapped |

Select a game under *All games* to see its type. Event-based games are mapped by hand, so some are missing or only partly covered. unlokd gets the latest [event list](https://github.com/Achievement-Labs/achievement-labs) every time it starts. Most of the templates are the work of [ethanwp28](https://github.com/ethanwp28).

Have a template of your own? Name it after the Title ID, such as `226038481.json`, and drop it onto the window. The game also has to be in the event list.

## Controls

Point the flashlight with your mouse, or leave the mouse alone:

| Key | What it does |
| :-- | :-- |
| <kbd>Q</kbd> <kbd>E</kbd> | Previous and next page |
| <kbd>↑</kbd> <kbd>↓</kbd> <kbd>←</kbd> <kbd>→</kbd> | Choose a game or an achievement |
| <kbd>Enter</kbd> | Play, or open the chosen game |
| <kbd>Esc</kbd> | Back to your games |

## Settings and data

<details>
<summary><b>What each setting does</b></summary>
<br>

| Setting | What it does |
| :-- | :-- |
| **Title screen** | Starts unlokd with the title screen instead of your games. |
| **Anonymous mode** | Hides your gamertag, gamerpic and XUID in the app. |
| **Force region** | Asks Xbox for everything in English (US). When off, uses your Windows language. |
| **Show "Unlock all"** | Adds a button that unlocks everything left in a game. |
| **Spoof the open game** | Shows you as playing the game you have open under Achievements. |
| **Random delays** | Moves the delays of Auto Unlock by a random amount. Delays over 5 hours are replaced by a random time in your range. |

</details>

<details>
<summary><b>What is stored on your PC</b></summary>
<br>

Everything is in `Documents\unlokd`:

| File | Contents |
| :-- | :-- |
| `session.json` | Your Microsoft sign-in token |
| `config.json` | Your settings |
| `queue.json` | The Auto Unlock queue, so a stopped run can resume |
| `events\` | The downloaded event list, about 270 MB |

</details>

> [!CAUTION]
> Never share `session.json`. Anyone who has it can use your session.

For spoofing, unlokd reads the sign-in token of the Xbox PC app from that app's memory. The code is in [`app_token.rs`](src/xbox/app_token.rs). Antivirus software may flag it.

## FAQ

<details>
<summary><b>Spoofing fails. Why?</b></summary>
<br>

Open the Xbox PC app, make sure you are signed in, and try again.

</details>

<details>
<summary><b>Why can't I unlock achievements in a game?</b></summary>
<br>

It is probably event-based and not mapped yet. See [Supported games](#supported-games).

</details>

<details>
<summary><b>I used kilog. Do I have to set everything up again?</b></summary>
<br>

No. unlokd is the new name for kilog. On first start it moves `Documents\kilog` to `Documents\unlokd`, including your sign-in, settings and queue. Close kilog first.

</details>

## Build from source

Install [Rust](https://rustup.rs) with the MSVC toolchain, then run:

```powershell
git clone https://github.com/KlugesBuch1/unlokd
cd unlokd
cargo build --release
```

The app is at `target\release\unlokd.exe`.

## License

[MIT](LICENSE). The typeface of the headings is [Special Elite](assets/fonts/SpecialElite-LICENSE.txt), under the Apache License 2.0.
