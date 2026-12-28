# Tactics lab

[Português](README.md)

Runs the match engine of `rust/` on its own, without the game, the database or a season: invented teams with fixed tactics play thousands of matches (about 50 per second). Meant for questions such as "which formation gives the most points".

## Running it

Needs Rust with the target `i686-pc-windows-gnu`, MinGW 32-bit (`i686-w64-mingw32-gcc`), Python 3 and, outside Windows, Wine with 32-bit support. Only used under Linux with Wine so far; not tested on Windows.

```bash
python3 build.py
```

```bash
python3 experiments.py check
```

`python3 experiments.py` lists the experiments; a second argument sets the matches per opponent (default 150, four opponents). Under Linux Wine needs the folder `/run/user/<uid>` to exist, or the exe crashes. Everything generated goes to `build/`, outside git. Nothing outside this folder is changed.

- `src/main.rs`: maps the data of `exe/src/data`, replaces what belongs to the database and the screens, and plays the jobs read from stdin.
- `lab.py`: formations, instructions, running and adding up. `experiments.py`: the experiments below.

## Results (28/12/2026)

About 184,000 matches. Points per match against four fixed opponents (4-4-2, 4-5-1, 3-5-2 and attacking 4-3-3) of the same level. Without WIB/WOB and without arrows. The names and seeds of the experiments were tidied up afterwards, so a new run gives the same picture, not the same digits.

| Setup | Points | Goals |
|---|---|---|
| 4-3-2-1 (3 MC, 2 AMC, 1 FC) | 2.24 ±0.02 | 1.85-0.64 |
| 4-3-3 narrow (3 MC, 3 FC) | 2.23 ±0.02 | 2.02-0.78 |
| 4-1-3-2 narrow (DMC, 3 MC, 2 FC) | 2.22 ±0.02 | 1.76-0.60 |
| 4-4-2 with the same instructions, players without a role | 1.90 ±0.05 | 1.43-0.71 |
| 4-4-2 with everything at its default, teams of CA 60 | 0.74 ±0.04 | 0.50-1.22 |

The first three are equal within the error. Their instructions: Attacking, Pressing, Offside Trap; Forward Runs for everybody but the centre backs; Run With Ball for the full backs and the MCs.

- **Team instructions in the 4-4-2** (base 1.29 ±0.05): Pressing 1.47, Attacking 1.46, Offside Trap 1.39; no Forward Runs 0.87, Men Behind Ball 0.67, Counter Attack 0.63. Passing and tackling: within the error.
- **One top striker** (CA 190) scores most as the lone FC of the 4-3-2-1: 1.27 ±0.03 per match, 1.35 ±0.03 with Hold Up Ball, team points 2.38 and 2.44. Middle of the narrow 4-3-3: 1.01 ±0.04.
- **Attributes of that striker**, 10 against 20 (600 matches each): Jumping +33% (4.2 standard errors), Finishing +25% (3.2), Off The Ball +21% (2.7). Vision and Stamina +16% (2.1), weak with twenty attributes tested at once. The rest: no effect shown.

## What it does not tell

- The players are invented. There are no substitutions, injuries, home advantage, morale or tiredness carried over from match to match; Pressing may cost more over a season.
- The four opponents are an assumption, not the tactics of real AI clubs.
- Nothing here has been confirmed in the real game yet.
- Finishing, Heading, Dribbling, Passing, Off The Ball, Decisions, Anticipation, Long Shots and Vision are stored on another scale (raw values added to the CA). `striker_attributes` converts them; `attrs` in `lab.py` takes them raw.
