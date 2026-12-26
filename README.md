# CM Modern UI: Rust edition

Championship Manager 01/02 with new screens, a career competition for you and your friends, better network games
and the best-known patches, all built into the game itself. It is based on the
[Rust edition](https://github.com/CM0102-Rust/CM0102) of CM 01/02 (version 2.0.5), a rewrite of the game that is
faster and fixes many old crashes.

There is no DLL and no patcher. Every feature has its own switch inside the game: **Game Settings > Extra Options**.

> **Looking for the old version?** The DLL for the original `cm0102.exe` (cmui and CM Network) is in the branch
> [`windows-archive`](https://github.com/kvothe86/CMModernUI/tree/windows-archive). It gets no more updates.

| Before | After |
|---|---|
| ![The squad screen of the original game](docs/screenshots/before-squad.png) | ![The squad screen with Modern UI](docs/screenshots/after-squad.png) |

- [Install](#install)
- [Before and after](#before-and-after)
- [Every feature explained](#every-feature-explained): [Modern UI](#modern-ui), [CM Challenge](#cm-challenge),
  [network games](#network-games), [CM patches](#cm-patches)
- [Good to know](#good-to-know)
- [Build it yourself](#build-it-yourself)
- [Credits and licence](#credits-and-licence)

## Install

You need Windows and an installed CM 01/02 with the 3.9.68 patch. The game has been free since 2008; it is not
included here.

1. Download `CM0102-Modern-UI-Setup.exe` from the [latest release](https://github.com/kvothe86/CMModernUI/releases/latest).
2. Run it, check that it shows your CM 01/02 folder and tick what you want.
3. Start the game with "CM 01-02 Modern UI" on your desktop.

The installer puts its own exe next to yours. Your `cm0102.exe` and your database stay as they are. It is not signed, so
Windows may show "Windows protected your PC".

**Updating:** run `CM Update.exe` in your game folder. It fetches only the files that changed, checks them and keeps the
version before. Your saves and settings are not touched.

**Make a copy of a save before you go on with it here.**

## Before and after

The same save, on the same day, in the original game and with Modern UI.

| Original | Modern UI |
|---|---|
| ![Player profile before](docs/screenshots/before-player.png) | ![Player profile after](docs/screenshots/after-player.png) |
| ![League table before](docs/screenshots/before-table.png) | ![League table after](docs/screenshots/after-table.png) |
| ![Tactics before](docs/screenshots/before-tactics.png) | ![Tactics after](docs/screenshots/after-tactics.png) |
| ![News before](docs/screenshots/before-news.png) | ![News after](docs/screenshots/after-news.png) |

New screens, which the original does not have:

| | |
|---|---|
| ![Dashboard](docs/screenshots/new-dashboard.png) **Dashboard** of a club | ![Stadium](docs/screenshots/new-stadium.png) **Stadium** and building works |
| ![Kit designer](docs/screenshots/new-kits.png) **Kit designer** | ![Match card](docs/screenshots/new-match-card.png) **Match card** before the kick-off |
| ![Match](docs/screenshots/new-match.png) **Match overview** | ![Extra Options](docs/screenshots/new-options.png) **Extra Options**: a switch for everything |
| ![CM Challenge](docs/screenshots/new-challenge.png) **CM Challenge** | ![Compare](docs/screenshots/new-compare.png) **Compare** two players on one page |

Club crests are not included, see [Good to know](#good-to-know).

## Every feature explained

The names in **bold** are the ones you see in Extra Options. Most changes work at once; the few that need a restart say so.

### Modern UI

#### Screen and look

| Option | What it does |
|---|---|
| **Screen Size** | One list with every size that fits your monitor. The new screens are made for 1920x1080 and 1680x1050; 800x600 is still there. |
| **Modern Look** | Dark, flat screens in steel blue with thin gold edges, a menu bar with icons, and your background pictures still visible behind the panels. |
| **Calm Look** | Softer headers, striped lists and larger news headlines. |
| **Sharp Picture At Any Window Size** | Letters, lines, crests and pictures are drawn at the size they have on your monitor instead of being stretched. |
| **Text One Size Bigger** | Larger letters in lists and tables. |
| **Club Crests And Logos** | Crests at clubs and competitions, flags at countries. Only the flags are included; a club without a crest gets a badge in its own colours. |
| **Average Ratings On A Colour** | Average ratings on a background from red to green. |
| **Keyboard Shortcuts** | F1 squad, F2 tactics, F3 news, F4 transfers, F5 player search, F6 CM Challenge, F9 save. Space continues, the arrows go back and next, + and - change an amount (with Shift in bigger steps), Page Down gives the instant result. |
| **Report Issue** | F12 takes a picture of the screen. Game Options > Report Issue puts the pictures, your screen settings, options and logs in one zip. Nothing is sent by itself. |

The game also draws in full colour now. The original uses 16 bits, which gives bands and grain in dark areas.

#### Player profile

| Option | What it does |
|---|---|
| **Wage, Contract And Value On Profile** | A strip at the top with nationality, wage, end of contract, value, caps and goals. |
| **Bars Behind Player Attributes** | A coloured bar behind every attribute, so strong and weak points stand out. |
| **Reputation, Status And Positions On Profile** | Panels for reputation, form, morale and condition, and a small pitch with his positions. |
| **Panels Over Season Stats When No Room** | Shows those panels on smaller screens too, in place of the season's figures. |
| **Current And Potential Ability In Stars** | His ability now and what he can become, in stars. |
| **Hide Current And Potential Ability** | Takes them away again, for those who do not want to know. |
| **Past Injuries And Bans On Profile** | Lists what he had before, not only what he has now. |
| **Past Moves On Transfer Tab** | His earlier transfers with dates and fees. |
| **Compare Players On One Page** | Attributes of two players side by side with a radar chart. |
| **Compare: What The Staff Say** | A short opinion from your staff on who suits you better. |
| **Profile Of Human Managers** | A profile page for you and your friends. Attributes come from your career, formation and style from your last 30 matches. |
| **Scout Stars By Player Ratings** | The recommendation stars in the player search go by position-specific weights. |
| **Scout Report On Other Clubs** | A button at other clubs: their usual shape, strong and weak points, and who to watch. |

#### Squad and tactics

| Option | What it does |
|---|---|
| **Squad In Two Wide Columns** | The whole squad on one screen, with ratings, condition, positions, games and goals. |
| **Shirts, Conditions And Figures In Tactics** | Shirts in your club's colours on the pitch, with each player's condition, plus his figures in the list. |
| **Assistant Picks The Team** | A menu on the squad screen: the assistant picks the eleven, or gives a team report with his best and second team. |
| **Three Saved Line-Ups A Club** | Save three line-ups and put one back with a click. |
| **National Team Player Pool** | For national managers: every player of the country, by position. |

#### Matches

| Option | What it does |
|---|---|
| **Both Teams On The Match Question** | Before the match: both elevens, league positions, form, players to watch, who is injured or suspended, and the last meetings. |
| **Instant Result Before The Kick-Off** | A button that plays the match at once. Not in network games. |
| **Match Overview With Key Figures And Timeline** | Shots, passing, tackling and possession next to the commentary, with goals and cards on a timeline. |
| **Commentary Speeds Superfast And Hyperspeed** | Two speeds above Fast. Every line is still shown. |
| **Weather Pictures At Matches** | A small picture for the weather. |

#### News

| Option | What it does |
|---|---|
| **News As An Inbox** | The list on the left, the open story on the right, with filters and "mark all read". |
| **News: Facts Under Short Stories** | Facts about the player or club under a story of only a few lines. |
| **Monthly News From The Staff And Pete Cheesecorner** | A monthly report from your staff and a column by a journalist with an opinion. |
| **Birthdays And Club Milestones In The News** | Birthdays, records and round numbers of games and goals. |
| **Season Review In The News And Assistant Menu** | Your season in one overview when it is over. |
| **News: Cup Draw Groups** | All groups of a cup under the story about the draw. |
| **News: Teletext Pages** | Results, tables, top scorers and pages about clubs and players, in the style of old teletext. |

#### Club and finances

| Option | What it does |
|---|---|
| **Club Header: League, Form, Fans** | League position, recent form and the mood of the supporters under the club's name. |
| **Dashboard Instead Of Print** | A page with figures and charts for a club, league, cup or national team, in place of the old Print menu. |
| **Supporters' Mood And Letters** | Supporters who react to results and transfers, and write to you. |
| **Kit Designer, Kits On The Tactics Pitch** | Design the home and away kit from 24 patterns. A kit is fixed until the season is over. |
| **Stadium Works, Shop, Sponsors** | A 3D picture of your ground. Add seats and roofs or build a new stadium, run the club shop, negotiate with sponsors and sell the ground's name. |
| **Finances: P&L Report and Contracts** | The club's finances as a signed profit and loss account, and a list of all contracts. |

#### Competitions

| Option | What it does |
|---|---|
| **Form And Goal Difference In League Tables** | The last results as coloured blocks, and a goal difference column. |
| **Competitions: Dressed Statistics and History** | Medals and crests on the statistics and history pages. |
| **Cups And Medals For Honours** | Cups and medals at what a club, player or manager has won. |

### CM Challenge

A competition between the managers of one game, kept by the game itself. Options: **CM Challenge In The Menu Bar** and
**Career Goals In CM Challenge**.

- **Points from your career.** Titles, cups, European trophies, promotions, league finishes and changes of club are read
  from your history in the save and turned into points. The Rules tab says what each is worth.
- **RAD challenges.** Every season each manager spins a wheel for an extra challenge, such as "Max 1 purchase" or "Play
  with a sweeper". The game checks it by itself.
- **Career goals.** Pick ten lifelong goals, from winning a league in a country of your choice to taking a club from the
  lowest division to the Champions League.

In a network game the host keeps the table and everyone sees the same one. On your own it follows your career.

**Coach In The Menu Bar** is an extra: Claude as your first-team coach, with a briefing before a match and an analysis
after it. It needs your own Anthropic API key, and each answer is billed to that key. Without a key the button is not there.

### Network games

| Option | What it does |
|---|---|
| **Network: Faster (Packed)** | Packs what goes between the computers, so there is less to send. |
| **Network: Join By Name, Named Addresses** | Type a name instead of an IP address. The host sees which addresses to give: local network, Hamachi or internet. |
| **Network: Open The Router Port When Hosting** | Asks your router (UPnP) to open TCP ports 6667 and 6668. Only the host needs it, and only over the internet. Off unless you choose it. |

The new screens work for network players too. Everyone needs the same version and the same screen size; the game says so
when a player has another one.

### CM patches

Well-known changes to the game, most of them from Nick's CM0102Patcher and the community. They are all off until you
switch them on.

#### Transfers and loans

| Option | What it does |
|---|---|
| **Hide Bids Of Other Clubs** | Bids between other clubs stay private. |
| **Board Does Not Reject Offers** | The board no longer turns down offers. |
| **No Unprotected Contracts** | The rule of August 2001 on unprotected contracts never starts. |
| **Youngsters Accept Foreign Offers** | Young players are willing to sign abroad. |
| **More Fees In Offer Drop-Downs** | More amounts to choose from when you make an offer. |
| **Halve Signing-On Fees** | Signing-on fees are half as high. |
| **Same Transfer Funds In Every Country** | Clubs in smaller football countries no longer get a lower budget because of their country. |
| **Loans Until End Of Season (Eng, Sco)** | Season-long loans in England and Scotland. |
| **Loans Within Top Division (Eng, Sco)** | Loans between two clubs of the top division. |
| **Smarter Loans By Computer Clubs** | Computer clubs loan out players they can miss, to clubs that suit them. |
| **Grey Players: Can Be Made Permanent** | You can give a grey player, who only fills up a squad, a real contract. |
| **Reserve Sides Sign Nobody** | B teams no longer buy players themselves. |

#### Rules and squads

| Option | What it does |
|---|---|
| **No Foreign Limit In England**, **No Foreign Player Limits** | Takes away the limit on foreign players in England, or everywhere. |
| **January Signings Play In Europe** | Winter signings may play in European cups. |
| **Loaned Players In European Squads** | You can register players you have on loan. |
| **30 Players In European Squads** | A larger European squad. |
| **B Teams Share 50 Players** | First team and B team together may have 50 players. |
| **At Least 7 Substitutes Everywhere** | Seven on the bench in every competition. |
| **9 Substitutes, 5 Can Come On** | Today's rule. |
| **UEFA Super Cup At Major Stadiums** | Played at a big ground instead of always in Monaco. |
| **Never The Same Player Twice In A Squad** | Checks the squads for doubles, a fault of the original. |
| **No Error Boxes About Short Squads** | The game goes on without those messages. |

#### Players

| Option | What it does |
|---|---|
| **No Complaints About New Positions** | Players accept training for another position. |
| **Offer New Squad Status Same Day** | No wait before you can offer another squad status. |
| **Small Reputation Loss After Complaint** | A player who complains loses 1% of his reputation at most, not up to 20%. |
| **Mark Star Players Of Own Club** | A mark at the best players of your own club. |
| **Coloured Player Attributes** | Attributes in a colour that goes with their height. |
| **Player Attributes Can Pass 20** | 20 is no longer the ceiling for what you see; the search goes along with it. |
| **Show Hidden Player Attributes** | Consistency, injury proneness, important matches and the others. |
| **Player History: One Total For Games** | Games from the start and as a substitute added up. |
| **Set Comparison Without Asking** | Marks a player for comparison without the question. |
| **Grey Players: As Good As The Squad** | Grey players get the level of the squad they fill up. |
| **Nobody Retires Before 34** | Players keep going until at least 34. |
| **Players Without A Club Retire Sooner** | Keeps the list of free players short in long games. |

#### Youngsters and new players

| Option | What it does |
|---|---|
| **Yearly Youth Intake At Every Club** | Every club gets a group of youngsters each year. |
| **Youngsters Appear At Any Club** | Not only at the same few clubs. |
| **New Players: Fair Spread Over The Clubs** | New players are spread better over the clubs. |
| **New Players: Always Try To Find A Club** | Fewer new players start without a club. |
| **Top Talents From Strong Nations** | The best new players come more often from strong football countries. |
| **New Players: Realistic Ages** | New players start at an age that fits them. |
| **New Players: Names From Their Own Country** | No more borrowed names when the country has its own. |
| **Nicknames For Young Brazilians** | As it should be. |
| **Keep Staff Ages 20 To 90 (New Game)** | A new game keeps the birth dates of very young and very old staff. |

#### Managers and jobs

| Option | What it does |
|---|---|
| **Job Offers Look At Your Results** | Your results count first when clubs look for a manager. |
| **More Job Offers From Abroad** | Foreign clubs ask you more often. |
| **Manage Any Team In Loaded Leagues** | Choose any club, also ones the game normally keeps closed. |
| **Your Manager Skill Follows Reputation** | Your ability as a manager moves along with your reputation. |
| **Managers Retire Later** | Computer managers stay in the game longer. |
| **Pink Manager Name In Menu** | Your name in pink in the menu, as in the patcher. |

#### Matches and tactics

| Option | What it does |
|---|---|
| **Pause Match On Minor Injuries** | The match stops, so you can decide yourself. |
| **Positions Next To Condition In Tactics** | Each player's positions next to his condition. |
| **No Loaded Or With/Without Ball Tactics** | A fair play rule for network games: no loaded tactics, no with/without ball. |
| **Realistic Attendances** | Attendances that fit the club and the match. |
| **No Crash On Missing Match Text** | A missing line in the language file no longer stops the game. |

### Speed and repairs

- The parts of a day that the original does one by one run on all processor cores. New game with all leagues to 24 July
  2001: **108 seconds**, against 200 for the Rust edition without our changes (one PC, December 2026, before version 2.0.5).
- Saving goes on in the background. With a save of 778 MB you can go on after 1.1 seconds instead of 17.4.
- Repaired among others: joining a network game, league tables that could get mixed up when matches were played at the
  same time, a crash when a bid was replaced, and wrong dates in the history of injuries and transfers.
- Everything of the Rust edition itself is in here too, such as saves above 2 GB.

## Good to know

- **Crests and sponsor logos are not included.** They belong to the clubs and companies. Without them you see a plain badge
  or text. A `Data\cmui_crests.bin` made with the [old version](https://github.com/kvothe86/CMModernUI/tree/windows-archive)
  works here too; please do not share it.
- **It does not work with exe patchers or other DLLs**, and not with games that bring their own leagues in a DLL. This
  is a different program from `cm0102.exe`.
- **Not tested yet:** network games over the real internet with several computers, only two copies on one PC.
- Something wrong? Use Report Issue and open an [issue](https://github.com/kvothe86/CMModernUI/issues). Look at the pictures
  in the zip first: manager names and, on Manager Status, your address can be in them.

## Build it yourself

You need [Rust](https://rustup.rs) with the 32-bit Windows target, and Python 3 with `pefile` and `capstone`.

```
rustup target add i686-pc-windows-msvc
python engenharia-reversa\montar_exe.py
```

The exe is `exe\target\i686-pc-windows-msvc\release\cm0102-rust.exe`. Copy it next to `Data` in your game folder.

| Where | What |
|---|---|
| [`rust/src/options.rs`](rust/src/options.rs) | The list of all options |
| [`rust/src/motor/`](rust/src/motor) | The game, and the new screens next to it: `look.rs`, `dashboard.rs`, `inbox.rs`, `stadium.rs`, `kits.rs` and so on |
| [`rust/src/motor/challenge/`](rust/src/motor/challenge) | CM Challenge |
| [`rust/src/net_play.rs`](rust/src/net_play.rs) | The network options |
| [`README-rust-edition.md`](README-rust-edition.md) | The README of the Rust edition, with its documents in `docs/` |

## Credits and licence

- **The Rust edition:** Lucas Pacheco and the [CM0102-Rust](https://github.com/CM0102-Rust/CM0102) contributors. Their history
  is kept in this repository, and their credits are in [`CREDITOS.en.md`](CREDITOS.en.md).
- **Design:** the look follows mike_appguy's modern design for CM 01/02 (champman0102.co.uk forum).
- **Patches:** Nick (nckstwrt) and his CM0102Patcher, Tapani, Saturn, John Locke and others of the forum.
- **Function map:** maxevans60. **Discipline Player network fix:** EertThgil with davdav. **Scout weights:** Mad Scientist.
- **Flags:** flagpedia.net (public domain). **Kit designer and more:** after ideas of Azmaster87's Modern Features.

The code is under the [MIT licence](LICENSE). Championship Manager 01/02 belongs to Sports Interactive and Eidos; no file of
the game is included. This is an unofficial fan project, not affiliated with them or with any club.
