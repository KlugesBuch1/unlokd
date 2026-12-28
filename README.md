<h1><img src="art/logo.svg" alt="unlokd" width="400"></h1>

An achievement unlocker for Xbox and PC games, written in Rust.

- Unlocks achievements one at a time, or everything left in a game.
- Auto Unlock works through a game over time, in the order and with the pauses of a gamertag you pick.
- Edits stats, and adds played time.
- Finds any Xbox One, Xbox Series or PC game by name or Title ID.
- Saves the gamerpic of any gamertag.

![The achievements of Kingdom Hearts III in unlokd](art/achievements.jpg)

Unlocking achievements outside normal play can break the Xbox terms of service and put your account at risk.

## Use

You need Windows. Spoofing and auto unlock also need the Xbox PC app, open and signed in.

1. Download unlokd from [Releases](https://github.com/KlugesBuch1/unlokd/releases), or [build it](#build-from-source).
2. Open it and sign in with your Microsoft account.
3. Pick a game under **Games**. **Your games** has the ones you played, **All games** searches the rest.
4. Unlock from there, or choose **Open in Auto Unlock**.

The **Unlock all** button is hidden until you turn it on in **Settings**.

## Which games work

| Type | How it unlocks | Supported |
| --- | --- | --- |
| Title-based | Through the Xbox achievements service | Yes |
| Event-based | Only when Xbox receives the right event for that achievement | If the game has been mapped |

Event-based games are mapped by hand, which is slow, so some are missing or only partly covered. unlokd downloads the latest [event list](https://github.com/Achievement-Labs/achievement-labs) every time it starts. Most of the templates are the work of [ethanwp28](https://github.com/ethanwp28).

## Settings

| Setting | What it does |
| --- | --- |
| Anonymous mode | Hides your gamertag, gamerpic and XUID in the app. |
| Force region | Asks Xbox for everything in English (US). When off, uses your Windows language. |
| Show "Unlock all" | Adds a button that unlocks everything left in a game. |
| Spoof the open game | Shows you as playing the game you have open under Achievements. |
| Random delays | Moves the delays of Auto Unlock by a random amount. Delays over 5 hours are replaced by a random time in your range. |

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

[MIT](LICENSE)
