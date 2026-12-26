//! A club's money from its ground (switch `stadium`, user 2026-12-15, after Azmaster87's Stadium
//! Builder v2 descriptions; his idea only, our own names and figures):
//! - sponsorship: five offers a season (from 1 July), each a guaranteed payment and maybe a
//!   performance bonus with an objective; two requests per offer for 5, 10 or 20 % more, which
//!   the sponsor accepts, meets halfway, rejects or answers by walking away; one signed a season,
//!   its guarantee paid at once, its bonus judged after the season (the next July);
//! - naming rights: the ground's name sold for 10, 15 or 20 years, paid at once;
//! - a new stadium's finance: club funds or a loan of 5, 10 or 20 years (25 % down and a 10 %
//!   fee, 15 % and 25 %, 10 % and 50 %), paid monthly from the month after the order.
//! Kept in the diary file (`S`, `T`, `R`, `L` lines); the page's part goes to a client with the
//! ground (`Page`). Money goes in as other income (finance record +0xb4 / +0x154).
use crate::*;

const TODAY: usize = 0xae2c90; // Date: i16 day of the year, i16 year

/// The sponsors' logos: Data\cmui_sponsors.bin (ui\private\sponsors\pack.py, kept out of git):
/// b"CMSP", u16 count, then each: u8 name length, name, u16 w, u16 h, w*h RGB565 on white.
fn logos() -> &'static [(String, i32, i32, Vec<u16>)] {
    static L: std::sync::OnceLock<Vec<(String, i32, i32, Vec<u16>)>> = std::sync::OnceLock::new();
    L.get_or_init(|| std::fs::read("Data\\cmui_sponsors.bin").ok().and_then(|d| parse_logos(&d)).unwrap_or_default())
}

fn parse_logos(d: &[u8]) -> Option<Vec<(String, i32, i32, Vec<u16>)>> {
    if d.get(..4)? != b"CMSP" {
        return None;
    }
    let u16_at = |at: usize| d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let mut at = 6;
    let mut out = Vec::new();
    for _ in 0..u16_at(4)? {
        let n = *d.get(at)? as usize;
        let name = d.get(at + 1..at + 1 + n)?.iter().map(|&c| c as char).collect();
        at += 1 + n;
        let (w, h) = (u16_at(at)? as i32, u16_at(at + 2)? as i32);
        at += 4;
        let px = (0..(w * h) as usize).map(|k| u16_at(at + 2 * k)).collect::<Option<Vec<_>>>()?;
        at += 2 * px.len();
        out.push((name, w, h, px));
    }
    Some(out)
}

/// A sponsor's logo in the box (its shape kept, centred), each pixel the average of those under
/// it; `plate`: on its white, else the white let through (on a shirt). False when it has none.
pub unsafe fn draw_logo(name: &str, r: (i32, i32, i32, i32), plate: bool) -> bool {
    paint_logo(name, r, 0, |rgb| {
        let white = *rgb.iter().min().unwrap() as u32;
        (rgb565(rgb), if plate { 255 } else { 255 - (white.saturating_sub(190) * 255 / 65).min(255) })
    })
}

/// The logo in one colour, its dark parts as `ink` (a kit maker's on a dark button, on a shirt).
pub unsafe fn draw_logo_ink(name: &str, r: (i32, i32, i32, i32), ink: [u8; 3]) -> bool {
    draw_ink_cut(name, r, ink, 0)
}

/// The logo in one colour without its last line when that line is less than `tail` % of the
/// logo high: a maker's mark without the name under it (50), a sponsor without its tagline (25).
pub unsafe fn draw_ink_cut(name: &str, r: (i32, i32, i32, i32), ink: [u8; 3], tail: i32) -> bool {
    paint_logo(name, r, tail, |rgb| {
        let light = (rgb[0] as u32 * 3 + rgb[1] as u32 * 6 + rgb[2] as u32) / 10;
        (rgb565(ink), (255 - light).saturating_sub(20) * 255 / 235)
    })
}

/// The rows of a logo without its last line: everything above the last blank gap, when the line
/// under it is less than `tail` % of the logo; else the whole logo. ponytail: a row is blank when
/// no pixel is darker than light grey, so a part that is all pale would be cut.
fn mark_rows(w: i32, h: i32, px: &[u16], tail: i32) -> (i32, i32) {
    let inked = |y: i32| (0..w).any(|x| {
        let p = px[(y * w + x) as usize] as u32;
        ((p >> 11) * 255 / 31).min(((p >> 5) & 63) * 255 / 63).min((p & 31) * 255 / 31) < 190
    });
    let (Some(top), Some(bottom)) = ((0..h).find(|&y| inked(y)), (0..h).rev().find(|&y| inked(y))) else { return (0, h) };
    let Some(gap) = (top..=bottom).rev().find(|&y| !inked(y)) else { return (0, h) };
    let Some(end) = (top..gap).rev().find(|&y| inked(y)) else { return (0, h) };
    if (bottom - gap) * 100 < (bottom - top) * tail && (end - top) * 4 > bottom - top { (top, end + 1) } else { (0, h) }
}

unsafe fn paint_logo(name: &str, (x1, y1, x2, y2): (i32, i32, i32, i32), tail: i32, pixel: impl Fn([u8; 3]) -> (u16, u32)) -> bool {
    let Some((_, w, h, px)) = logos().iter().find(|l| l.0 == name) else { return false };
    let (top, end) = if tail > 0 { mark_rows(*w, *h, px, tail) } else { (0, *h) };
    let px = &px[(top * w) as usize..];
    let (w, h) = (*w, end - top);
    let s = ((x2 - x1) as f32 / w as f32).min((y2 - y1) as f32 / h as f32).min(1.0);
    let (dw, dh) = (((w as f32 * s) as i32).max(1), ((h as f32 * s) as i32).max(1));
    blend(x1 + (x2 - x1 - dw) / 2, y1 + (y2 - y1 - dh) / 2, dw, dh, |c, r| {
        let (sx0, sy0) = (c * w / dw, r * h / dh);
        let (sx1, sy1) = (((c + 1) * w / dw).max(sx0 + 1).min(w), ((r + 1) * h / dh).max(sy0 + 1).min(h));
        let (mut sum, mut n) = ([0u32; 3], 0u32);
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let p = px[(y * w + x) as usize] as u32;
                sum[0] += (p >> 11) * 255 / 31;
                sum[1] += ((p >> 5) & 63) * 255 / 63;
                sum[2] += (p & 31) * 255 / 31;
                n += 1;
            }
        }
        pixel(sum.map(|v| (v / n.max(1)) as u8))
    });
    true
}

/// Sponsors: spoofs of real shirt sponsors (user 2026-12-15: "fakes op basis van echte sponsoren
/// is het leukst"), never the real name. Append only: the diary keeps a sponsor by its place.
pub const SPONSORS: [&str; 64] = [
    "Fly Emiraats", "Baghdad Airways", "Fodafone", "Samsong", "Philibs", "Heinekin",
    "Jupilaar", "Karlsberg", "Coco-Cola", "Pepsy", "Red Bill", "Gasprom",
    "Standerd Chartered", "Aun", "Chevrolay", "Opal", "Toshibo", "Sharpe",
    "JVG", "Sego", "Holsen", "Parmalot", "Pirello", "Kandy",
    "Rakutan", "Spotifly", "Qatar Airwaves", "Turkisch Airlines", "Unibat", "Bwon",
    "Betwey", "Ziggi", "AFOS Software", "Plus600", "Yokohoma Tyres", "Alianz",
    "Siemans", "Telekon", "Hyundia", "Kai Motors", "Mastercart", "Vizza",
    "Amstil", "Grolsh", "Bavarya", "Brant Bier", "Eneko", "Vattenfal",
    "Robobank", "Lotta", "Tota", "Bookling.com", "Jumbe", "Albert Hein",
    "Hisence", "Fort Motors", "Volkswaggon", "Audy", "Mercedez", "Adodis",
    "Nikkie", "Panther", "Umbra", "Reebak",
];

/// Regional sponsors (user 2026-12-15: "meer sponsors, beetje van alles wat en regio specifiek"):
/// spoofs of each region's own brands, banks, beers, shops and airlines, and (`true`) local
/// businesses only a small club is offered. Append only: in the diary a sponsor here is
/// `REGIONAL_AT` + its place, the same in every build.
const REGIONAL_AT: u16 = 1000;
pub const REGIONAL: &[(&str, u8, bool)] = &[
    // 0 Holland
    ("ABM Amro", 0, false), ("IMG Bank", 0, false), ("Akmea", 0, false), ("Nationaale-Nederlanden", 0, false),
    ("KPM", 0, false), ("Essant", 0, false), ("Hertog Jen", 0, false), ("Dauwe Egberts", 0, false),
    ("Kruidvaat", 0, false), ("Coolbleu", 0, false), ("Gazelli Fietsen", 0, false), ("Praxsis", 0, false),
    ("Thuisbezorgt", 0, false), ("Hemma", 0, false), ("Stroopwafel & Co", 0, false),
    ("Bakkerij De Molen", 0, true), ("Autobedrijf Van Dongen", 0, true), ("Frietkraam De Hoek", 0, true),
    ("Hoveniers Jansen", 0, true), ("Peters Installatie", 0, true),
    // 1 Belgium
    ("Stella Artwa", 1, false), ("Duvell", 1, false), ("Leffa", 1, false), ("Proximis", 1, false),
    ("Belfuis", 1, false), ("KBS Bank", 1, false), ("Delhaise", 1, false), ("Colruit", 1, false),
    ("Lotis Speculoos", 1, false), ("Cote d'Ors", 1, false), ("Brussels Airlijn", 1, false), ("Ethiaz", 1, false),
    ("Frituur 't Pleintje", 1, true), ("Slagerij Vermeulen", 1, true), ("Garage Claes", 1, true),
    // 2 England and Wales
    ("Barkleys", 2, false), ("Tesko", 2, false), ("Sainsbary's", 2, false), ("Carlink", 2, false),
    ("Ladbrookes", 2, false), ("William Hall", 2, false), ("Bet356", 2, false), ("Vergin Media", 2, false),
    ("Thomas Crook", 2, false), ("Greggz", 2, false), ("Weetabics", 2, false), ("Brittish Gas", 2, false),
    ("HSBS", 2, false), ("Aviba", 2, false), ("Walkerz Crisps", 2, false),
    ("The Red Lion", 2, true), ("Smith & Sons Builders", 2, true), ("Dave's Plumbing", 2, true),
    ("Kebab King", 2, true), ("Hargreaves Haulage", 2, true),
    // 3 Scotland
    ("Tennant's Lagar", 3, false), ("Irn Bri", 3, false), ("Scottish Powr", 3, false), ("Belhavn", 3, false),
    ("Glenfiddle", 3, false), ("Clydesdail Bank", 3, false), ("Calmac Ferries", 3, false),
    ("McLeod Motors", 3, true), ("Highland Haulage", 3, true), ("The Thistle Bar", 3, true),
    // 4 Germany, Austria, Switzerland
    ("Lufthansee", 4, false), ("Bitberger", 4, false), ("Krombacker", 4, false), ("Warstainer", 4, false),
    ("Paulanner", 4, false), ("Veltinz", 4, false), ("Evonix", 4, false), ("Lidle", 4, false),
    ("Aldy", 4, false), ("Haribu", 4, false), ("Commerzbonk", 4, false), ("Deutsche Bahm", 4, false),
    ("Raiffeisn", 4, false), ("Swisscon", 4, false), ("Ottakringa", 4, false),
    ("Bäckerei Schmidt", 4, true), ("Autohaus Becker", 4, true), ("Metzgerei Wagner", 4, true),
    // 5 France
    ("Orangé", 5, false), ("Carrefoure", 5, false), ("Peugot", 5, false), ("Renaut", 5, false),
    ("Citrouen", 5, false), ("Air Frans", 5, false), ("BNP Paribus", 5, false), ("Credit Agricoal", 5, false),
    ("Danon", 5, false), ("Kronenburg", 5, false), ("Michelan", 5, false), ("Betclick", 5, false),
    ("Boulangerie Martin", 5, true), ("Garage Dubois", 5, true), ("Cafe du Stade", 5, true),
    // 6 Spain
    ("Mahau", 6, false), ("Estrella Damn", 6, false), ("Movistarr", 6, false), ("Banco Santo", 6, false),
    ("BBVE", 6, false), ("Iberdrolla", 6, false), ("Iberria", 6, false), ("Repsoll", 6, false),
    ("Mercadonna", 6, false), ("Codera", 6, false), ("El Corte Ingleze", 6, false),
    ("Bar Paco", 6, true), ("Construcciones Garcia", 6, true), ("Talleres Lopez", 6, true),
    // 7 Portugal
    ("Sagress", 7, false), ("Super Bok", 7, false), ("Meu", 7, false), ("Millennio", 7, false),
    ("Galpe", 7, false), ("TAB Air", 7, false), ("Betanu", 7, false), ("Delta Cafez", 7, false),
    ("Pastelaria Silva", 7, true), ("Oficina Costa", 7, true),
    // 8 Italy
    ("Fiad", 8, false), ("Enny", 8, false), ("Peronni", 8, false), ("Morretti", 8, false),
    ("Barila", 8, false), ("Lavazzo", 8, false), ("Unicredito", 8, false), ("Intesa San Paulo", 8, false),
    ("Ferrera", 8, false), ("Snei", 8, false), ("Alitallia", 8, false),
    ("Pizzeria Da Mario", 8, true), ("Autofficina Rossi", 8, true), ("Gelateria Bianchi", 8, true),
    // 9 Scandinavia and Finland
    ("Tuborc", 9, false), ("Volvi", 9, false), ("Saap", 9, false), ("Ikia", 9, false),
    ("Ericsonn", 9, false), ("Nokio", 9, false), ("Telenorr", 9, false), ("Equinoor", 9, false),
    ("Danske Bonk", 9, false), ("Nordia", 9, false), ("Lago", 9, false), ("SAZ Airlines", 9, false),
    ("Bergström Bygg", 9, true), ("Hansen Rør", 9, true), ("Virtanen Kuljetus", 9, true),
    // 10 Eastern Europe
    ("Lukoyl", 10, false), ("Aeroflott", 10, false), ("Sberbonk", 10, false), ("Baltiq", 10, false),
    ("Orlenn", 10, false), ("PKU Bank", 10, false), ("Skodda", 10, false), ("Pilsner Urkell", 10, false),
    ("Budvarr", 10, false), ("Zywieck", 10, false), ("Tipsportt", 10, false), ("Fortunna", 10, false),
    ("Kyivstarr", 10, false), ("Dacya", 10, false), ("Ursuz", 10, false),
    ("Nowak Transport", 10, true), ("Novak Stavby", 10, true), ("Horvat Gradnja", 10, true),
    // 11 Turkey
    ("Turkcel", 11, false), ("Ulkar", 11, false), ("Efez", 11, false), ("Garanty Bank", 11, false),
    ("Is Bonkasi", 11, false), ("Bekko", 11, false), ("Arcelick", 11, false), ("Pegasys", 11, false),
    ("Yilmaz Insaat", 11, true), ("Kebapci Hasan", 11, true),
    // 12 Greece and Cyprus
    ("OPAB", 12, false), ("Stoiximun", 12, false), ("Cosmotel", 12, false), ("Alpha Bier", 12, false),
    ("Aegaen Airlines", 12, false), ("Mythoz", 12, false), ("Novibett", 12, false),
    ("Taverna Nikos", 12, true), ("Nikos Marine", 12, true),
    // 13 South America
    ("Petrobraz", 13, false), ("Brahmo", 13, false), ("Itao", 13, false), ("Quilmez", 13, false),
    ("Banco do Brazil", 13, false), ("Kaixa", 13, false), ("Unimeb", 13, false), ("Klaro", 13, false),
    ("Latan", 13, false), ("Bradescu", 13, false),
    ("Churrascaria Gaucho", 13, true), ("Ferreteria Gomez", 13, true),
    // 14 North America
    ("Budweisser", 14, false), ("Coorz", 14, false), ("Targett", 14, false), ("Verizen", 14, false),
    ("Bimbu", 14, false), ("Telsel", 14, false), ("Coronna", 14, false), ("Modello", 14, false),
    ("Tecatte", 14, false), ("Herbalyfe", 14, false), ("Delto Air", 14, false),
    ("Joe's Diner", 14, true), ("Hank's Hardware", 14, true), ("Taqueria El Rey", 14, true),
    // 15 Asia and Oceania
    ("Hitachy", 15, false), ("Canin", 15, false), ("Asahee", 15, false), ("Kirim", 15, false),
    ("Suntori", 15, false), ("LJ Electronics", 15, false), ("Tingtau", 15, false), ("Huawai", 15, false),
    ("Qantaz", 15, false), ("Toohayz", 15, false), ("Etisalad", 15, false), ("Saudie", 15, false),
    ("Tanaka Motors", 15, true), ("Bondi Surf Shop", 15, true),
    // 16 Ireland and Northern Ireland
    ("Guinnes", 16, false), ("Bank of Eire", 16, false), ("Kerrygoald", 16, false), ("Jamesen", 16, false),
    ("Paddy Powel", 16, false), ("Aer Lingos", 16, false), ("Bulmerz", 16, false),
    ("O'Brien's Bar", 16, true), ("Murphy Builders", 16, true),
    // 17 Africa
    ("MTM", 17, false), ("Castel Lagar", 17, false), ("Vodacum", 17, false), ("Safaricon", 17, false),
    ("Glow Mobile", 17, false), ("Dangotte", 17, false), ("Ethiopean Air", 17, false), ("Royal Air Marroc", 17, false),
    ("Mama Africa Foods", 17, true),
    // (2026-12-16, user: "plenty more sponsors for plenty more regions": a nation's own region on
    // top of its broad one, `local_region_of`; logos drawn as SVG, private\sponsors\svg_logos.py)
    // 18 Sweden
    ("Swedbonk", 18, false), ("Handelsbankken", 18, false), ("ICO Maxi", 18, false), ("Elektroluks", 18, false),
    ("Scanja", 18, false), ("Absolutt", 18, false), ("Lindqvist Bygg", 18, true), ("Kanelbullen Café", 18, true),
    // 19 Norway
    ("DMB Bank", 19, false), ("Ringnæs", 19, false), ("Norwegiann", 19, false), ("Hydroo", 19, false),
    ("Kiwy Butikk", 19, false), ("Freija", 19, false), ("Olsen Fiskehandel", 19, true), ("Fjord Bilverksted", 19, true),
    // 20 Denmark
    ("Carlsbergg", 20, false), ("Lejo", 20, false), ("Maersq", 20, false), ("Arlo Foods", 20, false),
    ("Jyske Bonk", 20, false), ("Pandorra", 20, false), ("Bager Jensen", 20, true), ("Nielsen VVS", 20, true),
    // 21 Finland
    ("Fazzer", 21, false), ("Finnaer", 21, false), ("Kof Olut", 21, false), ("Elisaa", 21, false),
    ("Nokiyan Renkaat", 21, false), ("Valiu", 21, false), ("Korhonen Rakennus", 21, true), ("Grilli Kioski", 21, true),
    // 22 Iceland and the Faroes
    ("Icelandaer", 22, false), ("Landsbankin", 22, false), ("Egill's Malt", 22, false), ("Atlantik Airways", 22, false),
    ("Reykja Fisk", 22, true), ("Hraun Bílar", 22, true),
    // 23 Russia and Belarus
    ("Rosneff", 23, false), ("VTV Bank", 23, false), ("MTZ Mobil", 23, false), ("Yandeks", 23, false),
    ("Megafonn", 23, false), ("Belaviya", 23, false), ("Ivanov Avtoservis", 23, true), ("Pelmeni Dom", 23, true),
    // 24 Ukraine
    ("Obolonn", 24, false), ("PrivatBonk", 24, false), ("Nova Poshtta", 24, false), ("Roshenn", 24, false),
    ("Ukrnaffta", 24, false), ("Parimatchh", 24, false), ("Shevchenko Budivnytstvo", 24, true), ("Borshch House", 24, true),
    // 25 Poland
    ("Tysky", 25, false), ("Lekh", 25, false), ("LOD Polish", 25, false), ("Allegrro", 25, false),
    ("Biedronkka", 25, false), ("PZY Insurance", 25, false), ("STZ Zaklady", 25, false),
    ("Kowalski Budownictwo", 25, true), ("Piekarnia Zielinski", 25, true),
    // 26 Czech Republic and Slovakia
    ("Kozell", 26, false), ("Staropramenn", 26, false), ("CEZZ Energie", 26, false), ("Ceska Sporitelnna", 26, false),
    ("Kofolla", 26, false), ("Slovnaff", 26, false), ("Tatra Bonka", 26, false), ("Dvorak Stavby", 26, true),
    ("Hospoda U Lva", 26, true),
    // 27 Hungary
    ("OTB Bank", 27, false), ("MOLL", 27, false), ("Drehrr", 27, false), ("Whizz Air", 27, false),
    ("Tokay Borok", 27, false), ("Szerencse Rt", 27, false), ("Nagy Epito", 27, true), ("Kovacs Pekseg", 27, true),
    // 28 Romania and Moldova
    ("Petromm", 28, false), ("BCT Bank", 28, false), ("Timisoreanna", 28, false), ("Superbett", 28, false),
    ("Banca Transilvanya", 28, false), ("Moldcel", 28, false), ("Popescu Constructii", 28, true), ("Mici & Bere", 28, true),
    // 29 Bulgaria
    ("Zagorrka", 29, false), ("Kamenitsa", 29, false), ("Efbett", 29, false), ("Vivakom", 29, false),
    ("DSK Bonk", 29, false), ("Bulgaria Aer", 29, false), ("Ivanov Stroy", 29, true), ("Banitsa Bakery", 29, true),
    // 30 Croatia, Slovenia, Bosnia
    ("Ozujskko", 30, false), ("Karlovacco", 30, false), ("Podravca", 30, false), ("INNA Petrol", 30, false),
    ("Lassko", 30, false), ("Merkator", 30, false), ("Zagrebska Banka", 30, false), ("Sarajevskko", 30, false),
    ("Kovac Auto", 30, true), ("Konoba Jadran", 30, true),
    // 31 Serbia, Montenegro, Macedonia, Albania, Kosovo
    ("Jellen Pivo", 31, false), ("Telesrb", 31, false), ("NIZ Petrol", 31, false), ("Mozzartt", 31, false),
    ("Meridian Bett", 31, false), ("Skopskko", 31, false), ("Albtelekom", 31, false),
    ("Petrovic Gradnja", 31, true), ("Kafana Dunav", 31, true),
    // 32 The Baltics
    ("Aldarris", 32, false), ("Sakku", 32, false), ("Utenoss", 32, false), ("aerBaltik", 32, false),
    ("Tele3", 32, false), ("Maxxima", 32, false), ("Ozols Celtnieciba", 32, true), ("Tamm Ehitus", 32, true),
    // 33 The Caucasus and Central Asia
    ("Kazaktelekom", 33, false), ("Aer Astana", 33, false), ("Kaspy Bank", 33, false), ("Borjomy", 33, false),
    ("Azercell", 33, false), ("SOKAR", 33, false), ("Yucom", 33, false), ("Aliyev Tikinti", 33, true),
    ("Khachapuri House", 33, true),
    // 34 Austria
    ("Stiegel", 34, false), ("Gosserr", 34, false), ("Erste Bonk", 34, false), ("OMW", 34, false),
    ("Austrian Airlinez", 34, false), ("Admirale", 34, false), ("Mannar", 34, false), ("Huber Bau", 34, true),
    ("Konditorei Gruber", 34, true),
    // 35 Switzerland and Liechtenstein
    ("UBZ", 35, false), ("Credit Swiss", 35, false), ("Nestlay", 35, false), ("Rolax", 35, false),
    ("Lindtt", 35, false), ("Feldschlössen", 35, false), ("Swizz", 35, false), ("Käserei Meier", 35, true),
    ("Garage Keller", 35, true),
    // 36 Wales
    ("Brayns", 36, false), ("Admirall", 36, false), ("Principallity", 36, false), ("Tiny Rebbel", 36, false),
    ("Dwr Cymraeg", 36, false), ("Jones the Butcher", 36, true), ("Evans Coaches", 36, true),
    // 37 Northern Ireland
    ("Harpp", 37, false), ("Taito Crisps", 37, false), ("Bushmils", 37, false), ("Powr NI", 37, false),
    ("Belfast Telegraf", 37, false), ("McCann Motors", 37, true), ("The Crown Saloon", 37, true),
    // 38 Brazil
    ("Skoll", 38, false), ("Antarticca", 38, false), ("Ambevv", 38, false), ("Vivoh", 38, false),
    ("Goll Linhas", 38, false), ("Magazine Luisa", 38, false), ("Betnacionall", 38, false), ("Havaianaz", 38, false),
    ("Oficina do Joao", 38, true), ("Padaria Santos", 38, true),
    // 39 Argentina and Uruguay
    ("Aerolineas Argentinaz", 39, false), ("YPP", 39, false), ("Banco Nacionn", 39, false), ("Personall", 39, false),
    ("Pilsenn", 39, false), ("Patagonnia", 39, false), ("Havana Alfajores", 39, false),
    ("Parrilla Don Carlos", 39, true), ("Kiosco La Esquina", 39, true),
    // 40 The Andes and the north of South America
    ("Aguilla", 40, false), ("Cristall", 40, false), ("Avianka", 40, false), ("Bancolombbia", 40, false),
    ("Entell", 40, false), ("Cuzquena", 40, false), ("Pollar", 40, false), ("Inca Kolla", 40, false),
    ("Ferreteria Rojas", 40, true), ("Empanadas Doña Rosa", 40, true),
    // 41 The USA and Canada
    ("AT&V", 41, false), ("Walmort", 41, false), ("Tim Hortonz", 41, false), ("Molsonn", 41, false),
    ("Rogerz", 41, false), ("Labbatt", 41, false), ("Amerikan Airlines", 41, false), ("Stake Farm", 41, false),
    ("Mike's Auto Body", 41, true), ("Maple Leaf Diner", 41, true),
    // 42 Mexico, Central America and the Caribbean
    ("Pemexx", 42, false), ("Aeromexicco", 42, false), ("Banortte", 42, false), ("Kaliente", 42, false),
    ("OXXA", 42, false), ("Red Stryp", 42, false), ("Imperiall", 42, false), ("Taller Hernandez", 42, true),
    ("Tortilleria La Lupita", 42, true),
    // 43 Japan
    ("Toyoda", 43, false), ("Panasonnic", 43, false), ("Sonny", 43, false), ("Nissen", 43, false),
    ("Sapporro", 43, false), ("ANO Airways", 43, false), ("Uniklo", 43, false), ("Sato Ramen", 43, true),
    ("Yamamoto Kensetsu", 43, true),
    // 44 South Korea
    ("SJ Telecom", 44, false), ("Kumhoo", 44, false), ("Korean Aer", 44, false), ("Lottee", 44, false),
    ("Kass Beer", 44, false), ("Hyte Jinro", 44, false), ("Nexxon", 44, false), ("Kim's Chicken", 44, true),
    ("Park Construction", 44, true),
    // 45 China
    ("Alibabba", 45, false), ("Tencentt", 45, false), ("Xiaomy", 45, false), ("Wandah", 45, false),
    ("Air Chyna", 45, false), ("Haierr", 45, false), ("Bank of Chyna", 45, false), ("Wang Noodle House", 45, true),
    ("Li Hardware", 45, true),
    // 46 Australia and New Zealand
    ("Karlton Draught", 46, false), ("Telstrra", 46, false), ("Kommbank", 46, false), ("Woolwerths", 46, false),
    ("Air New Zeeland", 46, false), ("Steinlagar", 46, false), ("Sportsbett", 46, false),
    ("Smith's Fish & Chips", 46, true), ("Outback Plumbing", 46, true),
    // 47 The Gulf and the Middle East
    ("Aramko", 47, false), ("Ooredu", 47, false), ("Al Rajhee Bank", 47, false), ("STK Telecom", 47, false),
    ("Almaraii", 47, false), ("Riyad Aer", 47, false), ("Iran Kodro", 47, false), ("Al Noor Trading", 47, true),
    ("Shawarma Palace", 47, true),
    // 48 Israel
    ("Tevah", 48, false), ("El Ale", 48, false), ("Bank Hapoalimm", 48, false), ("Goldstarr", 48, false),
    ("Elitt", 48, false), ("Winnerr", 48, false), ("Cohen Builders", 48, true), ("Falafel Shalom", 48, true),
    // 49 South and South-East Asia
    ("Chang Bier", 49, false), ("Singah", 49, false), ("Air Asya", 49, false), ("Garudda", 49, false),
    ("Relyance", 49, false), ("Petronaz", 49, false), ("Singapore Airlinez", 49, false), ("Tigar Beer", 49, false),
    ("Kingfischer", 49, false), ("Warung Pak Budi", 49, true), ("Sharma Electricals", 49, true),
    // 50 North Africa
    ("Marok Telecom", 50, false), ("Orascomm", 50, false), ("EgyptAer", 50, false), ("Djezy", 50, false),
    ("Attijari Bonk", 50, false), ("Tunisaer", 50, false), ("Patisserie El Amal", 50, true), ("Garage Benali", 50, true),
    // 51 West and Central Africa
    ("Star Lagar", 51, false), ("Access Bonk", 51, false), ("First Bonk", 51, false), ("Aer Peace", 51, false),
    ("Bet9ya", 51, false), ("Indomy", 51, false), ("Ekobank", 51, false), ("Mama Put Kitchen", 51, true),
    ("Okafor Motors", 51, true),
    // 52 Southern and East Africa
    ("Castlle Lager", 52, false), ("Standard Bonk", 52, false), ("Abza", 52, false), ("Kenya Aer", 52, false),
    ("Tuskar", 52, false), ("Hollywoodbetz", 52, false), ("Shopwrite", 52, false), ("Nandoz", 52, false),
    ("Braai Masters", 52, true), ("Nyama Choma Grill", 52, true),
    // (2026-12-16, user: "vuil aan tot 2000 sponsors (SVG aanvullen) met de grappigste
    // sponsornamen die lijken op echte": more per region, logos by svg_logos.py)
    // + region 0
    ("Sentraal Beheer", 0, false), ("Interpolus", 0, false), ("Zilveren Kruus", 0, false),
    ("Bunk Bank", 0, false), ("Knap Bank", 0, false), ("De Volksbonk", 0, false), ("Menzus", 0, false),
    ("Triodoss Bank", 0, false), ("Gulpenir", 0, false), ("La Trapp", 0, false), ("Oranjeboem", 0, false),
    ("Dommelsj", 0, false), ("Texelz Bier", 0, false), ("Chocomelk", 0, false), ("Fristie", 0, false),
    ("Optimol", 0, false), ("Transavja", 0, false), ("Corendom Reizen", 0, false), ("Martenair", 0, false),
    ("T-Mobiel", 0, false), ("Odidoo", 0, false), ("Youfoon", 0, false), ("Simjo", 0, false),
    ("Sjell Benzine", 0, false), ("Greenchoise", 0, false), ("Vandebroon", 0, false),
    ("Nuun Energie", 0, false), ("Holland Kasino", 0, false), ("Jacks Cassino", 0, false),
    ("Totoo", 0, false), ("Durk Supermarkt", 0, false), ("Spaar Markt", 0, false), ("Vomaar", 0, false),
    ("Hoogvliegt", 0, false), ("Poiezz", 0, false), ("Axion Winkels", 0, false), ("Blokkert", 0, false),
    ("Bol.kom", 0, false), ("Wekkamp", 0, false), ("Medimarkt", 0, false), ("De Bijenkorv", 0, false),
    ("Karwij", 0, false), ("Intratuun", 0, false), ("Calvee Pindakaas", 0, false), ("Verkaade", 0, false),
    ("Unnox Worst", 0, false), ("Friese Vlug", 0, false), ("Fiebo", 0, false), ("Smullert", 0, false),
    // + region 1
    ("Maas Pils", 1, false), ("Kristal Alken", 1, false), ("Primuss", 1, false), ("Orvall", 1, false),
    ("Shimay", 1, false), ("Westmalla", 1, false), ("Kastiel Bier", 1, false), ("Hoegaardin", 1, false),
    ("Kwek", 1, false), ("Deliriom", 1, false), ("Fortiss", 1, false), ("Argentaa", 1, false),
    ("Crelon", 1, false), ("Beobonk", 1, false), ("AXXA", 1, false), ("Ageess", 1, false),
    ("Telenut", 1, false), ("Mobile Vikkings", 1, false), ("TUI flai", 1, false), ("Electrabul", 1, false),
    ("Luminuss", 1, false), ("Fluviuss", 1, false), ("Okee Markt", 1, false), ("Maatch", 1, false),
    ("Bposte", 1, false), ("De Lijm", 1, false), ("NMBZ", 1, false), ("Neuhuis", 1, false),
    ("Callebout", 1, false), ("De Standaart", 1, false), ("Briko", 1, false), ("Torfz Schoenen", 1, false),
    ("Napoleon Gamez", 1, false), ("Frituur De Gouden Friet", 1, true), ("Bakkerij Brood-Wijs", 1, true),
    ("Slagerij Worst Case", 1, true), ("Cafe Het Vol Glas", 1, true), ("Kapper Kuif & Co", 1, true),
    ("Garage Wiel & Deal", 1, true),
    // + region 2
    ("Lloyds Bonk", 2, false), ("NatWast", 2, false), ("Santandeer", 2, false), ("Halifux", 2, false),
    ("Nationwhy", 2, false), ("Monzoo", 2, false), ("Starlin Bank", 2, false), ("Yorkshare Bank", 2, false),
    ("TSBee", 2, false), ("Carlin Lager", 2, false), ("Fostas", 2, false), ("Boddingtonz", 2, false),
    ("Newcastle Broon Ale", 2, false), ("Hobgoblyn", 2, false), ("Doom Bahr", 2, false),
    ("Theakstun", 2, false), ("Strongbough", 2, false), ("Lucozaid", 2, false), ("Ribeena", 2, false),
    ("Brutish Airways", 2, false), ("easyJest", 2, false), ("Jet Tu", 2, false), ("Flybee", 2, false),
    ("BTW Broadband", 2, false), ("EEE Mobile", 2, false), ("Skie TV", 2, false), ("TalkTork", 2, false),
    ("Plusnut", 2, false), ("Octopii Energy", 2, false), ("E.OFF Energy", 2, false),
    ("Shelf Petrol", 2, false), ("Bee Pee", 2, false), ("Ovoo Energy", 2, false), ("Corral Bets", 2, false),
    ("Betfrid", 2, false), ("Sky Bett", 2, false), ("Betfare", 2, false), ("Cadburry", 2, false),
    ("Heinzz Beans", 2, false), ("Warburtins", 2, false), ("Kelloq's", 2, false), ("Hovvis", 2, false),
    ("Marmight", 2, false), ("Pukka Pyes", 2, false), ("Quorrn", 2, false), ("Pretty Manger", 2, false),
    ("Pizza Expresso", 2, false), ("Subwhey", 2, false), ("Burger Kong", 2, false),
    // + region 3
    ("Royal Bonk of Scotlund", 3, false), ("Bank of Scotlund", 3, false), ("Scottish Widgets", 3, false),
    ("Standard Lyfe", 3, false), ("Aberdeen Standerd", 3, false), ("Tunnoch's Teacakes", 3, false),
    ("Baxtors Soup", 3, false), ("Highland Sprong", 3, false), ("Mackeys Ice Creem", 3, false),
    ("Innis & Gunnn", 3, false), ("BrewDug", 3, false), ("Famous Grous", 3, false),
    ("Dooar's Whisky", 3, false), ("Macallun", 3, false), ("Highland Parc Whisky", 3, false),
    ("Edinburgh Jinn", 3, false), ("ScotRale", 3, false), ("Loganairy", 3, false),
    ("Scottish Watter", 3, false), ("Scotmidd", 3, false), ("Lowthian Buzz", 3, false),
    ("Glasgow Subwae", 3, false), ("Scottish Sunn", 3, false), ("Daily Wreckord", 3, false),
    ("First Buss", 3, false), ("SSEE Energy", 3, false), ("Deep Fried Mars Chippy", 3, true),
    ("Nessie's Tea Room", 3, true), ("Hair Today Tae Morrow", 3, true), ("The Dram Shop", 3, true),
    ("Fish & Ships Chippy", 3, true), ("Haggis Neeps Cafe", 3, true), ("The Tattie Shed", 3, true),
    // + region 4
    ("Deutsche Banck", 4, false), ("Sparkassel", 4, false), ("Postbunk", 4, false), ("ING-DiBaba", 4, false),
    ("HUK-Koburg", 4, false), ("Ergoo Versicherung", 4, false), ("Debekka", 4, false),
    ("Bayerische Motorwerkel", 4, false), ("Porschee", 4, false), ("Continentel Reifen", 4, false),
    ("Botsch", 4, false), ("SAPP Software", 4, false), ("1&2 Mobil", 4, false), ("E.OHN Energie", 4, false),
    ("RWEE Strom", 4, false), ("EnBeW", 4, false), ("Euroswings", 4, false), ("Kondor Flug", 4, false),
    ("TUY Reisen", 4, false), ("Deutsche Posst", 4, false), ("DLH Kurier", 4, false),
    ("Hermess Paket", 4, false), ("Flixbüs", 4, false), ("Rewee", 4, false), ("Edecka", 4, false),
    ("Kauflandt", 4, false), ("Nettoh", 4, false), ("Pennie Markt", 4, false), ("Zalondo", 4, false),
    ("Rossmahn", 4, false), ("Obbi Baumarkt", 4, false), ("Hornbock", 4, false), ("Tschibo", 4, false),
    ("Bahlsun", 4, false), ("Dr. Ötker", 4, false), ("Ritter Spört", 4, false), ("Knorrr", 4, false),
    ("Maggy Würze", 4, false), ("Jägermeistar", 4, false), ("Bäcks Bier", 4, false), ("Erdinga", 4, false),
    ("Löwenbröu", 4, false), ("Hasseröda", 4, false), ("Fritz-Kolla", 4, false), ("Capri-Sonne", 4, false),
    ("Wiesenhoff", 4, false), ("Tipiko", 4, false), ("DAZZN", 4, false), ("Bilt Zeitung", 4, false),
    // + region 5
    ("Leclerk", 5, false), ("Aushan", 5, false), ("Intermarshé", 5, false), ("Monoprixe", 5, false),
    ("Franprice", 5, false), ("Fnaque", 5, false), ("Décathlone", 5, false), ("Leroy Marlin", 5, false),
    ("SFRR", 5, false), ("Bouiguess Télécom", 5, false), ("Fri Mobile", 5, false),
    ("Électricité de Frans", 5, false), ("Engy", 5, false), ("SNCV", 5, false),
    ("Société Généreuse", 5, false), ("Crédit Mutant", 5, false), ("Caisse d'Éponge", 5, false),
    ("La Banque Pastale", 5, false), ("MAIFF", 5, false), ("Groupamma", 5, false), ("Évvian", 5, false),
    ("Perrière", 5, false), ("Vittelle", 5, false), ("Lou Biscuits", 5, false), ("Présidant", 5, false),
    ("Lactalice", 5, false), ("Bonne Mamie", 5, false), ("Ricarde", 5, false), ("1665 Bière", 5, false),
    ("Moët & Chandonne", 5, false), ("Veuve Clic-Clac", 5, false), ("L'Oréale", 5, false),
    ("Moulinette", 5, false), ("Le Figarot", 5, false), ("L'Équipée", 5, false), ("PMV Turf", 5, false),
    ("Winamaxx", 5, false), ("Française des Joues", 5, false), ("Leboncoing", 5, false),
    ("BlaBlaCarte", 5, false), ("MacDonut", 5, false), ("Quik Burger", 5, false),
    ("Buffalo Grille", 5, false), ("Boulangerie Croque-Moi", 5, true), ("Tarte à la Crème Café", 5, true),
    ("Fromagerie Camembère", 5, true), ("Bistro Le Pinard", 5, true), ("Garage Roule-Ma-Poule", 5, true),
    ("Plomberie Tuyau Tuyau", 5, true),
    // + region 6
    ("Caixabonk", 6, false), ("Sabadel", 6, false), ("Bankinterr", 6, false), ("Mapfree", 6, false),
    ("Telefonika", 6, false), ("Yoygo", 6, false), ("Endessa", 6, false), ("Naturgi", 6, false),
    ("Zepsa", 6, false), ("Seet", 6, false), ("Kupra", 6, false), ("Estrella Galizia", 6, false),
    ("Cruzcampa", 6, false), ("San Migueel", 6, false), ("Alhambrah", 6, false), ("Moritzz", 6, false),
    ("Freixenut", 6, false), ("Eroskii", 6, false), ("Alcampa", 6, false), ("Zarra", 6, false),
    ("Mongo", 6, false), ("Inditecs", 6, false), ("Desigoal", 6, false), ("Vuelling", 6, false),
    ("Air Europea", 6, false), ("Renfa", 6, false), ("Marka", 6, false), ("El Paiz", 6, false),
    ("Telepizzaa", 6, false), ("Campofrito", 6, false), ("Chupa Chaps", 6, false), ("Pescanueva", 6, false),
    ("Gallina Blanka", 6, false), ("Cola Cow", 6, false), ("Fnack", 6, false), ("Accionna", 6, false),
    ("Abengoah", 6, false), ("Sportiumm", 6, false), ("Luckya", 6, false), ("Kirolbett", 6, false),
    ("Telecinko", 6, false), ("Openbonk", 6, false), ("Bankya", 6, false), ("Ibercaha", 6, false),
    ("Pegasso", 6, false), ("Bar Manolo", 6, true), ("Churreria Los Pillos", 6, true),
    ("Peluqueria Pelo Loco", 6, true), ("Fontaneria Gotera", 6, true), ("Panaderia Pan Con Todo", 6, true),
    // + region 7
    ("Caixa Geril", 7, false), ("Novo Bonco", 7, false), ("Fidelidada", 7, false), ("Meow", 7, false),
    ("Noss", 7, false), ("Edipe", 7, false), ("Licor Beirau", 7, false), ("Sandemon", 7, false),
    ("Mateus Roze", 7, false), ("Compall", 7, false), ("Continenta", 7, false), ("Pingo Doze", 7, false),
    ("Wortem", 7, false), ("Sata Azorez", 7, false), ("CP Combois", 7, false), ("CTT Correius", 7, false),
    ("Jornal Recorde", 7, false), ("A Bolla", 7, false), ("Sumoll", 7, false), ("Triumfo", 7, false),
    ("Conservas Ramires", 7, false), ("Placarde", 7, false), ("Solverda", 7, false),
    ("Estoril Sul", 7, false), ("Toyota Caetona", 7, false), ("Vista Alegra", 7, false), ("Sonay", 7, false),
    ("Pastelaria Nata Feliz", 7, true), ("Tasca do Ze", 7, true), ("Cabeleireiro Cabelo Bom", 7, true),
    ("Talho Bife Bom", 7, true), ("Canalizador Cano Rei", 7, true), ("Padaria Pao Quente", 7, true),
    // + region 8
    ("Lamborghinny", 8, false), ("Masarati", 8, false), ("Alfa Romeow", 8, false), ("Lanchia", 8, false),
    ("Ducatto", 8, false), ("Piaggeo", 8, false), ("Iveko", 8, false), ("Enhel", 8, false),
    ("Telecom Italya", 8, false), ("Wind Tri", 8, false), ("Illiad", 8, false), ("Fastwebb", 8, false),
    ("Poste Italiano", 8, false), ("Trenitalya", 8, false), ("Italho", 8, false), ("Ita Airwaiz", 8, false),
    ("Mediaschmet", 8, false), ("Gazzetta dello Sporc", 8, false), ("Corriere della Serra", 8, false),
    ("Menabrega", 8, false), ("Nastro Azzurri", 8, false), ("Aperoll", 8, false), ("Camperi", 8, false),
    ("Martinni", 8, false), ("San Pelligreeno", 8, false), ("De Checco", 8, false), ("Buitony", 8, false),
    ("Nutelly", 8, false), ("Ferrerro", 8, false), ("Mulino Blanco", 8, false), ("Granarollo", 8, false),
    ("Galbanni", 8, false), ("Baulli", 8, false), ("Essellunga", 8, false), ("Conadd", 8, false),
    ("Eatally", 8, false), ("Unieuroo", 8, false), ("MediaWorlt", 8, false), ("Generalli", 8, false),
    ("Mediolanom", 8, false), ("Mediobanka", 8, false), ("Unipoll", 8, false), ("Sizal", 8, false),
    ("Lottomatika", 8, false), ("Eurobett", 8, false), ("Goldbett", 8, false), ("Trattoria Da Gino", 8, true),
    ("Pizzeria Da Luigi", 8, true), ("Parrucchiere Da Tina", 8, true),
    // + region 9
    ("Telya", 9, false), ("Skansca", 9, false), ("Circle Kay", 9, false), ("Maxx Burger", 9, false),
    ("Orklu", 9, false), ("Scandik Hotels", 9, false), ("SEP Bank", 9, false), ("Clas Ohlsun", 9, false),
    ("Jysq", 9, false), ("Elkjøb", 9, false), ("Legoo", 9, false), ("H&N Fashion", 9, false),
    ("Oatlee", 9, false), ("Lindeks", 9, false), ("Stockmaan", 9, false), ("Konee Lifts", 9, false),
    ("DFDZ Ferries", 9, false), ("Pasten Mail", 9, false), ("Hygge Hair Studio", 9, true),
    ("Fika Fabriken", 9, true), ("Smørrebrød Smart", 9, true), ("Köttbullar Kiosk", 9, true),
    // + region 10
    ("Auchon", 10, false), ("Billo Markt", 10, false), ("McDonold's", 10, false), ("Pizza Hutt", 10, false),
    ("Zlaty Bazzant", 10, false), ("Sparr", 10, false), ("Metrro Cash", 10, false),
    ("Western Onion", 10, false), ("Jakobz Kaffee", 10, false), ("Seet Auto", 10, false),
    ("Bar Pod Mostem", 10, true), ("Kiosk Pod Lipou", 10, true), ("Autoservis Dobry", 10, true),
    ("Salon Krasa", 10, true),
    // + region 11
    ("Sokk Market", 11, false), ("A1O1 Market", 11, false), ("Akbonk", 11, false), ("Yapi Kredy", 11, false),
    ("Ziraat Bonkasi", 11, false), ("Vakifbonk", 11, false), ("Denizbunk", 11, false),
    ("Turk Telekomm", 11, false), ("Vestell", 11, false), ("Ford Otosun", 11, false), ("Tofass", 11, false),
    ("Pinnar Sut", 11, false), ("Ettie Biscuits", 11, false), ("Opett", 11, false),
    ("Petrol Ofsi", 11, false), ("Bellonna", 11, false), ("Getyr", 11, false), ("Trendyolo", 11, false),
    ("Hepsiburrada", 11, false), ("LC Waikikki", 11, false), ("Nesinee", 11, false), ("Iddia Bet", 11, false),
    ("Anadolu Jett", 11, false), ("Cola Turkka", 11, false), ("Doner Dunyasi", 11, true),
    ("Baklava Bros", 11, true), ("Pide Pazari", 11, true), ("Berber Makas Makas", 11, true),
    ("Oto Servis Usta Usta", 11, true), ("Cay Bahcesi Cayko", 11, true), ("Kasap Et Et", 11, true),
    // + region 12
    ("Piraeus Bonk", 12, false), ("Eurobonk", 12, false), ("Bonk of Cyprus", 12, false),
    ("Hellenik Bank", 12, false), ("Wynd Hellas", 12, false), ("Olympik Air", 12, false),
    ("Skye Express", 12, false), ("Fiks Hellas", 12, false), ("Hellenik Petrol", 12, false),
    ("Motor Oyl", 12, false), ("Publik", 12, false), ("Kotsovolus", 12, false), ("Sklavenitiss", 12, false),
    ("AB Vasilopita", 12, false), ("Masoutiss", 12, false), ("Fagee", 12, false),
    ("Cyprus Airwaze", 12, false), ("Sita Telecom", 12, false), ("Primetell", 12, false),
    ("Alphamegga", 12, false), ("KEOO", 12, false), ("Papadopoulus Biscuits", 12, false),
    ("Gyro Scope", 12, true), ("Feta Accompli", 12, true), ("Souvlaki Express", 12, true),
    ("Zorbas Autoservice", 12, true), ("Baklava Boulevard", 12, true), ("Ouzo Cafe Oops", 12, true),
    // + region 13
    ("Mercado Libra", 13, false), ("Falabela", 13, false), ("Cencosoud", 13, false),
    ("Copa Airlinez", 13, false), ("Azull Linhas", 13, false), ("Nubonk", 13, false), ("Tigoo", 13, false),
    ("Tym Brasil", 13, false), ("Fernet Branka", 13, false), ("Club Colombya", 13, false),
    ("Rappy", 13, false), ("Sodimak", 13, false), ("Lojas Americanass", 13, false), ("Bar do Zeca", 13, true),
    ("Panaderia Don Pepe", 13, true), ("Taller Mecanico Chuy", 13, true),
    // + region 14
    ("Costko", 14, false), ("Home Depott", 14, false), ("Southwust Airlines", 14, false),
    ("Air Kanada", 14, false), ("T-Mobyle", 14, false), ("Starbux", 14, false), ("Dunkin Donutz", 14, false),
    ("DraftKingz", 14, false), ("FanDuell", 14, false), ("Exon Mobyl", 14, false), ("Chipotlay", 14, false),
    ("Maple Syrup Shack", 14, true), ("Bubba's BBQ Shack", 14, true), ("Rusty's Garage", 14, true),
    // + region 15
    ("Pokari Sweat", 15, false), ("Mooji", 15, false), ("Dyso", 15, false), ("Hondo Motors", 15, false),
    ("Suzooki", 15, false), ("Shoppee", 15, false), ("Lazadda", 15, false), ("Agodda", 15, false),
    ("Noodle Bar Number One", 15, true), ("Sakura Bakery", 15, true), ("Lotus Garage", 15, true),
    // + region 16
    ("Smithwiks", 16, false), ("Beemish", 16, false), ("AIV Bank", 16, false), ("Permanent TSP", 16, false),
    ("Ulstar Bank", 16, false), ("Eyr Telecom", 16, false), ("Ryanhair", 16, false), ("Flogass", 16, false),
    ("Electric Irland", 16, false), ("SuperVallu", 16, false), ("Dunnes Stoors", 16, false),
    ("Pennys Primack", 16, false), ("Barrys Tee", 16, false), ("Avonmoor", 16, false),
    ("Irish Timez", 16, false), ("Boylesportz", 16, false), ("Irish Rale", 16, false),
    ("Bus Erin", 16, false), ("Supermacks", 16, false), ("Apachy Pizza", 16, false),
    ("Magnerz Cider", 16, false), ("The Cod Father", 16, true), ("Curl Up & Dye", 16, true),
    ("Pipe Dreams Plumbing", 16, true), ("The Legless Lamb", 16, true), ("Spud Muffin Cafe", 16, true),
    ("Hair Today Salon", 16, true), ("Tullamore Dewy", 16, false),
    // + region 17
    ("MultiChoyce", 17, false), ("DSTeeV", 17, false), ("Unilevel", 17, false), ("Omoo Wash", 17, false),
    ("Batta Shoes", 17, false), ("Tecknow Phones", 17, false), ("Itell", 17, false), ("Africel", 17, false),
    ("Chicken Lickin", 17, false), ("Steerz Burgers", 17, false), ("Debonairz Pizza", 17, false),
    ("Wimpee", 17, false), ("Rwandayer", 17, false), ("Mama's Chapati Stand", 17, true),
    ("Mzee's Barbershop", 17, true), ("Kente Tailors", 17, true),
    // + region 18
    ("Länsförsäkrar", 18, false), ("Folksamm", 18, false), ("Wyllys", 18, false),
    ("Systembollaget", 18, false), ("Tele Tu", 18, false), ("Komvik", 18, false), ("Preemm", 18, false),
    ("OKQ9", 18, false), ("Kappahll", 18, false), ("Åhlénz", 18, false), ("Elgigantan", 18, false),
    ("Biltemma", 18, false), ("Svenska Spill", 18, false), ("Pripz", 18, false), ("Spendrupps", 18, false),
    ("Kalles Kavier", 18, false), ("Marabu Choklad", 18, false), ("Gevalja", 18, false),
    ("Aftonbladdet", 18, false), ("Pizzeria Kebab Palatset", 18, true), ("Frisör Klipp & Klart", 18, true),
    ("Bilverkstan Skruvat", 18, true), ("Korvkiosken Senap", 18, true), ("Blomsterhandeln Rosen", 18, true),
    // + region 19
    ("Remma 1000", 19, false), ("Kuop", 19, false), ("Meni", 19, false), ("Bunnpriss", 19, false),
    ("Vinmonopolett", 19, false), ("Tinne", 19, false), ("Stabburett", 19, false), ("Nidarr", 19, false),
    ("Hanza Borg", 19, false), ("DNP Bank", 19, false), ("Sparebank Ein", 19, false),
    ("Gjensidigge", 19, false), ("Storebrann", 19, false), ("Norsk Tippin", 19, false), ("Yaara", 19, false),
    ("Statkrafft", 19, false), ("Widerøy", 19, false), ("Flytoge", 19, false), ("Komplet Data", 19, false),
    ("Frisør Klipp Inn", 19, true), ("Rørlegger Rørt", 19, true), ("Bakeriet Bollemor", 19, true),
    ("Fiskeboden Fersk Fangst", 19, true), ("Verksted Bolt & Mutter", 19, true),
    // + region 20
    ("Føtteks", 20, false), ("Bilkaa", 20, false), ("Kvickli", 20, false), ("Nykredyt", 20, false),
    ("Telmoor", 20, false), ("Youzee", 20, false), ("Norliss", 20, false), ("Ørstedd", 20, false),
    ("Vestaz", 20, false), ("Bang & Olufson", 20, false), ("Ekko Sko", 20, false), ("Matass", 20, false),
    ("Joe & the Joose", 20, false), ("Royal Unibrow", 20, false), ("Lurpack", 20, false),
    ("Danish Clown", 20, false), ("Faxe Condi", 20, false), ("DSP Tog", 20, false),
    ("Frisør Hår & Nu", 20, true), ("Autoværksted Skruen", 20, true), ("Cykelsmed Kæde & Co", 20, true),
    ("Bageren Brød & Brus", 20, true), ("Hygge Hjørnet Café", 20, true),
    // + region 21
    ("K-Markett", 21, false), ("Prismaa", 21, false), ("OP Bonk", 21, false), ("Aktiaa", 21, false),
    ("Sampoo", 21, false), ("Nestee", 21, false), ("Teboyl", 21, false), ("DNO Mobiili", 21, false),
    ("Postii", 21, false), ("Veikkaas", 21, false), ("Lapin Kulda", 21, false), ("Sandelz", 21, false),
    ("Olvii", 21, false), ("Atriaa", 21, false), ("Paulik", 21, false), ("Fiskarz", 21, false),
    ("Tokmanny", 21, false), ("Hesburgerr", 21, false), ("Parturi Leikkaa & Kiitos", 21, true),
    ("Autokorjaamo Ruuvi", 21, true), ("Leipomo Pullapoika", 21, true), ("Kioski Makkara Max", 21, true),
    ("Putkiremontti Vuoto", 21, true),
    // + region 22
    ("Bonuss", 22, false), ("Kronann", 22, false), ("Hagkaupp", 22, false), ("Samkaupp", 22, false),
    ("Islandsbonki", 22, false), ("Arien Banki", 22, false), ("Simminn", 22, false), ("Novaa", 22, false),
    ("Pley Air", 22, false), ("Olliss", 22, false), ("Orkann", 22, false), ("Marell", 22, false),
    ("Samherjii", 22, false), ("Eimskipp", 22, false), ("Kjörais", 22, false), ("Nói Síríuss", 22, false),
    ("Gulll", 22, false), ("Bakkafrosst", 22, false), ("Smyril Lyne", 22, false),
    ("Pylsuvagn Pylsa Plús", 22, true), ("Fiskbúðin Fersk", 22, true), ("Bakarí Brauð & Bolla", 22, true),
    ("Hárgreiðsla Klipp Inn", 22, true), ("Bílaverkstæði Skrúfa", 22, true),
    // + region 23
    ("Tinkaff Bank", 23, false), ("Beelain", 23, false), ("Rostelekom", 23, false),
    ("Magnet Market", 23, false), ("Pyaterochkka", 23, false), ("Dixxy", 23, false), ("Lentta", 23, false),
    ("S77 Airlines", 23, false), ("Pobedda Air", 23, false), ("Wildberrys", 23, false), ("Avitto", 23, false),
    ("Ozzon", 23, false), ("Ladda", 23, false), ("Kamass Trucks", 23, false), ("Zhigulevsky Pivo", 23, false),
    ("Stolychnaya", 23, false), ("Tatneff", 23, false), ("Belarusbonk", 23, false),
    ("MAZZ Trucks", 23, false), ("Santa Bremer", 23, false), ("Blini Maslenitsa", 23, true),
    ("Banya Zhar", 23, true), ("Chaynaya Lozhka", 23, true), ("Shashlyk Kavkaz", 23, true),
    // + region 24
    ("Monobonk", 24, false), ("Oshchadbonk", 24, false), ("Lifesell", 24, false), ("Silpoo", 24, false),
    ("ATD Market", 24, false), ("Epicentro K", 24, false), ("Rozetkka", 24, false), ("Foxtrut", 24, false),
    ("Ukrain Intl Air", 24, false), ("Naftogaaz", 24, false), ("DTEQ", 24, false), ("Chumack", 24, false),
    ("Hortitsa Vodka", 24, false), ("Lvivsky", 24, false), ("Chernihivsky", 24, false),
    ("Slavootych", 24, false), ("Ukrzaliznytsya", 24, false), ("Ukrpostha", 24, false),
    ("Varenyky Hata", 24, true), ("Kavarnya Lvivska", 24, true), ("Avtomaister Petro", 24, true),
    ("Pekarnia Kovalenko", 24, true), ("Salon Kvitka", 24, true), ("Comphy", 24, false),
    // + region 25
    ("mBonk", 25, false), ("Pekaoo", 25, false), ("Plej", 25, false), ("Polsatt", 25, false),
    ("LOTT Airlines", 25, false), ("Zabkaa", 25, false), ("Rosman Drogerie", 25, false),
    ("Media Expart", 25, false), ("Reserwed", 25, false), ("PGNiK", 25, false), ("Taurone", 25, false),
    ("Zubbr", 25, false), ("Warkka", 25, false), ("Okocimm", 25, false), ("Wendel Czekolada", 25, false),
    ("Krakuss Szynka", 25, false), ("Winiari", 25, false), ("Mlekovitta", 25, false),
    ("Soloris Bus", 25, false), ("PKB Intercity", 25, false), ("Bar Mleczny Kogutek", 25, true),
    ("Pierogarnia Babcia", 25, true), ("Fryzjer Ewa", 25, true), ("Mechanik Staszek", 25, true),
    // + region 26
    ("Komercni Bonka", 26, false), ("CSOP Banka", 26, false), ("Oh2 Czech", 26, false),
    ("Globuss", 26, false), ("Rohlikk", 26, false), ("Alzza", 26, false), ("Datarrt", 26, false),
    ("Hamee", 26, false), ("Madetta", 26, false), ("Radegust", 26, false), ("Gambrinuss", 26, false),
    ("Krusovize", 26, false), ("Matoni Water", 26, false), ("Beherovka", 26, false),
    ("Tatra Trukk", 26, false), ("Slovenska Sporitelka", 26, false), ("VUV Banka", 26, false),
    ("Slovenske Elektrarnee", 26, false), ("Czech Airlins", 26, false), ("Ceske Drhy", 26, false),
    ("Hospoda U Medveda", 26, true), ("Pekarstvi Svoboda", 26, true), ("Kadernictvi Hanka", 26, true),
    ("Trdelnik Praha", 26, true),
    // + region 27
    ("Magyar Telekon", 27, false), ("Yetell", 27, false), ("K&K Bank", 27, false), ("MVH Bank", 27, false),
    ("Granit Bonk", 27, false), ("Budapesht Bank", 27, false), ("CBE Aruhaz", 27, false),
    ("Cop Aruhaz", 27, false), ("Tungsrum", 27, false), ("Unicrum", 27, false), ("Picky Szalami", 27, false),
    ("Sopronni", 27, false), ("Borsodii", 27, false), ("Szentkiralyy", 27, false), ("MAW Vonat", 27, false),
    ("Malef Air", 27, false), ("Tippmax", 27, false), ("Rabaa Trucks", 27, false),
    ("Helll Energy", 27, false), ("Gyulay Kolbasz", 27, false), ("Lacikonyha Bela", 27, true),
    ("Langos Buda", 27, true), ("Fodrasz Erzsi", 27, true), ("Autoszerelo Pista", 27, true),
    // + region 28
    ("BRT Banca", 28, false), ("Digii", 28, false), ("Dedemann", 28, false), ("Mega Imagine", 28, false),
    ("Profy", 28, false), ("Korra", 28, false), ("eMeg", 28, false), ("Altexx", 28, false),
    ("Flankoo", 28, false), ("Ciucash", 28, false), ("Bucegy", 28, false), ("Borsek Water", 28, false),
    ("Napolakt", 28, false), ("Taromm Air", 28, false), ("Blue Ayr", 28, false), ("CFA Trenuri", 28, false),
    ("Romgazz", 28, false), ("Hidroelectrika", 28, false), ("Moldtelekom", 28, false),
    ("Purcary Vin", 28, false), ("Linela Market", 28, false), ("Covrigarie Maria", 28, true),
    ("Vulcanizare Gigi", 28, true), ("Frizerie Ionel", 28, true),
    // + region 29
    ("Shumenzko", 29, false), ("Pirinzko", 29, false), ("Astikaa", 29, false), ("Yettle", 29, false),
    ("Fibonk", 29, false), ("Bulstrod", 29, false), ("Bilya", 29, false), ("Fantastiko", 29, false),
    ("Technomarkit", 29, false), ("Technopollis", 29, false), ("Bulgartabak", 29, false),
    ("Wynbet", 29, false), ("bTW", 29, false), ("Neftohym", 29, false), ("Ekko Petrol", 29, false),
    ("EWN Energo", 29, false), ("Sofiyska Vodda", 29, false), ("Frizyor Penka", 29, true),
    ("Mehana Bay Ganyo", 29, true), ("Shopska Kafene", 29, true), ("Servis Gosho", 29, true),
    // + region 30
    ("Velebitzko", 30, false), ("Unyon Pivo", 30, false), ("Zlatorrog", 30, false),
    ("Hrvatski Telekum", 30, false), ("Telemachh", 30, false), ("Telekom Slovenya", 30, false),
    ("BH Telekomm", 30, false), ("PBZZ", 30, false), ("Addikko Bank", 30, false), ("Konzoom", 30, false),
    ("Studenak", 30, false), ("Plodinne", 30, false), ("HEPP Struja", 30, false), ("Petrolj", 30, false),
    ("Croatia Airlinez", 30, false), ("Adriya Airways", 30, false), ("Vegetta", 30, false),
    ("Cedevitta", 30, false), ("Kockta", 30, false), ("SuperSportt", 30, false), ("Pekara Stipe", 30, true),
    ("Cevapi Kod Mate", 30, true), ("Vulkanizer Ivo", 30, true), ("Gostionica Marica", 30, true),
    // + region 31
    ("Lavv Pivo", 31, false), ("Birra Tiranna", 31, false), ("Birra Korcha", 31, false),
    ("Birra Peje", 31, false), ("Niksitsko", 31, false), ("Maxbett", 31, false), ("Sokerbet", 31, false),
    ("Air Serbya", 31, false), ("Air Montenegrro", 31, false), ("Komercijalna Bonk", 31, false),
    ("Raifaizen Tirana", 31, false), ("Stopanska Bonka", 31, false), ("Bamby Keks", 31, false),
    ("Knyaz Milosh Water", 31, false), ("Vindiya", 31, false), ("Vitaminkaa", 31, false),
    ("Bankers Petroll", 31, false), ("IPKOO", 31, false), ("Makedonski Telekum", 31, false),
    ("Crnogorski Telekomm", 31, false), ("Kafana Kod Cike", 31, true), ("Burek Shop Mujo", 31, true),
    ("Vulkanizer Mirko", 31, true), ("Kafe Bar Zana", 31, true),
    // + region 32
    ("Svyturyss", 32, false), ("Kalnapillis", 32, false), ("Cezu Alus", 32, false), ("A. Le Cog", 32, false),
    ("Bitte Mobile", 32, false), ("Lattelekomm", 32, false), ("LNT Mobile", 32, false),
    ("Luminorr", 32, false), ("Citadelle Banka", 32, false), ("Rimmi", 32, false), ("Ikki Market", 32, false),
    ("Selverr", 32, false), ("Orlin Lietuva", 32, false), ("Cirkle K", 32, false), ("Optibett", 32, false),
    ("Laimma", 32, false), ("Kalevv", 32, false), ("Eesti Energya", 32, false), ("Latvenergoo", 32, false),
    ("Kafejnica Janis", 32, true), ("Kepykla Jonas", 32, true), ("Autoserviss Mati", 32, true),
    // + region 33
    ("Halik Bank", 33, false), ("Jusan Bonk", 33, false), ("Beeleen", 33, false), ("Kcelll", 33, false),
    ("Magnumm", 33, false), ("KazMunayGaz", 33, false), ("Uzbekistan Airwayz", 33, false),
    ("Ucelll", 33, false), ("Magtee", 33, false), ("Silknit", 33, false), ("TBK Bank", 33, false),
    ("Bank of Georgya", 33, false), ("Natakhtary", 33, false), ("Kazbegy", 33, false), ("Wissoll", 33, false),
    ("Teem Telecom", 33, false), ("Ameriabonk", 33, false), ("Kilikya", 33, false), ("Bakcel", 33, false),
    ("Azal Airlinez", 33, false), ("Kapital Bonk", 33, false), ("Plov Center Aziz", 33, true),
    ("Khinkali Gio", 33, true), ("Shashlyk Bar Rustam", 33, true),
    // + region 34
    ("Billaa", 34, false), ("Hofar", 34, false), ("Bank Austrlia", 34, false), ("Bawog", 34, false),
    ("Uniqua", 34, false), ("A2 Telekom", 34, false), ("Magenda", 34, false), ("Verbunt", 34, false),
    ("ÖBBB Bahn", 34, false), ("Almdudla", 34, false), ("Zipfa", 34, false), ("Schlumbarger", 34, false),
    ("KTN Motorrad", 34, false), ("Kronen Zeitong", 34, false), ("Willhabn", 34, false), ("Bippa", 34, false),
    ("win3day", 34, false), ("XXXLutzz", 34, false), ("Café Melange", 34, true),
    ("Beisl Zum Schnitzl", 34, true), ("Heuriger Zum Zechen", 34, true), ("Fiaker Express", 34, true),
    ("Bäcker Semmelkönig", 34, true),
    // + region 35
    ("Migross", 35, false), ("Koop", 35, false), ("Dennar", 35, false), ("Sunrize", 35, false),
    ("Saltz", 35, false), ("Zürcher Kantonalbonk", 35, false), ("PostFinanz", 35, false),
    ("Swiss Lyfe", 35, false), ("Zurick Versicherung", 35, false), ("Edelweisz Air", 35, false),
    ("SBP Bahn", 35, false), ("Ricolla", 35, false), ("Toblerune", 35, false), ("Rivela", 35, false),
    ("Victorinoks", 35, false), ("Logitek", 35, false), ("Novartiss", 35, false),
    ("Kardinal Bier", 35, false), ("Swatsch", 35, false), ("Beizli Zur Kuh", 35, true),
    ("Bäckerei Gipfeli", 35, true), ("Uhrmacher Tick-Tack", 35, true), ("Garage Töfflibueb", 35, true),
    ("Schoggi Lädeli", 35, true),
    // + region 36
    ("Halen Mon Salt", 36, false), ("Cadwallop Ice Cream", 36, false), ("Welsh Lamm Foods", 36, false),
    ("Gower Fizz", 36, false), ("Felinfoil Ale", 36, false), ("Rymney Brew", 36, false),
    ("Pendaryn Whisky", 36, false), ("Ty Nunt Water", 36, false), ("Brecon Carrag Water", 36, false),
    ("Snowdun Spring", 36, false), ("Transport for Whales", 36, false), ("Seltic Manor", 36, false),
    ("S4Sea TV", 36, false), ("Cardiff Airpot", 36, false), ("Cymru Coaches", 36, false),
    ("Dragon Energee", 36, false), ("Hafod Fuels", 36, false), ("Gwalia Bonk", 36, false),
    ("Valley Vauxhill", 36, false), ("Dai Hard Plumbing", 36, true), ("The Leek & Lamb Pub", 36, true),
    ("Cwtch Cafe", 36, true), ("Rhyl Good Garage", 36, true), ("Bara Brith Bakery", 36, true),
    // + region 37
    ("Moy Perk", 37, false), ("Linwoodz Flax", 37, false), ("Mash Directt", 37, false),
    ("Tobermoor Bricks", 37, false), ("Transklink", 37, false), ("Randocks Labs", 37, false),
    ("Wrightbuss", 37, false), ("Harland & Wolfe", 37, false), ("Belfast Sity Airport", 37, false),
    ("Sparr Shop", 37, false), ("Sentra Shop", 37, false), ("Firmus Energee", 37, false),
    ("Airtricitty", 37, false), ("Armagh Sider", 37, false), ("Hilden Brewry", 37, false),
    ("Chippy Wan Kenobi", 37, true), ("Craic Cafe", 37, true), ("The Wee Bakery", 37, true),
    ("Fry Me to the Moon", 37, true), ("The Ulster Fry Cafe", 37, true),
    // + region 38
    ("Embraar", 38, false), ("Natuka", 38, false), ("Boticaro", 38, false), ("Casas Bahiya", 38, false),
    ("Pão de Açucor", 38, false), ("Nubanque", 38, false), ("Santandeer Brasil", 38, false),
    ("Valee Mineração", 38, false), ("Globbo TV", 38, false), ("Bohemmia", 38, false), ("Sadiah", 38, false),
    ("Perdigon", 38, false), ("Lojas Rennar", 38, false), ("Bobz Burguer", 38, false),
    ("Cacau Shaw", 38, false), ("Itaipavva", 38, false), ("Boteco do Zé", 38, true),
    ("Borracharia do Beto", 38, true), ("Salão da Tereza", 38, true), ("Pastelaria do Chico", 38, true),
    // + region 39
    ("Banco Galisia", 39, false), ("Telecomm Argentina", 39, false), ("Arkor", 39, false),
    ("La Serenísimo", 39, false), ("Isenbek", 39, false), ("Fredo Helados", 39, false),
    ("Despegarr", 39, false), ("Naranja Equis", 39, false), ("Pampa Enerjía", 39, false),
    ("Antell", 39, false), ("Patrizia", 39, false), ("Tienda Inglesia", 39, false),
    ("Banco Republika", 39, false), ("Ankap", 39, false), ("Sankor", 39, false), ("Mostazza", 39, false),
    ("Pumper Nick", 39, false), ("Cotto Super", 39, false), ("Almacén Don Pepe", 39, true),
    ("Panadería La Facturita", 39, true), ("Gomería El Rulo", 39, true), ("Kiosco El Alfajor", 39, true),
    // + region 40
    ("Kopec", 40, false), ("Banco del Chilli", 40, false), ("CCV Cervezas", 40, false), ("Lyder", 40, false),
    ("Ekzito", 40, false), ("Postobom", 40, false), ("Bakkus", 40, false), ("Interbonk", 40, false),
    ("BCQ Banco", 40, false), ("Gloriah", 40, false), ("Pazeña", 40, false), ("Kopa Air", 40, false),
    ("Skay Airline", 40, false), ("Arauko", 40, false), ("Banco Pichincho", 40, false),
    ("Pollería Don Lucho", 40, true), ("Arepera La Reina", 40, true), ("Taller Mecánico Quispe", 40, true),
    ("Cevichería El Pulpo", 40, true), ("Peluquería Mechones", 40, true),
    // + region 41
    ("Amazoom", 41, false), ("Best Bye", 41, false), ("Tezla", 41, false), ("Exxan", 41, false),
    ("Chace Bank", 41, false), ("Wells Fargone", 41, false), ("Comcrast", 41, false),
    ("Southwet Air", 41, false), ("Canadian Tier", 41, false), ("Loblaus", 41, false),
    ("Air Canuck", 41, false), ("Scotiabonk", 41, false), ("Netflicks", 41, false), ("FedEks", 41, false),
    ("Bait & Switch Tackle", 41, true), ("Pete's Pretzel Stand", 41, true), ("Lucky's Laundromat", 41, true),
    ("Moose Lodge Garage", 41, true),
    // + region 42
    ("Cemeks", 42, false), ("Televiza", 42, false), ("Bancomar", 42, false), ("Koppel", 42, false),
    ("Liverpul", 42, false), ("Soriyana", 42, false), ("Telmax", 42, false), ("Aeromer", 42, false),
    ("Volarys", 42, false), ("Grumma", 42, false), ("Sabritaz", 42, false), ("Jarritoz", 42, false),
    ("Banamax", 42, false), ("Elektrah", 42, false), ("Chedrahui", 42, false), ("Digisell", 42, false),
    ("Presidenta", 42, false), ("Tropigaz", 42, false), ("Pollo Kampero", 42, false),
    ("Taquería El Gordo", 42, true), ("Tlapalería Don Chuy", 42, true), ("Vulcanizadora Pancho", 42, true),
    ("Peluquería La Catrina", 42, true), ("Tamales Doña Mary", 42, true),
    // + region 43
    ("Hondo", 43, false), ("Mazdah", 43, false), ("Subaro", 43, false), ("Nintenbo", 43, false),
    ("Konamy", 43, false), ("Bandai Namko", 43, false), ("Yamahaha", 43, false), ("Casioh", 43, false),
    ("Shiseidoh", 43, false), ("Seven-Elefen", 43, false), ("Japan Airlinez", 43, false),
    ("SoftBonk", 43, false), ("Dokomo", 43, false), ("Mizuhoo", 43, false), ("Kikkomon", 43, false),
    ("Yakoolt", 43, false), ("Daikon Aircon", 43, false), ("Bridgestoon", 43, false), ("Epsun", 43, false),
    ("Takoyaki Tanuki", 43, true), ("Mochi Mochi Bakery", 43, true), ("Izakaya Hachi", 43, true),
    ("Garage Nakamura", 43, true), ("Soba Soba Shop", 43, true),
    // + region 44
    ("Kakaoo Talk", 44, false), ("Navver", 44, false), ("Coopang", 44, false), ("Pozco", 44, false),
    ("Hanwhoa", 44, false), ("Shinhahn", 44, false), ("Kookmen", 44, false), ("Wooree Bank", 44, false),
    ("Asianna", 44, false), ("Nongshimm", 44, false), ("Ottogee", 44, false), ("E-Mort", 44, false),
    ("CV Mart", 44, false), ("Parris Baguette", 44, false), ("Baeman", 44, false), ("SK Hynyx", 44, false),
    ("Doosun", 44, false), ("Olive Yung", 44, false), ("Haite Beer", 44, false),
    ("Kimchi Kimchi Kitchen", 44, true), ("Soju Soju Pocha", 44, true), ("Garage Kim Auto", 44, true),
    ("Oppa's Barber Shop", 44, true), ("Tteok Tteok Bakery", 44, true),
    // + region 45
    ("Baydoo", 45, false), ("Bytedants", 45, false), ("Lenovoo", 45, false), ("Chyna Mobyl", 45, false),
    ("Chyna Unicorn", 45, false), ("Sinopek", 45, false), ("Petro Chynah", 45, false),
    ("Ping Anne", 45, false), ("ICBS Bank", 45, false), ("Cathay Pacifist", 45, false),
    ("Snowy Bier", 45, false), ("BYDD Motors", 45, false), ("Jeely Cars", 45, false),
    ("Oppoo Phones", 45, false), ("Meituun", 45, false), ("Taobow", 45, false),
    ("Haidee Lao Hotpot", 45, false), ("Mixxue Ice Cream", 45, false), ("Hang Sang Bank", 45, false),
    ("Wong's Dim Sum Hut", 45, true), ("Lucky Wok Takeaway", 45, true), ("Mr Chan's Noodle Cart", 45, true),
    ("Auntie Mei Tea Shop", 45, true),
    // + region 46
    ("Colez", 46, false), ("Bunnins", 46, false), ("Optuss", 46, false), ("Vegemyte", 46, false),
    ("Tim Tamm", 46, false), ("Four Ex Gold", 46, false), ("Vic Bittah", 46, false), ("Westpak", 46, false),
    ("ANZed", 46, false), ("Jetstarr", 46, false), ("Vurgin Australia", 46, false),
    ("Fontera Milk", 46, false), ("Sparkk NZ", 46, false), ("Kiwi Bonk", 46, false), ("Ampoll", 46, false),
    ("Holdin Cars", 46, false), ("Hungry Jak's", 46, false), ("Arnots Bikkies", 46, false),
    ("Sheila's Pie Cart", 46, true), ("Wombat Plumbing", 46, true), ("Chippy Kiwi", 46, true),
    ("Roo Bar Cafe", 46, true), ("Repko Autos", 46, false),
    // + region 47
    ("Etihadd Airways", 47, false), ("Flydubye", 47, false), ("Zaine Telecom", 47, false),
    ("Dooh Telecom", 47, false), ("Mobbily", 47, false), ("Emirates NBDee", 47, false), ("ADNOK", 47, false),
    ("Loolu Hypermarket", 47, false), ("Talabatt", 47, false), ("Jarirr Books", 47, false),
    ("QNBee Bank", 47, false), ("Mashrek Bank", 47, false), ("Kuwait Airwaze", 47, false),
    ("Golf Air", 47, false), ("Middle East Airlinez", 47, false), ("Snappy Taxi", 47, false),
    ("Digikalla", 47, false), ("Carreem Rides", 47, false), ("Dubai Duty Fee", 47, false),
    ("Abu Hassan's Falafel", 47, true), ("Dates & Dreams", 47, true), ("Souk Spice Corner", 47, true),
    ("Habibi Auto Repair", 47, true), ("Desert Rose Bakery", 47, true),
    // + region 48
    ("Bank Loomi", 48, false), ("Diskount Bank", 48, false), ("Mizrachi Tefahut", 48, false),
    ("Arkiya", 48, false), ("Israyer", 48, false), ("Cellcomm", 48, false), ("Partnerr", 48, false),
    ("Pelephoon", 48, false), ("Bezeck", 48, false), ("Strauz", 48, false), ("Tnoova", 48, false),
    ("Osemm", 48, false), ("Shufersol", 48, false), ("Super-Farm", 48, false), ("Delekk", 48, false),
    ("Pazz Oil", 48, false), ("Sonoll", 48, false), ("Bambaa", 48, false), ("Sabrah Hummus", 48, false),
    ("Eggid Buses", 48, false), ("Moshe's Hummus Bar", 48, true), ("Sabich Corner", 48, true),
    ("Levi Plumbing", 48, true), ("Shalom Bagel Bakery", 48, true),
    // + region 49
    ("Airtell", 49, false), ("Jeeyo Mobile", 49, false), ("Indygo Air", 49, false), ("Air Indea", 49, false),
    ("HDFSee Bank", 49, false), ("Maroti Cars", 49, false), ("Bajaz Bikes", 49, false),
    ("Amool Dairy", 49, false), ("Parley-G", 49, false), ("PTTee Oil", 49, false), ("Leoo Beer", 49, false),
    ("Thai Airwaze", 49, false), ("Trew Mobile", 49, false), ("Grabb Rides", 49, false),
    ("Maybonk", 49, false), ("CIMBee Bank", 49, false), ("Malaysia Airlinez", 49, false),
    ("Vietjett", 49, false), ("DBSee Bank", 49, false), ("Pho Real Noodles", 49, true),
    ("Chai Wallah Cart", 49, true), ("Roti Canai Corner", 49, true), ("Mamak Stall Bros", 49, true),
    ("Tuk Tuk Garage", 49, true),
    // + region 50
    ("Banque Mizr", 50, false), ("Sonatrash", 50, false), ("Sonelgas", 50, false), ("Cevitall", 50, false),
    ("Ifrii Water", 50, false), ("Hamood Boualem", 50, false), ("Sakarah Beer", 50, false),
    ("Celtya", 50, false), ("Flagg Special", 50, false), ("Domtee Cheese", 50, false), ("Juhyna", 50, false),
    ("Chipsey", 50, false), ("Jumya", 50, false), ("Nouvelle Airs", 50, false), ("Air Algery", 50, false),
    ("Mobilus", 50, false), ("Telecom Egipt", 50, false), ("Fawri Pay", 50, false),
    ("Koshary Korner", 50, true), ("Ahmed's Ful Cart", 50, true), ("Souk Tajine House", 50, true),
    ("Mint Tea Cafe", 50, true), ("Garage Hamdi", 50, true),
    // + region 51
    ("MTNN Mobile", 51, false), ("GTBanc", 51, false), ("Zenyth Bank", 51, false), ("UBAA Bank", 51, false),
    ("Fidelty Bank", 51, false), ("Flutterwove", 51, false), ("Paystak", 51, false), ("Guldah", 51, false),
    ("Peek Milk", 51, false), ("Mylo", 51, false), ("Maggy Cubes", 51, false), ("Arrick Air", 51, false),
    ("Air Senegull", 51, false), ("Sonatell", 51, false), ("Oandoh", 51, false), ("Camtell", 51, false),
    ("Melcomm", 51, false), ("Kanal Plus", 51, false), ("Suya Spot", 51, true), ("Jollof Junction", 51, true),
    ("Kelewele Corner", 51, true), ("Okada Repairs", 51, true), ("Chop Bar Mama", 51, true),
    // + region 52
    ("Pick n Pey", 52, false), ("Chekkers", 52, false), ("Cell Sea", 52, false), ("FNBee", 52, false),
    ("Nedbonk", 52, false), ("Capitech", 52, false), ("Sazol", 52, false), ("Engin Fuel", 52, false),
    ("Kululu Air", 52, false), ("FlySafer", 52, false), ("Windhook Lager", 52, false),
    ("Black Lable", 52, false), ("Hanza Pilsner", 52, false), ("Savannah Cyder", 52, false),
    ("M-Pessa", 52, false), ("Equitee Bank", 52, false), ("Econett", 52, false), ("Zambeaf", 52, false),
    ("Mazzoe Orange", 52, false), ("Biltong Bru", 52, true), ("Kasi Kota Corner", 52, true),
    ("Mombasa Chapati Hut", 52, true), ("Boerewors Roll Stand", 52, true),
];

/// How many regions `REGIONAL` has (0..17 broad, 18.. a nation's own).
const REGIONS: u8 = 53;

/// A nation's own region in `REGIONAL`, on top of its broad one (`region_of`).
fn local_region_of(nation: &str) -> Option<u8> {
    Some(match nation {
        "Sweden" => 18,
        "Norway" => 19,
        "Denmark" => 20,
        "Finland" => 21,
        "Iceland" | "Faroe Islands" => 22,
        "Russia" | "Belarus" => 23,
        "Ukraine" => 24,
        "Poland" => 25,
        "Czech Republic" | "Slovakia" => 26,
        "Hungary" => 27,
        "Romania" | "Moldova" => 28,
        "Bulgaria" => 29,
        "Croatia" | "Slovenia" | "Bosnia" | "Bosnia-Herzegovina" => 30,
        "Serbia" | "Yugoslavia" | "Serbia and Montenegro" | "Montenegro" | "Macedonia" | "FYR Macedonia" | "North Macedonia" | "Albania" | "Kosovo" => 31,
        "Latvia" | "Lithuania" | "Estonia" => 32,
        "Georgia" | "Armenia" | "Azerbaijan" | "Kazakhstan" | "Uzbekistan" | "Kyrgyzstan" | "Turkmenistan" | "Tajikistan" => 33,
        "Austria" => 34,
        "Switzerland" | "Liechtenstein" => 35,
        "Wales" => 36,
        "Northern Ireland" | "N. Ireland" => 37,
        "Brazil" => 38,
        "Argentina" | "Uruguay" => 39,
        "Chile" | "Colombia" | "Peru" | "Paraguay" | "Ecuador" | "Venezuela" | "Bolivia" => 40,
        "USA" | "United States" | "Canada" => 41,
        "Mexico" | "Costa Rica" | "Honduras" | "Jamaica" | "Guatemala" | "El Salvador" | "Panama" | "Trinidad & Tobago" | "Trinidad and Tobago" | "Haiti" | "Cuba" => 42,
        "Japan" => 43,
        "South Korea" | "Korea Republic" => 44,
        "China" | "China PR" | "Hong Kong" => 45,
        "Australia" | "New Zealand" => 46,
        "Saudi Arabia" | "United Arab Emirates" | "Qatar" | "Iran" | "Kuwait" | "Bahrain" | "Oman" | "Jordan" | "Lebanon" | "Iraq" | "Syria" => 47,
        "Israel" => 48,
        "Thailand" | "Indonesia" | "Malaysia" | "Singapore" | "India" | "Vietnam" => 49,
        "Egypt" | "Morocco" | "Tunisia" | "Algeria" | "Libya" => 50,
        "Nigeria" | "Ghana" | "Cameroon" | "Senegal" | "Ivory Coast" | "Mali" | "Burkina Faso" | "Guinea" | "Congo" | "DR Congo" | "Gabon" => 51,
        "South Africa" | "Kenya" | "Zambia" | "Zimbabwe" | "Angola" | "Uganda" | "Tanzania" | "Ethiopia" => 52,
        _ => return None,
    })
}

/// A nation's region in `REGIONAL` (its name as the game has it); none: only the world's sponsors.
fn region_of(nation: &str) -> Option<u8> {
    Some(match nation {
        "Holland" | "Netherlands" => 0,
        "Belgium" | "Luxembourg" => 1,
        "England" | "Wales" => 2,
        "Scotland" => 3,
        "Germany" | "Austria" | "Switzerland" | "Liechtenstein" => 4,
        "France" | "Monaco" => 5,
        "Spain" | "Andorra" => 6,
        "Portugal" => 7,
        "Italy" | "San Marino" | "Malta" => 8,
        "Sweden" | "Norway" | "Denmark" | "Finland" | "Iceland" | "Faroe Islands" => 9,
        "Russia" | "Ukraine" | "Poland" | "Czech Republic" | "Slovakia" | "Hungary" | "Romania" | "Bulgaria" | "Croatia" | "Serbia" | "Yugoslavia" | "Serbia and Montenegro" | "Slovenia" | "Bosnia" | "Bosnia-Herzegovina" | "Macedonia" | "Albania" | "Belarus" | "Moldova" | "Latvia" | "Lithuania" | "Estonia" | "Georgia" | "Armenia" | "Azerbaijan" | "Kazakhstan" | "Montenegro" => 10,
        "Turkey" => 11,
        "Greece" | "Cyprus" => 12,
        "Brazil" | "Argentina" | "Uruguay" | "Chile" | "Colombia" | "Peru" | "Paraguay" | "Ecuador" | "Venezuela" | "Bolivia" => 13,
        "USA" | "United States" | "Mexico" | "Canada" | "Costa Rica" | "Honduras" | "Jamaica" => 14,
        "Japan" | "South Korea" | "Korea Republic" | "China" | "China PR" | "Australia" | "New Zealand" | "Saudi Arabia" | "United Arab Emirates" | "Qatar" | "Iran" | "Israel" | "Thailand" | "Indonesia" | "Malaysia" | "Singapore" | "India" => 15,
        "Republic of Ireland" | "Ireland" | "Northern Ireland" | "N. Ireland" => 16,
        "South Africa" | "Nigeria" | "Ghana" | "Cameroon" | "Egypt" | "Morocco" | "Tunisia" | "Algeria" | "Senegal" | "Ivory Coast" | "Kenya" => 17,
        _ => return None,
    })
}

/// A sponsor by its place: `pool`'s, or `REGIONAL_AT` on in `REGIONAL`.
fn sponsor_name(s: u16) -> &'static str {
    match REGIONAL.get((s as usize).wrapping_sub(REGIONAL_AT as usize)) {
        Some(r) => r.0,
        None => pool()[s as usize % pool().len()],
    }
}

/// The regional sponsors a club may have, as places: a local business only at a small club.
unsafe fn regional(club: usize) -> Vec<u16> {
    let nation = rd::<usize>(club + 0x53);
    if nation == 0 || !readable(nation, 55) {
        return Vec::new();
    }
    let name = latin1(&game_text(nation + 4, 51));
    // (the broad region's sponsors and the nation's own region's, either may be missing)
    let (broad, own) = (region_of(&name), local_region_of(&name));
    let small = base(club) < 400_000;
    REGIONAL.iter().enumerate().filter(|(_, r)| (Some(r.1) == broad || Some(r.1) == own) && (small || !r.2)).map(|(k, _)| REGIONAL_AT + k as u16).collect()
}

/// Every sponsor: ours, then the user's own (`local`, git-excluded).
fn pool() -> &'static [&'static str] {
    static POOL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        #[allow(unused_mut)]
        let mut all = SPONSORS.to_vec();
        #[cfg(cmui_local)]
        all.extend(crate::local::SPONSORS);
        all
    })
}

/// The user's own sponsors' places in `pool` (none in a public build).
fn own_sponsors() -> std::ops::Range<usize> {
    SPONSORS.len()..pool().len()
}

/// A club's sponsor of the user's own by its name (from the git-excluded `local`), as a place in `pool`.
#[allow(unused_variables)]
fn club_sponsor(club_name: &str) -> Option<u16> {
    #[cfg(cmui_local)]
    {
        let (_, s) = crate::local::CLUB_SPONSORS.iter().find(|c| c.0 == club_name)?;
        return pool().iter().position(|p| p == s).map(|p| p as u16);
    }
    #[allow(unreachable_code)]
    None
}
const SUFFIXES: [&str; 4] = ["Stadium", "Arena", "Park", "Ground"];
pub const GOALS: [&str; 7] = ["No bonus", "Win the league", "Finish in the top four", "Win promotion", "Avoid relegation", "Win a cup", "Average gate"];

pub const OPEN: u8 = 0;
pub const WITHDRAWN: u8 = 1;
pub const SIGNED: u8 = 2;
pub const PAID: u8 = 3;
pub const MISSED: u8 = 4;
pub const DECLINED: u8 = 5;

/// How a new stadium is paid (`Ground`'s order NEW: the plan in the amount's millions): label,
/// years, down payment %, fee %. Plan 0 is the builder's first: 30 % now, the rest monthly while
/// it is built (`stadium::instalments`).
pub const PLANS: [(&str, i32, i64, i64); 5] = [("DURING THE BUILD", 0, 30, 0), ("CLUB FUNDS", 0, 100, 0), ("LOAN 5 YEARS", 5, 25, 10), ("LOAN 10 YEARS", 10, 15, 25), ("LOAN 20 YEARS", 20, 10, 50)];

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Offer {
    pub sponsor: u16,
    pub guarantee: i64,
    pub bonus: i64,
    pub goal: u8,
    pub target: i32,
    pub left: u8, // requests left
    pub state: u8,
    pub said: String, // the sponsor's last answer
}

impl Offer {
    pub fn name(&self) -> &'static str {
        sponsor_name(self.sponsor)
    }
    pub fn requirement(&self) -> String {
        goal_text(self.goal, self.target)
    }
}

pub fn goal_text(goal: u8, target: i32) -> String {
    match goal {
        6 => format!("Average gate of {}", stadium::sep(target)),
        g => GOALS.get(g as usize).unwrap_or(&GOALS[0]).to_string(),
    }
}

/// The page's part (host to client with the ground).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Page {
    pub season: i32,
    pub offers: Vec<Offer>,
    pub rights: Option<(String, i32)>, // the ground's sold name, until the season of that year
    pub naming_name: String,           // the name a sale would give
    pub naming: Vec<(i32, i64)>,       // years, paid at once
    pub loan: Option<(i64, i32, i32)>, // a month, months left, years
    pub sponsor: String,               // the club's sponsor this season (a computer club's too)
    pub last: String,                  // last season's bonus: "paid" / "missed" with the sponsor
}

struct Deal {
    seed: usize,
    season: i32,
    offers: Vec<Offer>,
}

/// The season's league figures for the bonus, read daily while the season runs.
#[derive(Clone, Default, Debug, PartialEq)]
struct Track {
    seed: usize,
    season: i32,
    place: i32,
    teams: i32,
    up: i32,
    down: i32,
    average: i32,
    league: String,
}

struct Rights {
    seed: usize,
    until: i32,
    old: String,
    name: String,
}

pub struct Loan {
    seed: usize,
    monthly: i64,
    left: i32,
    years: i32,
    last: (i32, i32),
    /// it pays the build going on (false: an earlier stadium's, paid on but not this one's;
    /// review 2026-12-16: a second stadium under a running loan paid no instalments)
    build: bool,
}

static mut DEALS: Vec<Deal> = Vec::new();
static mut TRACKS: Vec<Track> = Vec::new();
static mut RIGHTS: Vec<Rights> = Vec::new();
static mut LOANS: Vec<Loan> = Vec::new();

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Rounded as a sponsor would write it.
fn round(v: i64) -> i64 {
    let unit = if v >= 1_000_000 { 10_000 } else if v >= 100_000 { 1_000 } else { 100 };
    (v + unit / 2) / unit * unit
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// The season of a date: from 1 July (day 181) the year's, before it the year before's.
pub fn season_of(day: i32, year: i32) -> i32 {
    if day >= 181 { year } else { year - 1 }
}

unsafe fn season_now() -> i32 {
    season_of(rd::<i16>(TODAY) as i32, rd::<i16>(TODAY + 2) as i32)
}

// ---- the diary file ----

pub fn load(text: &str) {
    unsafe {
        (DEALS, TRACKS, RIGHTS, LOANS) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            let n = |k: usize| f.get(k).and_then(|v| v.parse::<i64>().ok());
            match (f[0], f.len()) {
                ("S", 12) => {
                    let (Some(seed), Some(season)) = (n(1), n(2)) else { continue };
                    let offer = Offer { sponsor: n(4).unwrap_or(0) as u16, guarantee: n(5).unwrap_or(0), bonus: n(6).unwrap_or(0), goal: n(7).unwrap_or(0) as u8, target: n(8).unwrap_or(0) as i32, left: n(9).unwrap_or(0) as u8, state: n(10).unwrap_or(0) as u8, said: f[11].to_string() };
                    #[allow(static_mut_refs)]
                    match DEALS.iter_mut().find(|d| d.seed == seed as usize && d.season == season as i32) {
                        Some(d) => d.offers.push(offer),
                        None => DEALS.push(Deal { seed: seed as usize, season: season as i32, offers: vec![offer] }),
                    }
                }
                ("T", 9) => TRACKS.push(Track { seed: n(1).unwrap_or(0) as usize, season: n(2).unwrap_or(0) as i32, place: n(3).unwrap_or(0) as i32, teams: n(4).unwrap_or(0) as i32, up: n(5).unwrap_or(0) as i32, down: n(6).unwrap_or(0) as i32, average: n(7).unwrap_or(0) as i32, league: f[8].to_string() }),
                ("R", 5) => RIGHTS.push(Rights { seed: n(1).unwrap_or(0) as usize, until: n(2).unwrap_or(0) as i32, old: f[3].to_string(), name: f[4].to_string() }),
                ("L", 7 | 8) => LOANS.push(Loan { seed: n(1).unwrap_or(0) as usize, monthly: n(2).unwrap_or(0), left: n(3).unwrap_or(0) as i32, years: n(4).unwrap_or(0) as i32, last: (n(5).unwrap_or(0) as i32, n(6).unwrap_or(0) as i32), build: n(7).is_none_or(|b| b != 0) }),
                _ => {}
            }
        }
    }
}

#[allow(static_mut_refs)]
pub fn lines() -> String {
    let mut out = String::new();
    unsafe {
        for d in &DEALS {
            for (k, o) in d.offers.iter().enumerate() {
                out += &format!("S\t{}\t{}\t{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", d.seed, d.season, o.sponsor, o.guarantee, o.bonus, o.goal, o.target, o.left, o.state, clean(&o.said));
            }
        }
        for t in &TRACKS {
            out += &format!("T\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", t.seed, t.season, t.place, t.teams, t.up, t.down, t.average, clean(&t.league));
        }
        for r in &RIGHTS {
            out += &format!("R\t{}\t{}\t{}\t{}\n", r.seed, r.until, clean(&r.old), clean(&r.name));
        }
        for l in &LOANS {
            out += &format!("L\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", l.seed, l.monthly, l.left, l.years, l.last.0, l.last.1, l.build as u8);
        }
    }
    out
}

// ---- the offers ----

/// What a sponsor pays a season for this club: 8 % of its turnover (the larger of this and last
/// year's), by its reputation while no turnover is known.
unsafe fn base(club: usize) -> i64 {
    let (now, last) = finreport::turnovers(club);
    let rep = rd::<i16>(club + 0x80).max(0) as i64;
    // (a new game's first season knows no last year, and this year's is a few weeks: Ajax were
    // offered 0.7 m after 6.8 m, 2026-12-15; the reputation's figure is the floor till a year is
    // known)
    round(if last > 0 { now.max(last) * 8 / 100 } else { (now * 8 / 100).max(rep * rep / 20) }.max(5_000))
}

/// The objectives that fit the club: its rank by reputation in its league, the league's
/// promotion and relegation places, its gate. (goal, target, bonus as a share of the guarantee)
unsafe fn goals(club: usize) -> Vec<(u8, i32, f32)> {
    let mut out = Vec::new();
    let average = rd::<i32>(club + 0x73);
    if average > 500 {
        out.push((6, (average * 105 / 100 + 99) / 100 * 100, 0.35));
    }
    let Some((_, table)) = challenge::league_table(club) else { return out };
    let n = table.len() as i32;
    let rep = |c: usize| if readable(c, 0x82) { rd::<i16>(c + 0x80) } else { 0 };
    let me = rep(club);
    let r = 1 + table.iter().filter(|t| rep(t.0) > me).count() as i32;
    let league = challenge::league_object(rd::<usize>(club + 0x57));
    let (top, up, down) = if league != 0 { (rd::<i32>(league + 0x1c) == -1, rd::<i8>(league + 0xbe) as i32, rd::<i8>(league + 0xc1) as i32) } else { (true, 0, 0) };
    if top || up <= 0 {
        if r <= 2 {
            out.push((1, 0, 0.8));
        }
        if r <= 6 && n >= 8 {
            out.push((2, 0, if r <= 3 { 0.4 } else { 0.9 }));
        }
        if r <= 3 {
            out.push((1, 0, 1.0));
        }
    } else {
        if r <= up * 2 + 1 {
            out.push((3, 0, if r <= up { 0.6 } else { 1.0 }));
        }
        if r <= 3 {
            out.push((1, 0, 1.0));
        }
    }
    if r > n / 2 && down > 0 {
        out.push((4, 0, if r > n * 3 / 4 { 0.6 } else { 0.3 }));
    }
    out.push((5, 0, if r <= 4 { 0.6 } else { 1.2 }));
    out
}

/// The season's five offers: four with a bonus objective, one guaranteed only (a little more);
/// the first from `own` when given (one of the user's own sponsors), the 2nd and 4th (and the
/// first without `own`) of the club's `regional` ones when it has them, the rest of `SPONSORS`.
fn make_offers(seed: usize, season: i32, base: i64, goals: &[(u8, i32, f32)], own: Option<u16>, regional: &[u16]) -> Vec<Offer> {
    let mut taken: Vec<u16> = own.into_iter().collect();
    (0..5u64)
        .map(|k| {
            let r = mix((seed as u64) << 20 ^ (season as u64) << 4 ^ k);
            let local = !regional.is_empty() && (k % 2 == 1 || (k == 0 && own.is_none()));
            let mut sponsor = if local { regional[(r % regional.len() as u64) as usize] } else { (r % SPONSORS.len() as u64) as u16 };
            for step in 1..=SPONSORS.len() {
                if !taken.contains(&sponsor) {
                    break;
                }
                sponsor = if local { regional[(r as usize + step) % regional.len()] } else { (sponsor + 7) % SPONSORS.len() as u16 };
            }
            let sponsor = match own {
                Some(o) if k == 0 => o,
                _ => sponsor,
            };
            taken.push(sponsor);
            let guarantee = round(base * (70 + (r >> 20) as i64 % 51) / 100);
            let mut o = Offer { sponsor, guarantee, left: 2, ..Default::default() };
            if k == 4 || goals.is_empty() {
                o.guarantee = round(guarantee * 115 / 100);
            } else {
                let (goal, target, share) = goals[((r >> 40) as usize + k as usize) % goals.len()];
                (o.goal, o.target, o.bonus) = (goal, target, round((guarantee as f32 * share) as i64));
            }
            o
        })
        .collect()
}

/// A request for more: 1 5 %, 2 10 %, 3 20 %; the last request is likelier to make the sponsor
/// walk away. 0 accepted, 1 a counteroffer (half), 2 rejected, 3 withdrawn.
fn answer(roll: u64, step: u8, last: bool) -> u8 {
    let p = (roll % 100) as i32;
    let (a, c, w) = match step {
        1 => (60, 25, 5),
        2 => (40, 30, 12),
        _ => (20, 30, 25),
    };
    let w = if last { w + 10 } else { w };
    if p < a {
        0
    } else if p < a + c {
        1
    } else if p < 100 - w {
        2
    } else {
        3
    }
}

pub fn step_pct(step: u8) -> i64 {
    match step {
        1 => 5,
        2 => 10,
        _ => 20,
    }
}

#[allow(static_mut_refs)]
unsafe fn deal(seed: usize, season: i32) -> Option<&'static mut Deal> {
    DEALS.iter_mut().find(|d| d.seed == seed && d.season == season)
}

/// The season's offers of a human club, made the first time they are looked at.
#[allow(static_mut_refs)]
unsafe fn ensure(club: usize, seed: usize, season: i32) {
    if deal(seed, season).is_none() {
        // (one of the user's own sponsors each season: the club's own, else one in turn)
        let own = own_sponsors();
        let pick = club_sponsor(&latin1(&game_text(club + 4, 51))).or_else(|| (!own.is_empty()).then(|| (own.start + (seed + season as usize) % own.len()) as u16));
        let offers = make_offers(seed, season, base(club), &goals(club), pick, &regional(club));
        DEALS.push(Deal { seed, season, offers });
        diary::save_now();
    }
}

pub(crate) unsafe fn human_clubs() -> Vec<usize> {
    // (a client: the list is game code on the host's records; `kits::is_human` asks the host)
    if remote::CLIENT {
        return Vec::new();
    }
    challenge::human_list().into_iter().map(|(staff, _)| rd::<usize>(staff + 0x39)).filter(|&c| c != 0 && readable(c, CLUB_SIZE)).collect()
}

/// A club's sponsor this season: the signed one of a human club, a computer club's own pick.
#[allow(static_mut_refs)]
pub unsafe fn current(club: usize) -> Option<String> {
    // (a client: the host's pick; here the club's finances are game code, user 2026-12-18 crash)
    if remote::CLIENT {
        return crate::kits::client_sponsor(club);
    }
    // (a reserve side has its first team's sponsor, user 2026-12-16)
    if let Some(first) = crate::kits::first_team(club) {
        return current(first);
    }
    let seed = finreport::seed_of(club)?;
    let season = season_now();
    if human_clubs().contains(&club) {
        return deal(seed, season)?.offers.iter().find(|o| o.state >= SIGNED && o.state <= MISSED).map(|o| o.name().to_string());
    }
    // (a club the user's own sponsor already backs keeps it)
    if let Some(s) = club_sponsor(&latin1(&game_text(club + 4, 51))) {
        return Some(pool()[s as usize].to_string());
    }
    Some(pick(club, mix(seed as u64 * 131 + season as u64)).to_string())
}

/// A computer club's sponsor or a ground name's: half the time one of its region's.
unsafe fn pick(club: usize, r: u64) -> &'static str {
    let near = regional(club);
    if r & 1 == 1 && !near.is_empty() {
        return sponsor_name(near[(r >> 1) as usize % near.len()]);
    }
    pool()[(r % pool().len() as u64) as usize]
}

// ---- naming rights ----

unsafe fn naming_offer(club: usize, seed: usize, s: usize, season: i32) -> (String, Vec<(i32, i64)>) {
    let r = mix(seed as u64 * 977 + season as u64);
    let name = format!("{} {}", pick(club, r), SUFFIXES[(r >> 16) as usize % SUFFIXES.len()]);
    let annual = round((base(club) / 4).max(rd::<i32>(s + 0x3c) as i64 * 12));
    (name, [10, 15, 20].into_iter().map(|y| (y, round(annual * y as i64 * (100 - y as i64) / 100))).collect())
}

/// The ground's name in its record (as a new stadium's is set, `stadium::complete`).
pub unsafe fn set_ground_name(s: usize, name: &str) {
    let mut bytes = to_latin1(name);
    bytes.truncate(50);
    bytes.push(0);
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), (s + 4) as *mut u8, bytes.len());
}

/// A new stadium done: its typed name is the one that comes back when the sold name ends; the
/// sold name while the rights run (None: no rights, the typed name stands). A full payment's
/// marker ends.
#[allow(static_mut_refs)]
pub unsafe fn new_stadium_done(seed: usize, typed: &str) -> Option<String> {
    LOANS.retain(|l| !(l.seed == seed && l.years == 0));
    let r = RIGHTS.iter_mut().find(|r| r.seed == seed)?;
    if !typed.is_empty() {
        r.old = typed.to_string();
    }
    Some(r.name.clone())
}

// ---- a new stadium's finance ----

pub fn down(cost: i64, plan: u8) -> i64 {
    cost * PLANS[(plan as usize).min(4)].2 / 100
}

/// Monthly, months, for a loan plan.
pub fn repayment(cost: i64, plan: u8) -> (i64, i32) {
    let (_, years, _, fee) = PLANS[(plan as usize).min(4)];
    if years == 0 {
        return (0, 0);
    }
    let rest = cost - down(cost, plan);
    (rest * (100 + fee) / 100 / (years as i64 * 12), years * 12)
}

/// A new stadium ordered with `plan` (not 0): the loan, or club funds' marker (no instalments
/// while it is built, `stadium::instalments`).
#[allow(static_mut_refs)]
pub unsafe fn finance_new(seed: usize, cost: i64, plan: u8, year: i32, month: i32) {
    // (an earlier stadium's loan is paid on, it no longer pays this build: it was dropped, its
    // debt gone, or under plan 0 it stopped this build's instalments, review 2026-12-16)
    for l in LOANS.iter_mut().filter(|l| l.seed == seed) {
        l.build = false;
    }
    if plan == 0 {
        return;
    }
    let (monthly, left) = repayment(cost, plan);
    LOANS.push(Loan { seed, monthly, left, years: PLANS[plan as usize].1, last: (year, month), build: true });
}

/// The club pays its new stadium otherwise than by the build's instalments.
#[allow(static_mut_refs)]
pub unsafe fn financed(seed: usize) -> bool {
    LOANS.iter().any(|l| l.seed == seed && l.build)
}

// ---- the host ----

/// The page's part of a club's ground; offers only for its own manager.
#[allow(static_mut_refs)]
pub unsafe fn page(club: usize, seed: usize, s: usize, own: bool) -> Page {
    let season = season_now();
    let human = human_clubs().contains(&club);
    if own && human {
        ensure(club, seed, season);
    }
    let rights = RIGHTS.iter().find(|r| r.seed == seed).map(|r| (r.name.clone(), r.until));
    let (naming_name, naming) = if own && rights.is_none() { naming_offer(club, seed, s, season) } else { (String::new(), Vec::new()) };
    let last = deal(seed, season - 1)
        .and_then(|d| d.offers.iter().find(|o| o.state == PAID || o.state == MISSED))
        .map_or(String::new(), |o| format!("Last season's bonus from {}: {}", o.name(), if o.state == PAID { "paid" } else { "missed" }));
    Page {
        season,
        offers: if own && human { deal(seed, season).map_or(Vec::new(), |d| d.offers.clone()) } else { Vec::new() },
        rights,
        naming_name,
        naming,
        loan: LOANS.iter().find(|l| l.seed == seed && l.left > 0).map(|l| (l.monthly, l.left, l.years)),
        sponsor: current(club).unwrap_or_default(),
        last,
    }
}

/// An order of the club's own manager: kind 9 a request (amount: offer x 10 + step), 10 signing
/// (amount: the offer), 11 naming rights (amount: years). The answer for the page.
#[allow(static_mut_refs)]
pub unsafe fn order(club: usize, seed: usize, s: usize, shared: bool, kind: u8, amount: i32) -> String {
    let season = season_now();
    let money = finreport::money_now();
    let show = |v: i64| finreport::Money { symbol: money.symbol.clone(), rate: money.rate }.full(v);
    if kind == stadium::NAMING_RIGHTS {
        if RIGHTS.iter().any(|r| r.seed == seed) {
            return "The naming rights are already sold".into();
        }
        if shared {
            return "A shared ground's name cannot be sold".into();
        }
        let (name, offers) = naming_offer(club, seed, s, season);
        let Some(&(years, sum)) = offers.iter().find(|o| o.0 == amount) else { return String::new() };
        if !finreport::add_other_income(club, sum) {
            return "The deal could not be completed".into();
        }
        let old = latin1(&game_text(s + 4, 51)).into_owned();
        set_ground_name(s, &name);
        RIGHTS.push(Rights { seed, until: season + years, old, name: name.clone() });
        diary::save_now();
        return format!("The ground is {name} until {}: {} received", season + years, show(sum));
    }
    ensure(club, seed, season);
    let Some(d) = deal(seed, season) else { return String::new() };
    if d.offers.iter().any(|o| o.state >= SIGNED && o.state <= MISSED) {
        return "One club sponsor per season".into();
    }
    let k = if kind == stadium::SPONSOR_ASK { amount / 10 } else { amount } as usize;
    let Some(o) = d.offers.get_mut(k) else { return String::new() };
    if o.state != OPEN {
        return "Sponsor withdrawn. Select another offer.".into();
    }
    let said = if kind == stadium::SPONSOR_SIGN {
        if !finreport::add_other_income(club, o.guarantee) {
            return "The deal could not be completed. No money has been added.".into();
        }
        o.state = SIGNED;
        let said = format!("Signed with {}: {} received", o.name(), show(o.guarantee));
        o.said = said.clone();
        for other in d.offers.iter_mut().filter(|x| x.state == OPEN) {
            other.state = DECLINED;
        }
        said
    } else {
        let step = (amount % 10).clamp(1, 3) as u8;
        if o.left == 0 {
            return "No requests left".into();
        }
        let roll = mix((seed as u64) << 24 ^ (season as u64) << 8 ^ (k as u64) << 4 ^ o.left as u64 ^ (step as u64) << 2);
        let pct = step_pct(step);
        o.left -= 1;
        o.said = match answer(roll, step, o.left == 0) {
            0 => {
                (o.guarantee, o.bonus) = (round(o.guarantee * (100 + pct) / 100), round(o.bonus * (100 + pct) / 100));
                format!("Accepted: increased by {pct}%")
            }
            1 => {
                let half = pct / 2;
                (o.guarantee, o.bonus) = (round(o.guarantee * (100 + half) / 100), round(o.bonus * (100 + half) / 100));
                format!("Counteroffer: increased by {half}%")
            }
            2 => "Rejected: terms unchanged".into(),
            _ => {
                o.state = WITHDRAWN;
                "Sponsor withdrawn".into()
            }
        };
        format!("{}: {}", o.name(), o.said)
    };
    diary::save_now();
    said
}

/// The bonus objective met by the season's figures and trophies.
fn met(goal: u8, target: i32, t: &Track, cups: bool) -> bool {
    match goal {
        1 => t.place == 1,
        2 => t.place >= 1 && t.place <= 4,
        3 => t.place >= 1 && t.place <= t.up,
        4 => t.place >= 1 && t.place <= t.teams - t.down,
        5 => cups,
        6 => t.average >= target,
        _ => false,
    }
}

/// Daily (host, the diary's tick): human clubs' league figures for the bonus, last season's bonus
/// judged, naming rights that end, loan repayments once a month. True: something changed.
#[allow(static_mut_refs)]
pub unsafe fn tick(year: i32, month: i32) -> bool {
    let season = season_now();
    let mut changed = false;
    let base_club = rd::<usize>(CLUB_TABLE);
    for club in human_clubs() {
        let Some(seed) = finreport::seed_of(club) else { continue };
        // (the season's figures while its league has games played; its new table keeps the old)
        if let (Some((place, teams)), Some((row, league))) = (challenge::league_place(club), challenge::league_row(club)) {
            if row[0] > 0 {
                let lo = challenge::league_object(rd::<usize>(club + 0x57));
                let (up, down) = if lo != 0 { (rd::<i8>(lo + 0xbe) as i32, rd::<i8>(lo + 0xc1) as i32) } else { (0, 0) };
                let t = Track { seed, season, place, teams, up, down, average: rd::<i32>(club + 0x73), league: latin1(&league).into_owned() };
                match TRACKS.iter_mut().find(|x| x.seed == seed && x.season == season) {
                    Some(x) if *x == t => {}
                    Some(x) => (*x, changed) = (t, true),
                    None => {
                        TRACKS.push(t);
                        changed = true;
                    }
                }
            }
        }
        // the bonus of a season gone
        for d in DEALS.iter_mut().filter(|d| d.seed == seed && d.season < season) {
            for o in d.offers.iter_mut().filter(|o| o.state == SIGNED) {
                let t = TRACKS.iter().find(|x| x.seed == seed && x.season == d.season).cloned().unwrap_or_default();
                let cups = challenge::trophies_won(club, d.season).iter().any(|c| latin1(c) != t.league);
                if o.goal != 0 && met(o.goal, o.target, &t, cups) && finreport::add_other_income(club, o.bonus) {
                    o.state = PAID;
                    log(&format!("sponsor: {} paid the bonus {} to club {seed}", o.name(), o.bonus));
                } else {
                    o.state = MISSED;
                }
                changed = true;
            }
        }
        TRACKS.retain(|x| x.season >= season - 1);
    }
    // naming rights that end: the old name back
    for r in RIGHTS.iter().filter(|r| r.until <= season) {
        let club = base_club + r.seed * CLUB_SIZE;
        if readable(club, 0x6d) {
            let s = rd::<usize>(club + 0x69);
            if readable(s, 78) && !r.old.is_empty() {
                set_ground_name(s, &r.old);
            }
        }
        changed = true;
    }
    RIGHTS.retain(|r| r.until > season);
    // loans: a payment a month, also into debt (the club signed for it)
    for l in LOANS.iter_mut().filter(|l| l.left > 0 && l.last != (year, month)) {
        if finreport::pay_ground(base_club + l.seed * CLUB_SIZE, l.monthly, true) {
            l.left -= 1;
            l.last = (year, month);
            changed = true;
        }
    }
    LOANS.retain(|l| l.years == 0 || l.left > 0);
    changed
}

// ---- to a client ----

pub fn encode(p: &Page) -> String {
    let mut out = format!("X\tseason\t{}\t-\n", p.season);
    for o in &p.offers {
        out += &format!("O\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", o.sponsor, o.guarantee, o.bonus, o.goal, o.target, o.left, o.state, clean(&o.said));
    }
    if let Some((name, until)) = &p.rights {
        out += &format!("X\trights\t{}\t{until}\n", clean(name));
    }
    if !p.naming.is_empty() {
        let n: Vec<String> = p.naming.iter().map(|(y, s)| format!("{y}:{s}")).collect();
        out += &format!("X\tnaming\t{}\t{}\n", clean(&p.naming_name), n.join(","));
    }
    if let Some((m, left, years)) = p.loan {
        out += &format!("X\tloan\t{m}:{left}:{years}\t-\n");
    }
    out += &format!("X\tsponsor\t{}\t{}\n", if p.sponsor.is_empty() { "-" } else { &p.sponsor }, if p.last.is_empty() { "-".to_string() } else { clean(&p.last) });
    out
}

/// One of `encode`'s lines into the page; false: not one of them.
pub fn decode_line(p: &mut Page, f: &[&str]) -> bool {
    let n = |k: usize| f.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    match (f.first().copied(), f.len()) {
        (Some("O"), 9) => p.offers.push(Offer { sponsor: n(1) as u16, guarantee: n(2), bonus: n(3), goal: n(4) as u8, target: n(5) as i32, left: n(6) as u8, state: n(7) as u8, said: f[8].to_string() }),
        (Some("X"), 4) => match f[1] {
            "season" => p.season = n(2) as i32,
            "rights" => p.rights = Some((f[2].to_string(), n(3) as i32)),
            "naming" => {
                p.naming_name = f[2].to_string();
                p.naming = f[3].split(',').filter_map(|x| x.split_once(':')).filter_map(|(y, s)| Some((y.parse().ok()?, s.parse().ok()?))).collect();
            }
            "loan" => {
                let v: Vec<i64> = f[2].split(':').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 {
                    p.loan = Some((v[0], v[1] as i32, v[2] as i32));
                }
            }
            "sponsor" => {
                p.sponsor = if f[2] == "-" { String::new() } else { f[2].to_string() };
                p.last = if f[3] == "-" { String::new() } else { f[3].to_string() };
            }
            _ => {}
        },
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_file() {
        let mut d = b"CMSP\x01\x00\x03Abc\x02\x00\x01\x00".to_vec();
        d.extend([0xff, 0xff, 0x00, 0xf8]);
        assert_eq!(parse_logos(&d), Some(vec![("Abc".to_string(), 2, 1, vec![0xffff, 0xf800])]));
        assert_eq!(parse_logos(&d[..d.len() - 1]), None);
        if let Ok(real) = std::fs::read("private\\sponsors\\cmui_sponsors.bin") {
            let all = parse_logos(&real).unwrap();
            assert!(all.iter().any(|l| l.0 == "Fodafone") && all.iter().all(|l| l.1 <= 288 && l.2 <= 72));
        }
    }

    #[test]
    fn offers_requests_and_the_page() {
        let goals = [(1u8, 0, 0.8f32), (6, 12_300, 0.35), (5, 0, 0.6)];
        let offers = make_offers(17, 2026, 1_000_000, &goals, None, &[]);
        assert_eq!(offers.len(), 5);
        // five sponsors, one guaranteed only, the rest with a bonus; the same again for the season
        let mut names: Vec<u16> = offers.iter().map(|o| o.sponsor).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 5);
        assert!(offers[4].bonus == 0 && offers[4].goal == 0 && offers[..4].iter().all(|o| o.bonus > 0 && o.goal != 0));
        assert!(offers.iter().all(|o| (700_000..=1_400_000).contains(&o.guarantee) && o.left == 2));
        assert_eq!(make_offers(17, 2026, 1_000_000, &goals, None, &[]), offers);
        assert_ne!(make_offers(17, 2027, 1_000_000, &goals, None, &[]), offers);
        // an own sponsor (the user's, past the list) takes the first offer, the rest stay apart
        let with = make_offers(17, 2026, 1_000_000, &goals, Some(SPONSORS.len() as u16), &[]);
        assert!(with[0].sponsor == SPONSORS.len() as u16 && with[1..].iter().all(|o| (o.sponsor as usize) < SPONSORS.len()));
        // a club's region: the 2nd and 4th offers its own (and the 1st without an own sponsor)
        let dutch: Vec<u16> = REGIONAL.iter().enumerate().filter(|r| r.1 .1 == 0).map(|r| REGIONAL_AT + r.0 as u16).collect();
        let near = make_offers(17, 2026, 1_000_000, &goals, None, &dutch);
        let is_near = |o: &Offer| dutch.contains(&o.sponsor);
        assert!(near.iter().map(is_near).eq([true, true, false, true, false]));
        assert!(near.iter().all(|o| near.iter().filter(|p| p.sponsor == o.sponsor).count() == 1));
        assert_eq!(sponsor_name(REGIONAL_AT), "ABM Amro");
        assert_eq!(region_of("Holland"), Some(0));
        assert_eq!(region_of("Atlantis"), None);
        // every regional name fits latin-1 and is there once
        assert!(REGIONAL.iter().all(|r| r.0.chars().all(|c| (c as u32) < 0x100) && r.1 < REGIONS));
        assert!((18..REGIONS).all(|g| REGIONAL.iter().filter(|r| r.1 == g).count() >= 6));
        assert_eq!(local_region_of("Sweden"), Some(18));
        assert!(REGIONAL.iter().all(|r| REGIONAL.iter().filter(|q| q.0 == r.0).count() == 1 && !SPONSORS.contains(&r.0)));
        // the answers: a small request mostly accepted, a big one walks away more often
        let count = |step: u8, last: bool, want: u8| (0..1000u64).filter(|&r| answer(mix(r), step, last) == want).count();
        assert!(count(1, false, 0) > count(3, false, 0));
        assert!(count(3, true, 3) > count(3, false, 3) && count(1, false, 3) < count(3, false, 3));
        // the objectives
        let t = Track { place: 3, teams: 20, up: 0, down: 3, average: 20_000, ..Default::default() };
        assert!(!met(1, 0, &t, false) && met(2, 0, &t, false) && met(4, 0, &t, false) && met(6, 19_000, &t, false) && !met(6, 21_000, &t, false) && met(5, 0, &t, true));
        assert!(met(3, 0, &Track { place: 2, up: 2, ..t.clone() }, false) && !met(3, 0, &Track { place: 3, up: 2, ..t.clone() }, false));
        // the loans: 10 years, 15 % down, a quarter more on the rest, in 120 months
        assert_eq!((down(10_000_000, 3), repayment(10_000_000, 3)), (1_500_000, (10_625_000 / 120, 120)));
        assert_eq!((down(10_000_000, 1), repayment(10_000_000, 1)), (10_000_000, (0, 0)));
        assert_eq!(down(10_000_000, 0), 3_000_000);
        assert_eq!((round(1_234_567), round(123_456), round(1_234)), (1_230_000, 123_000, 1_200));
        // the page to a client and back
        let p = Page { season: 2026, offers: offers.clone(), rights: Some(("Summit Arena".into(), 2036)), naming_name: "Kestrel Park".into(), naming: vec![(10, 9_000_000), (20, 16_000_000)], loan: Some((88_541, 119, 10)), sponsor: "Summit Bank".into(), last: "Last season's bonus from X: paid".into() };
        let mut back = Page::default();
        for l in encode(&p).lines() {
            assert!(decode_line(&mut back, &l.split('\t').collect::<Vec<_>>()), "{l}");
        }
        assert_eq!(back, p);
        assert_eq!(goal_text(6, 12_300), "Average gate of 12,300");
    }
}

/// A mark over a name splits at the gap; a lone word stays whole.
#[cfg(test)]
#[test]
fn mark_rows_split() {
    let (w, white, ink) = (4, 0xffffu16, 0u16);
    let img = |rows: &[bool]| rows.iter().flat_map(|&r| [if r { ink } else { white }; 4]).collect::<Vec<u16>>();
    let logo = [false, true, true, true, true, true, false, false, true, true, false];
    assert_eq!(mark_rows(w, 11, &img(&logo), 50), (1, 6));
    let word = [false, true, true, true, false];
    assert_eq!(mark_rows(w, 5, &img(&word), 50), (0, 5));
}
