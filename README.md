# CM Modern UI: Windows archive

> **This is the old version, for the original `cm0102.exe`. It gets no more updates.** The new one, built into the Rust
> edition of the game, is on the branch [`main`](https://github.com/kvothe86/CMModernUI/tree/main).

Two separate add-ons for Championship Manager 01/02 (version 3.9.68), with their source code.
Neither needs the other, and they work together. The game itself is not included: you need your
own copy.

| Add-on | What it does | Ready to use | Source |
|---|---|---|---|
| **cmui** | A modern dark look as a DLL for the original exe: attribute bars, club crests, new squad, tactics, match, news and competition screens, the Assistant's team picks and more. Every feature has its own switch. | [`cmui_package/dist/cmui`](cmui_package/dist/cmui) | [`ui/`](ui) |
| **CM Network** | Network games over the internet, not only Hamachi or LAN. Listens on all addresses, opens the router's ports with UPnP, accepts names in the join screen and compresses the game's traffic. | [`net/package`](net/package) | [`net/`](net) |

## Screenshots

At 1680x1050, the recommended resolution (CM 2025/26 database, crests fetched with `--crests`).

| | |
|---|---|
| ![Squad screen](ui/docs/screenshots/squad.png) Squad: CA stars, rating, condition, positions | ![Player profile](ui/docs/screenshots/profile.png) Player profile: attribute bars, CA/PA stars, reputation, form, positions |
| ![Assistant's pick](ui/docs/screenshots/assistant-pick.png) The Assistant picks the team and says why | ![Team report](ui/docs/screenshots/team-report.png) Team report: the assistant's best and backup eleven |
| ![Tactics](ui/docs/screenshots/tactics.png) Tactics pitch with shirts in the club's colours | ![Match screen](ui/docs/screenshots/match.png) Match screen: scores, events, key stats, last 5 minutes |
| ![League table](ui/docs/screenshots/league-table.png) League table with crests and form | ![Player stats](ui/docs/screenshots/player-stats.png) Competition stats with medals and rating pills |
| ![News](ui/docs/screenshots/news.png) News with icons, clickable names and a transfer card | ![CM Challenge goals](ui/docs/screenshots/challenge-goals.png) CM Challenge: ten career goals picked |
| ![CM Challenge RAD](ui/docs/screenshots/challenge-rad.png) CM Challenge: RAD challenges of the season | |

## CM Challenge

Part of cmui: a competition between the managers of one game, kept by the game itself. It was made
for a group of friends who play a long network career together and kept their score on a website
by hand. Now a button under the menu bar opens it as a game screen, and nobody types in a result.

- **Points from your career.** Titles, cups, supercups, European and world trophies, promotions,
  league finishes and changes of club are read from each manager's history in the save and turned
  into points (the Rules tab lists what each is worth). The Dashboard ranks the managers from
  Bronze to Legend; Season and History show every season of every manager, Stats each one's points
  by season, numbers and trophy cabinet.
- **RAD challenges.** Each season every manager spins a wheel for a random challenge on top of his
  job: "Max 1 purchase", "Play with a sweeper", "5 players from South America", "No staff"... 70 in
  all, worth 3 to 20 points. The game checks every one itself and settles them when the season
  turns; the host can still overrule a verdict.
- **Career goals** (switch `career_goals`). Each manager picks ten lifelong goals from 48, worth 10
  to 150 points: from "win the league title in a country of your choice" to "take a club from the
  lowest playable division to the Champions League" or "win De Klassieker ten times". The game ticks
  off 46 of them itself, from the history, league tables, awards and club records.

In a network game the host works it all out and keeps the league in a file next to his exe;
clients with the same cmui only read it, so everyone sees the same table. In single player it
tracks your own career, with RAD as an optional way to set yourself challenges. `challenge=0` in
`cmui.ini` switches it off. How it works, and how to take it out of the code:
[`ui/docs/challenge.md`](ui/docs/challenge.md).

## Coach

Part of cmui (switch `coach`, 1680x1050 and up): Claude as your first-team coach. A Coach button
under the menu bar opens a page with four tabs: a **pre-match briefing** (how the opponent plays,
who to stop, the XI, team and player instructions), a **post-match analysis** of your last match,
an **expanded team report** (depth, form, who to sell, what to buy, who to develop) and **Ask the
coach**, where you type questions and follow-ups.

It needs your own Anthropic API key: put `claude_api_key=sk-ant-...` in `cmui.ini`, or paste it in
`cmui_config.bat`, which also picks the model (Claude Haiku 5.5 by default, Sonnet 5.5 for deeper
answers). Without a key the button is not there. Each answer is one request billed to your key
(with Haiku about 0.1 to 0.2 cent). What is sent: your squad as your assistant sees it, the next
opponent as your scout sees them, the texts of your last match screen and of the screen you came
from. Single player and network hosts; not yet on a network client.

## Dashboard

Part of cmui (switch `export_button`): the old Print dropdown of club and competition screens is a
**Dashboard** button that opens a stats page inside the game, in cmui's dark look. What it shows
depends on where you press it:

- **Club**: league position and its move, points, goal difference, form, bank balance; a form and
  points chart, the team against the league average, recent results, goals by month, top players.
- **League**: goals per game, home / draw / away wins, a title race chart (top or bottom five),
  match trends, a form guide, goals by month, top scorers.
- **Cups and international competitions** (domestic cups, continental cups, the World Cup, the
  qualifying sections, the 26/27 Nations League): the stage now, the group tables (the old group
  stages, or the 26/27 Champions League's league phase as one table), results by round, goals per
  round, team leaders, the winner once the final is played. Worked out from the fixtures, so it
  fits both the original database and 26/27.
- **National team**: its last two years of matches, competitions and friendlies apart, and the
  squad's caps and international goals.

Hover a chart for each match or round, pick what a card shows with its buttons, click a club or
the league to open its dashboard (Back returns), click a player for his profile.

## Patch your game

Nothing here needs building: both add-ons are ready to use from the folders above.

**cmui**, either way:

- With Python: `python cmui_package/dist/cmui/install.py "<game folder>"`, or run `install.bat`
  there. Add `--crests` to fetch logos and flags for that game's database. Start the game with
  `cm0102_ui.exe`. Your `cm0102.exe` is not changed.
- With Nick's CM0102Patcher: copy `cmui.dll` into the game folder and apply the misc patches in
  [`cmui_package/dist/cmui/patches`](cmui_package/dist/cmui/patches).

The exe may already carry other patches. `install.py --check` tests every place cmui hooks and says
which features would work. See
[`HOW TO INSTALL.txt`](<cmui_package/dist/cmui/HOW TO INSTALL.txt>).

**CM Network:** copy `wsock32.dll` into the game folder, on the host and on every client. See
[`README CM Network.txt`](<net/package/README CM Network.txt>).

## Edit the source

Both need Rust with the 32-bit Windows target (`rustup target add i686-pc-windows-msvc`):

```
cd ui
cargo build --release --target i686-pc-windows-msvc

cd ../net
cargo build --release --target i686-pc-windows-msvc
```

`python ui/install.py "<game folder>"` installs your own build. Working with an AI assistant? Start
it on [`ui/AGENTS.md`](ui/AGENTS.md). [`ui/docs/INDEX.md`](ui/docs/INDEX.md) maps every screen to its code,
and [`ui/FIXES.md`](ui/FIXES.md) lists every fix with its cause.

## Logos

No club or competition logos are included, because their licence does not allow it (see
[`cmui_package/LICENCES.md`](cmui_package/LICENCES.md)). `install.py --crests` fetches them for
your own use. Please do not share the generated `Data\cmui_crests.bin`.

## Credits

- Design: mike_appguy's modern look for CM0102 (champman0102.co.uk, topic 11030)
- Flags: flagcdn.com / flagpedia.net (fetched, not included)
- cmfix Display Fix and the CM0102 community; Nick's CM0102Patcher

This is an unofficial fan project, not affiliated with Sports Interactive, Eidos or any club.
