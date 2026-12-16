# Stadium page (switch `stadium`, index 40)

A Stadium button on the club's Finances view opens the ground (own club; a network client asks the
host, key `!`). Built 2026-11-23 like USM 2's builder; restyled the same night after the user's
mock picture (generated, not in the repository; its left menu ignored).

## The page (`stadium.rs` `flip`)

- Header: crest, club, ground, Back. From `bar_end` on (cmui's menu bar stays).
- Left (46% of the width): the rendered ground (below). Each stand's places on a dark label,
  the crest on the centre spot, the club's name and the ground's on the two long roofs when the
  ground has a roof, a panel "Under construction" with a progress bar per work.
- Right: THE GROUND (capacity, seated, standing, room to grow, average crowd, bank), ORDER WORKS
  (seats / standing / convert tiles with - and +, 1,000..10,000, or what room is left; roof and
  heating; first click arms (gold), second orders), the key.
- "Now | Fully built" pills over the picture: the ground at its room to grow, all seated, roofed.
- **New stadium** (job 6, `NEW`; user 2026-11-23): once the ground is at its room to grow, a wide
  tile replaces seats / standing. Sizes 3,000 .. 125,000 above the ground (- / +; `SIZES`, from
  3,000 since 2026-11-24); a year + 10 days a thousand.
- **Prices** (`a_place`, user 2026-11-24, after the cm25 Glory save's turnovers a season: level
  7 0.1 million, National League 0.8, League Two 2.7, League One 6.6, Championship 13, Premier
  League 39, Man Utd 77; a little above that for European prize money later): a place costs
  60 + (the ground's size) / 16. A new stadium of 3,000 0.74 million, 15,000 15 million, 30,000
  58, 60,000 229, 125,000 984. Seats added cost half that a place, the size being the ground they
  make (`Ground::cost`): 1,000 onto 20,000 0.69 million. A full seat pays back in some 2-4
  seasons at every level. Standing, converting, roof and heating as before. First click: type the name (Enter or a
  second click orders, Escape cancels; the keys through our window proc). 30% at the order (must be
  in the bank), the rest in monthly instalments into debt if need be (`instalments`, diary `Q`
  lines; the name in `N` lines). Every other work waits. Done (`complete`): capacity = seats =
  size, roof, heating, the name written into the game's stadium record (+4): the game's own General
  Info shows it ("60000 all seater with retractable roof and under-soil heating"). "Fully built"
  shows the new one with its name and room. Test commands in cmui.click: `money n` (the human
  club's balance), `places n` (its ground n places, a quarter seated, full), `roof 0|1`; the last
  two in memory only, never save after them.
- **Room to grow of a new stadium** (`new_room`, user 2026-11-24: a level 7 club of 1,000 places
  had to build five new stadiums): by the old ground's room, not the size picked: under 15,000 ->
  30,000 (professional), under 50,000 -> 70,000 (big club), else 150,000 (`MOST`, was 125,000);
  never under a quarter over its seats. Once the ground is full the info line says what comes
  next (`full_note`): "Full. A new stadium: from 12,000 seats, room to grow to 30,000. Its next one:
  room to 70,000, then 150,000."
- Roof words: only the ground's name, on the near roof (the far roof's club name went, a friend
  2026-11-24: the crest on the pitch says it); on the amateur ground the stand's roof.
- Mowing (`Mow`): the pack's pitch is one plain green with its own id (class 0, stand 3, seg 15 =
  `PITCH_ID`); the DLL lays one of six patterns over it by the club's name (stripes across, checks,
  diagonal, diamonds, rings, stripes along) through the pitch axes (pack points 0/6/7).
- The crest lies flat on the centre spot (`flat_crest`, the pack's pitch axes); the bank balance
  has a green / red arrow against the last month's end (the diary's `B` lines, `Ground.last`).
- Tiles light up under the mouse; refusals short ("NOT ENOUGH MONEY").
- **Club shop** (`shop.rs`, user 2026-11-23): the order card's pills WORKS | CLUB SHOP. The shop
  now (level, % more merchandise this week, merchandising this season), its next level (Club shop
  +30%, Megastore +45%, Megastore and webshop +60%; 1.5 / 4 / 2 million, 120 / 180 / 90 days; job
  `SHOP`, amount = level) and four items bought at once (`ITEM`: away shirt +8%, scarves and caps
  +4%, name and number +8%, kids' kits +6%). Kept in the diary (`M` lines: seed, level, item bits),
  not in the stadium record: a new stadium keeps it. Money: a hook on the game's Sunday
  merchandise (0x59b7e0, thiscall(table, club)) adds the share to the same line (finance record
  +0xbc month, +0x15c year, the bank), plus the week's results (+3 a win, +1 a draw, -2 a defeat,
  at most 8). Computer clubs by reputation (+0x80): 6,000+ a club shop, 3,000+ away shirt and
  scarves. The building is the pack's `shop_<size>` layer, `mega_<size>` from level 2 (faint while
  built). The card (after the user's and Grok's notes): the building cut from the pack, LEVEL n OF
  3, status, WEEKLY BOOST split into BASE (shop + items) and FORM (the week's results), the next
  upgrade at the right; the items two by two, ON SALE / AVAILABLE (unlock price) / LOCKED (name and
  number, kids' kits: "Needs a club shop"). 800x600: no picture or tags, shorter words.
- A new stadium finished sooner than paid (a test's one day) pays the instalments still owed at
  once (`complete`).
- Test: cmui.ini `stadium_test_days=1` makes every work take one day; `money n` in cmui.click.
- `fit()` picks the largest font that fits; shorter words below 1280x800. Seen at 1680x1050,
  1280x800 and 800x600.
- The background picture pass (`let_picture_through`) skips the page.

## Stadium v2: other grounds, board works, sponsors, loans (2026-12-15)

Ideas after Azmaster87's "Modern Features" / Stadium Builder v2 descriptions (champman0102.co.uk
t=11204); his code, art and lists are not used, the names and figures are our own.

- **Stadium View of any club**: the Stadium button on General Info (below; the own club's from
  Finances) opens the club's ground (`finreport::open_stadium`). The header's STADIUM chip was
  taken out on the user's word, 2026-12-16. `Ground.own` (header field 20) is false for a club
  that is not the manager's own: the order card becomes STADIUM VIEW (`view_card`): works under
  way with completion date and new capacity, club sponsor, ground name and naming rights, loan.
  The **Stadium button on General Info** (`finreport.rs` `GENERAL`, seen by its "Training Ground" row), user
  2026-12-15.
- **Board works take time** (`board_works`, `snap`, the diary's tick before `complete`): the game
  grows a ground at once (season end, 0x59cfa0). A daily snapshot of every ground (places, seats,
  roof, heating) finds the growth; it is undone and queued as `G` works (seats / standing /
  conversion / roof / heating) done after `price(..).1` days. Only 1..62 days after the snapshot
  (a loaded save is no growth), host only.
- **Sponsors** (`sponsor.rs`, the order card's SPONSORS pill, kinds 9 / 10): five offers a season
  (from 1 July) for a manager's club, made when first looked at: 8 % of the larger turnover (this
  or last year; in a game's first season, with no last year, at least reputation² / 20) x 0.7-1.2
  guaranteed; four with a bonus (share of the guarantee) and an objective
  picked by the club's reputation rank in its league (win the league, top four, promotion, avoid
  relegation, a cup, an average gate 5 % up), one with no bonus at x 1.15. Two requests an offer
  for +5 / 10 / 20 %: accepted / met halfway / rejected / withdrawn at 60/25/10/5, 40/30/18/12,
  20/30/25/25 (the last request +10 withdrawn); rolls are hashes (same answer on a reload). One
  signed a season: the guarantee into other income (record +0xb4 / +0x154, `add_other_income`),
  the other offers declined. The league place is kept daily (`T` lines); the bonus is judged on 1
  July after the season: paid or missed. A computer club's sponsor is a hash pick.
- **Regional sponsors** (`REGIONAL`, 18 regions by the club's nation, `region_of`): the 2nd and
  4th offers (and the 1st when no own sponsor) come from the club's region; local businesses
  (`true`) only when the sponsor base is under 400k. A computer club's sponsor and a ground name
  are regional half the time. In the diary a regional sponsor is 1000 + its place (append only).
  Their logos: Gemini, `ui\private\sponsors\gen_regional.py` (git-excluded) into `fake\`, packed
  by `pack.py` with the rest (320 logos, ~9 MB `Data\cmui_sponsors.bin`). Names Gemini kept
  misspelling or "correcting" to the real brand were renamed in place (same slot).
- **The sponsor on the ground and shirt**: on the far roof of the rendered ground (`roof_words`,
  in the picture's key), across the kit designer's big shirt (`stadium::sponsor_of`).
- **Naming rights** (kind 11, amount = years): "<Sponsor> Stadium/Arena/Park/Ground" for 10, 15 or
  20 years, paid at once: a year is a quarter of the sponsor base or 12 a place, less 10/15/20 %
  for the longer term. The old name comes back when it ends (`R` lines); a new stadium finished
  while it runs keeps the sold name, its typed name comes back after. Not for a shared ground.
- **New stadium finance**: the PAY pill under the NEW tile cycles DURING THE BUILD (30 % now, the
  rest monthly while it is built, as before), CLUB FUNDS (all now), LOAN 5 / 10 / 20 YEARS (25 %
  down + 10 % fee, 15 % + 25 %, 10 % + 50 % on the rest), paid monthly from the next month into
  debt if need be (`L` lines). The order's amount carries the plan in its millions (`split`).
- Diary lines: `S` offers, `T` league figures, `R` naming rights, `L` loans (`sponsor::load` /
  `lines`). Client: the page's part rides with the ground (`O` / `X` lines, `sponsor::encode`).
- Not seen in the game yet.

## The rendered ground (`ui\stadium3d`)

`build_stadium.py` (Blender 5.x, no window: `blender -b --factory-startup -P build_stadium.py --
<out>`; env `STADIUM_ONLY=m` for one size; the whole pack about 70 s) builds the ground in five
sizes (`a` amateur < 3,000, `s` < 12,000, `m` < 30,000, `l` < 60,000 two tiers, `x` above), each
from one orthographic 3/4 camera, 780x1080.

Two styles (2026-12-16, the user's "Meteen A en B" after Nano Banana's critique and mockups in
`ui\stadium3d\mockups`; `STADIUM_STYLES=ab`, `STYLE`): **A** traditional town ground (brick facades
with pilasters, corrugated roofs on the front truss, brick corner blocks as high as the stands
with gates, lattice masts on them, seats in the first colour with a band of the second) and **B**
modern bowl (closed seated corners at every size, dark cladding with fins, an LED band in club
colour (id class 3), executive glass on the main stand, a white roof with tall ribs and a lit strip
under its front edge, slim white masts behind the long stands' ends, seats in one colour). Both:
dugouts and corner flags, softer floodlights; the club's mowing pattern as before (`PITCH_ID`).
The pack holds A under the old names and B as `b_base_l` etc. (50 pictures, about 37 MB). Every
ground is A; a human's new stadium takes the style picked on the page (the gold STYLE pill left of
NOW / FULLY BUILT while the NEW STADIUM tile is the next step; FULLY BUILT then shows the size and
style picked; modern by default). The order's amount carries it in the ten millions (`split`); the
diary keeps it per club (`Y` lines: seed, the ground's style, the new one's), the ground takes it
when built; a network client gets both in the ground's text (fields 22, 23). `preview.py ... b`
composes B (no mowing there); `rw` paints red first.

Amateur `a` (2026-11-24, after the user's reference picture, `sides_for` / `amateur_ground`): a
46 m covered stand with six rows of seats on the far side (roof on front posts, `RH` 2.6), open
concrete terraces with crush barriers on the near side and the east end, the west end open, a
concrete walkway behind a low wall round the pitch, slim floodlight masts, a palisade fence, a gate
in brick pillars, a brick clubhouse with a slate roof at the south-east, the ground in grass. On
the page its stand always seats (labels: seats on the stand, standing on the terrace).

The town (2026-11-24, after a friend's asset pictures; the stadium itself unchanged, checked by a
pixel diff of old and new renders): kerbs and white edge lines on the ring road, kerbs, edge lines
and pavements on the main road, kerbed car parks with paved edges and hatchback cars, leafy trees
(14 shapes, `tree_shapes`, placed as linked copies: one mesh of a thousand trees took minutes),
terraced brick / rendered houses with gables, chimneys, front gardens and railings
(`terrace_row`), food vans in club colours on paved pads instead of kiosks and trucks
(`food_van`), training pitches with cut corners, goals with nets, penalty boxes, slalom poles and
small dummies; the megastore 33 m wide (was 24).

| Picture | Engine | What |
|---|---|---|
| `base_<size>` | Eevee | stands (seats white, vomitories, entrance with club-colour canopy), striped pitch, corners, a dark paved octagonal plinth with kerb and trees, lattice floodlights |
| `id_<size>` | Workbench, flat, no smoothing | per pixel: R class (0 as drawn, 1/2 seat colour A/B, 3 club-colour trim) x80, G stand (N S W E) x80, B segment 0..15 x16 |
| `roof_<size>` | Eevee, the rest held out | the roofs (drawn over when the ground has one; faint while one is built) |
| `works_<size>` | Eevee, the rest held out | crane and scaffolding (while places or a roof are built) |
| `top_<size>` | Eevee, straight down | the clean top-down view of the brief (not in the pack, not used by the page) |
| `shop_` / `mega_<size>` + `idshop_` / `idmega_` | Eevee held out + Workbench ids | club shop / megastore beside the south stand's west end (after `ref\megastore.webp`): pillars, sign band, roof panel in club colour A (class 3), the name in colour B (class 2) |

Pictures are 1560x1080 since 2026-11-23: the page's column cuts the middle 780 as before, FULL
SCREEN (`WIDE`, a pill at the picture's top left) hides the cards and shows the whole frame. The
town round the plinth (`town`: grass, ring road, car parks, kiosks, fan zone with food trucks,
beer tent, parasols and fans, houses, training pitches) grows with the size (`LEVEL`: s one car
park and two kiosks, x the biggest; a friend's idea), and size x has seated, roofed corners
(`corners`) with the floodlights on the corner roofs. Club colours: class 3 (trim, fans, the
shop's band) takes the game's second colour (the club's main one, Chelsea blue), the shop's name
class 1; the item pictures likewise. Test setting `stadium_test_club=<name>` in cmui.ini: the
Stadium button opens that club's ground (computer clubs have no Finances screen); big computer
clubs (reputation 8,500+) have the full store.

The look follows `stadium3d\ref\stadium.webp` (user 2026-11-23: cleaner, modern, darker set, lit
pitch); the camera and frame are unchanged. `build_merch.py` (same Blender call, `-- <out>`, env
`MERCH_ONLY`) renders the shop's item icons after `ref\merch.webp` / `ref\lock.png` into
`stadium3d\merch\`: shirt, scarf, mug, jacket (green and white, 512x512, see-through) and lock
(white glyph). Not used by the DLL yet.

Materials: plain Principled BSDF; all but the seats, the club-colour trim and the lines get a
noise on colour and roughness (not plastic). Light: one sun, a spot light from each floodlight.

The pack `cmui_stadium.bin` ('CMS2'): count, 64-byte entries (name, frame size, crop x y w h,
offset, eight points: pitch centre, the four stands' middles, centre circle radius; a roof
entry's points are its two long roofs' top left / top right / bottom left), then each picture's
4-byte pixels (RGB565, alpha, id) as runs (count, pixel). About 9 MB. `install_all.ps1` copies
`stadium3d\out\cmui_stadium.bin` to every folder's `Data\`. Without it the page draws the old flat
plan (`flat`).

The DLL (`compose`, cached per size of the page, colours, capacity, roof, works): the seats in
the club's first two kit colours as a mosaic (`mosaic`: alike colours get a darker or lighter
second), by the light they were rendered in; standing segments grey by the ground's own share
(`standing`: the ends' middles first, then the long sides'); the land fades into the page (the
mock's island).

`preview.py <out> <size> [roof] [works] [shop|mega] [red] [seated]`: the same look without the
game (`red`: red and white, the reference's club).
`rle_measure.py`: what the runs save.
