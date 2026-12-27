<p align="center">
  <img src="docs/assets/logo.png" alt="unlokd logo: a crab whose shell is an open padlock" width="140">
</p>

<h1 align="center">unlokd</h1>

<p align="center">
  Achievement unlocker for Xbox and PC games.<br>
  Free, open source, and written in Rust.
</p>

<p align="center">
  <a href="https://github.com/KlugesBuch1/unlokd/releases">Download</a>
  &nbsp;·&nbsp;
  <a href="#build-from-source">Build</a>
  &nbsp;·&nbsp;
  <a href="#faq">FAQ</a>
  &nbsp;·&nbsp;
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> [!WARNING]
> Unlocking achievements outside normal play can break the Xbox terms of service and put your account at risk. Use it at your own risk.

## What it does

- **Unlock achievements** one at a time, or a whole game at once.
- **Auto unlock** a game over time. unlokd follows the order and timing of a gamertag you pick, with delays and skips you control.
- **Edit stats** for a title.
- **Spoof played time** for a title.
- **Search** any Xbox One, Xbox Series or PC game by name or Title ID.
- **Save gamerpics** from any gamertag.

## Get started

You need Windows. Spoofing and auto unlock also need the Xbox PC app, open and signed in.

1. Download unlokd from [Releases](https://github.com/KlugesBuch1/unlokd/releases), or [build it](#build-from-source).
2. Open it and sign in with your Microsoft account.
3. Pick a game under **Games** and unlock from there.

**Unlock All** is hidden until you turn it on in **Settings**.

## Which games work

| Type | How it unlocks | Supported |
| --- | --- | --- |
| Title-based | Through the Xbox achievements service | Yes |
| Event-based | Only when Xbox receives the right event for that achievement | If the game has been mapped |

Event-based games are mapped by hand, which is slow, so some are missing or only partly covered. unlokd downloads the latest [event list](https://github.com/Achievement-Labs/achievement-labs) every time it starts. Most of the templates are the work of [ethanwp28](https://github.com/ethanwp28).

## Settings

| Setting | What it does |
| --- | --- |
| Force region | Sends requests as `en-US`. When off, uses your Windows language. |
| Spoof games while on achievements page | Shows you as playing the game you have open. |
| Enable Unlock All | Adds a button that unlocks everything left in a game. |
| Anonymous mode | Hides your gamertag, gamerpic and XUID on Home. |
| Randomize delays | Varies auto unlock delays. Delays over 1 minute, 10 minutes or 1 hour are shifted by a random amount. Delays over 5 hours are replaced by a random time in your range. |

## Your data

Everything is stored in `Documents\unlokd`:

| File | Contents |
| --- | --- |
| `session.json` | Your Microsoft sign-in token |
| `config.json` | Settings |
| `queue.json` | The auto unlock queue, so a stopped run can resume |
| `events\` | The downloaded event list |

**Never share `session.json`.** Anyone who has it can use your session.

For spoofing, unlokd reads the Xbox PC app's sign-in token from that app's memory on your PC. The code is in [`src/xbox/app_token.rs`](src/xbox/app_token.rs). Antivirus software may flag this.

## FAQ

**Spoofing fails. Why?**
Open the Xbox PC app, make sure you are signed in, and try again.

**Why can't I unlock achievements in a game?**
It is probably event-based and not mapped yet. See [Which games work](#which-games-work).

**I used kilog. Do I have to set everything up again?**
No. unlokd is the new name for kilog. On first start it moves `Documents\kilog` to `Documents\unlokd`, including your sign-in, settings and queue. Close kilog first.

## Build from source

Install [Rust](https://rustup.rs/) with the MSVC toolchain, then run:

```powershell
git clone https://github.com/KlugesBuch1/unlokd
cd unlokd
cargo build --release
```

The app is at `target\release\unlokd.exe`.

## License

[GPL-3.0](LICENSE)
