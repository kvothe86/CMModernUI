//! The game's extra options: one list, switched inside the game (Game Settings, "Extra Options"), kept in
//! `cm0102-options.txt` next to the exe (`key=1` or `key=0` per line).
//!
//! An option is off by default when the edition's own behaviour is the original's; a routine asks `on(Opt::X)` at
//! the place where its rule differs.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// When a change takes effect.
#[derive(Clone, Copy, PartialEq)]
pub enum When {
    Now,
    Restart,
}

pub struct Entry {
    pub key: &'static str,
    /// The text on the screen, ending in a zero (the game's own routines draw it).
    pub label: &'static core::ffi::CStr,
    pub when: When,
    /// The group's name (`GROUPS`).
    pub group: &'static core::ffi::CStr,
}

/// The two halves of the options: changes to the game itself, and the new screens.
pub const CM_PATCHES: usize = 0;
pub const MODERN_UI: usize = 1;

macro_rules! options {
    ($($part:ident, $group:literal => { $($name:ident, $key:literal, $label:literal, $when:ident, $default:literal;)* })*) => {
        #[derive(Clone, Copy)]
        pub enum Opt { $($($name),*),* }
        /// The groups in the order of the box: the half it stands in, its name.
        pub static GROUPS: &[(usize, &core::ffi::CStr)] = &[$(($part, $group)),*];
        pub static LIST: &[Entry] = &[$($(Entry { key: $key, label: $label, when: When::$when, group: $group }),*),*];
        static VALUES: [AtomicBool; LIST.len()] = [$($(AtomicBool::new($default)),*),*];
    };
}

options! {
    CM_PATCHES, c"Transfers And Loans" => {
        HidePrivateBids, "hide_private_bids", c"Hide Bids Of Other Clubs", Now, false;
        BoardAcceptsOffers, "board_accepts_offers", c"Board Does Not Reject Offers", Now, false;
        NoUnprotectedContracts, "no_unprotected_contracts", c"No Unprotected Contracts", Restart, false;
        YoungstersAcceptOffers, "youngsters_accept_offers", c"Youngsters Accept Foreign Offers", Now, false;
        BiggerFeeSteps, "bigger_fee_steps", c"More Fees In Offer Drop-Downs", Now, false;
        HalveSigningFees, "halve_signing_fees", c"Halve Signing-On Fees", Now, false;
        NoCountryBias, "no_country_bias", c"Same Transfer Funds In Every Country", Now, false;
        LoansToSeasonEnd, "loans_to_season_end", c"Loans Until End Of Season (Eng, Sco)", Now, false;
        TopDivisionLoans, "top_division_loans", c"Loans Within Top Division (Eng, Sco)", Now, false;
        SmarterLoans, "smarter_loans", c"Smarter Loans By Computer Clubs", Now, false;
        GreySigning, "grey_signing", c"Grey Players: Can Be Made Permanent", Now, false;
        NoBSignings, "no_b_signings", c"Reserve Sides Sign Nobody", Now, false;
    }
    CM_PATCHES, c"Rules And Squads" => {
        NoEnglishForeignLimit, "no_english_foreign_limit", c"No Foreign Limit In England", Now, false;
        NoForeignLimits, "no_foreign_limits", c"No Foreign Player Limits", Now, false;
        JanuarySigningsInEurope, "january_signings_in_europe", c"January Signings Play In Europe", Now, false;
        LoansPlayInEurope, "loans_play_in_europe", c"Loaned Players In European Squads", Now, false;
        EuroSquad30, "euro_squad_30", c"30 Players In European Squads", Now, false;
        BTeams50Players, "b_teams_50_players", c"B Teams Share 50 Players", Now, false;
        SevenSubs, "seven_subs", c"At Least 7 Substitutes Everywhere", Now, false;
        NineSubsFiveUsed, "nine_subs_five_used", c"9 Substitutes, 5 Can Come On", Now, false;
        SuperCupNeutralGround, "super_cup_big_stadium", c"UEFA Super Cup At Major Stadiums", Now, false;
        SquadGuard, "squad_guard", c"Never The Same Player Twice In A Squad", Now, false;
        NoSquadErrorBoxes, "no_squad_error_boxes", c"No Error Boxes About Short Squads", Now, false;
    }
    CM_PATCHES, c"Players" => {
        NoTrainingComplaints, "no_training_complaints", c"No Complaints About New Positions", Now, false;
        InstantStatusReset, "instant_status_reset", c"Offer New Squad Status Same Day", Now, false;
        SmallComplaintLoss, "small_complaint_loss", c"Small Reputation Loss After Complaint", Now, false;
        StarPlayersOwnClub, "star_players_own_club", c"Mark Star Players Of Own Club", Now, false;
        ColouredAttributes, "coloured_attributes", c"Coloured Player Attributes", Now, false;
        AttributesOver20, "attributes_over_20", c"Player Attributes Can Pass 20", Now, false;
        HiddenAttributes, "hidden_attributes", c"Show Hidden Player Attributes", Now, false;
        CombineApps, "combine_apps", c"Player History: One Total For Games", Now, false;
        NoComparisonQuestion, "no_comparison_question", c"Set Comparison Without Asking", Now, false;
        GreyPlayersFit, "grey_players_fit", c"Grey Players: As Good As The Squad", Now, false;
        RetireAfter34, "retire_after_34", c"Nobody Retires Before 34", Now, false;
        RetireIdle, "retire_idle", c"Players Without A Club Retire Sooner", Now, false;
    }
    CM_PATCHES, c"Youngsters And New Players" => {
        YouthIntake, "youth_intake", c"Yearly Youth Intake At Every Club", Now, false;
        RegensAnyClub, "regens_any_club", c"Youngsters Appear At Any Club", Now, false;
        RegenClubs, "regen_clubs", c"New Players: Fair Spread Over The Clubs", Now, false;
        NoUnattachedRegens, "no_unattached_regens", c"New Players: Always Try To Find A Club", Now, false;
        GoodRegensGoodNation, "good_regens_good_nation", c"Top Talents From Strong Nations", Now, false;
        RegenAges, "regen_ages", c"New Players: Realistic Ages", Now, false;
        OwnNames, "own_names", c"New Players: Names From Their Own Country", Now, false;
        BrazilNicknames, "brazil_nicknames", c"Nicknames For Young Brazilians", Now, false;
        YoungAndOldStaff, "young_and_old_staff", c"Keep Staff Ages 20 To 90 (New Game)", Now, false;
    }
    CM_PATCHES, c"Managers And Jobs" => {
        ManagerOffers, "manager_offers", c"Job Offers Look At Your Results", Now, false;
        JobsAbroad, "jobs_abroad", c"More Job Offers From Abroad", Now, false;
        ManageAnyTeam, "manage_any_team", c"Manage Any Team In Loaded Leagues", Now, false;
        ManagerSkillGrows, "manager_skill_grows", c"Your Manager Skill Follows Reputation", Now, false;
        ManagersRetireLater, "managers_retire_later", c"Managers Retire Later", Now, false;
        CyanManagerName, "cyan_manager_name", c"Pink Manager Name In Menu", Now, false;
    }
    CM_PATCHES, c"Matches And Tactics" => {
        PauseOnMinorInjury, "pause_on_minor_injury", c"Pause Match On Minor Injuries", Now, false;
        PositionInTactics, "position_in_tactics", c"Positions Next To Condition In Tactics", Now, false;
        RestrictTactics, "restrict_tactics", c"No Loaded Or With/Without Ball Tactics", Now, false;
        RealAttendance, "real_attendance", c"Realistic Attendances", Now, false;
        MatchTextGuard, "match_text_guard", c"No Crash On Missing Match Text", Now, false;
    }
    CM_PATCHES, c"Network Games" => {
        NetworkFast, "network_fast", c"Network: Faster (Packed)", Restart, false;
        NetworkAddresses, "network_addresses", c"Network: Join By Name, Named Addresses", Restart, false;
        OpenRouterPort, "open_router_port", c"Network: Open The Router Port When Hosting", Restart, false;
    }
    MODERN_UI, c"Screen And Look" => {
        Resolution1080, "resolution_1080", c"Screen 1920 x 1080", Restart, true;
        Resolution1680, "resolution_1680", c"Screen 1680 x 1050", Restart, false;
        ModernLook, "modern_look", c"Modern Look", Restart, false;
        CalmLook, "calm_look", c"Calm Look: Softer Headers, Striped Lists", Now, true;
        BiggerText, "bigger_text", c"Text One Size Bigger", Now, false;
        Crests, "crests", c"Club Crests And Logos", Now, false;
        Shortcuts, "shortcuts", c"Keyboard Shortcuts (F1-F6, Space, + -)", Now, true;
        ReportIssue, "report_issue", c"Report Issue (F12 And Game Options)", Now, true;
        SharpPicture, "sharp_picture", c"Sharp Picture At Any Window Size", Now, true;
        RatingColours, "rating_colours", c"Average Ratings On A Colour", Now, false;
    }
    MODERN_UI, c"Player Profile" => {
        ProfileStrip, "profile_strip", c"Wage, Contract And Value On Profile", Now, false;
        AttributeBars, "attribute_bars", c"Bars Behind Player Attributes", Now, false;
        ProfilePanels, "profile_panels", c"Reputation, Status And Positions On Profile", Now, false;
        ProfileDetails, "profile_details", c"Profile: Panels Over Season Stats When No Room", Now, true;
        ManagerProfile, "manager_profile", c"Profile Of Human Managers", Now, true;
        AbilityStars, "ability_stars", c"Current And Potential Ability In Stars", Now, false;
        HideAbility, "hide_ability", c"Hide Current And Potential Ability", Now, false;
        InjuryHistory, "injury_history", c"Past Injuries And Bans On Profile", Now, false;
        TransferHistory, "transfer_history", c"Past Moves On Transfer Tab", Now, false;
        ComparePage, "compare_page", c"Compare Players On One Page", Now, false;
        CompareReport, "compare_report", c"Compare: What The Staff Say", Now, true;
        ScoutStars, "scout_stars", c"Scout Stars By Player Ratings", Now, false;
        ScoutReport, "scout_report", c"Scout Report On Other Clubs", Now, true;
    }
    MODERN_UI, c"Squad And Tactics" => {
        SquadTable, "squad_table", c"Squad In Two Wide Columns", Now, false;
        TacticsPitch, "tactics_pitch", c"Shirts, Conditions And Figures In Tactics", Now, false;
        Assistant, "assistant", c"Assistant Picks The Team", Now, false;
        SavedLineups, "saved_lineups", c"Three Saved Line-Ups A Club", Now, false;
        NationalPool, "national_pool", c"National Team Player Pool", Now, true;
    }
    MODERN_UI, c"Match Screens" => {
        MatchCard, "match_card", c"Both Teams On The Match Question", Now, false;
        MatchOverview, "match_overview", c"Match Overview With Key Figures And Timeline", Now, false;
        ExtraSpeeds, "extra_speeds", c"Commentary Speeds Superfast And Hyperspeed", Now, true;
        InstantResult, "instant_result", c"Instant Result Before The Kick-Off", Now, false;
        WeatherIcons, "weather_icons", c"Weather Pictures At Matches", Now, false;
    }
    MODERN_UI, c"News" => {
        NewsInbox, "news_inbox", c"News As An Inbox", Now, false;
        NewsFacts, "news_facts", c"News: Facts Under Short Stories", Now, true;
        MonthlyNews, "monthly_news", c"Monthly News From The Staff And Pete Cheesecorner", Now, false;
        Milestones, "milestones", c"Birthdays And Club Milestones In The News", Now, false;
        SeasonReview, "season_review", c"Season Review In The News And Assistant Menu", Now, false;
        CupDraw, "cup_draw", c"News: Cup Draw Groups", Now, true;
        Teletext, "teletext", c"News: Teletext Pages", Now, true;
    }
    MODERN_UI, c"Club And Finances" => {
        ClubHeader, "club_header", c"Club Header: League, Form, Fans", Now, true;
        Dashboard, "dashboard", c"Dashboard Instead Of Print", Now, false;
        Fans, "fans", c"Supporters' Mood And Letters", Now, false;
        Kits, "kits", c"Club: Kit Designer, Kits On The Tactics Pitch", Now, true;
        Stadium, "stadium", c"Club: Stadium Works, Shop, Sponsors", Now, false;
        PlReport, "pl_report", c"Finances: P&L Report and Contracts", Now, true;
    }
    MODERN_UI, c"Competitions And Challenge" => {
        LeagueForm, "league_form", c"Form And Goal Difference In League Tables", Now, false;
        CompPages, "comp_pages", c"Competitions: Dressed Statistics and History", Now, true;
        Honours, "honours", c"Cups And Medals For Honours", Now, true;
        Challenge, "challenge", c"CM Challenge In The Menu Bar", Now, false;
        CareerGoals, "career_goals", c"Career Goals In CM Challenge", Now, false;
        Coach, "coach", c"Coach In The Menu Bar (Needs A Claude Key)", Now, false;
    }
}

/// The options the file has a line for.
static IN_FILE: [AtomicBool; LIST.len()] = [const { AtomicBool::new(false) }; LIST.len()];

/// How much of the background picture shows through a panel, in percent.
static PICTURE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(30);

pub fn picture_percent() -> u32 {
    PICTURE.load(Relaxed)
}

pub fn set_picture_percent(v: u32) {
    PICTURE.store(v.min(100), Relaxed);
    write();
}

#[inline]
pub fn on(o: Opt) -> bool {
    value(o as usize)
}

pub fn value(k: usize) -> bool {
    VALUES[k].load(Relaxed)
}

fn file() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("cm0102-options.txt")
}

/// Switches on an option that the game's exe has as a change of its own, unless the options file says something else.
pub fn default_on(o: Opt) {
    if !IN_FILE[o as usize].load(Relaxed) {
        VALUES[o as usize].store(true, Relaxed);
    }
}

/// The options file's text into the list; an unknown key or a line that is not `key=0|1` is left out.
fn read(text: &str) {
    if let Some(v) = text.lines().find_map(|l| l.trim().strip_prefix("background_opacity=")?.trim().parse::<u32>().ok()) {
        PICTURE.store(v.min(100), Relaxed);
    }
    for (key, v) in text.lines().filter_map(|l| l.trim().split_once('=')) {
        if let (Some(k), "0" | "1") = (LIST.iter().position(|e| e.key == key.trim()), v.trim()) {
            VALUES[k].store(v.trim() == "1", Relaxed);
            IN_FILE[k].store(true, Relaxed);
        }
    }
}

fn text() -> String {
    let list: String = LIST.iter().enumerate().map(|(k, e)| format!("{}={}\r\n", e.key, value(k) as u8)).collect();
    format!("{list}background_opacity={}\r\n", picture_percent())
}

/// Reads the options file, before anything of the game runs; without one, the defaults.
pub fn load() {
    // a failure inside the core ends the game: where it was goes into the log first
    std::panic::set_hook(Box::new(|what| crate::registro::linha(&format!("panic: {what}"))));
    if let Ok(t) = std::fs::read_to_string(file()) {
        read(&t);
    }
    crate::tweaks::load();
}

/// The screen sizes to choose from.
pub const SIZES: [(i32, i32); 14] = [(800, 600), (1024, 768), (1280, 720), (1280, 800), (1366, 768), (1440, 900), (1600, 900),
    (1680, 1050), (1920, 1080), (1920, 1200), (2560, 1440), (2560, 1600), (3440, 1440), (3840, 2160)];

/// The game's own layout that fits a size best by its shape: 800 x 600, 1680 x 1050 or 1920 x 1080.
fn layout(w: i32, h: i32) -> (i32, i32) {
    match w * 100 / h {
        ..=140 => (800, 600),
        ..=170 => (1680, 1050),
        _ => (1920, 1080),
    }
}

/// The three layouts and their names. Host and client of a network game need the same one (the host sends every place on
/// the screen); the window's size may differ.
pub const LAYOUTS: [((i32, i32), &str); 3] = [((800, 600), "4:3"), ((1680, 1050), "16:10"), ((1920, 1080), "Wide")];

/// The name of the layout that size `k` of `SIZES` takes.
pub fn layout_name(k: usize) -> &'static str {
    LAYOUTS.iter().find(|l| l.0 == layout(SIZES[k].0, SIZES[k].1)).map_or("", |l| l.1)
}

/// The number in `LAYOUTS` of the layout on the screen.
pub fn running_layout() -> usize {
    LAYOUTS.iter().position(|l| l.0 == cm0102_base::hd::frame_size()).unwrap_or(0)
}

/// The layout that the next start takes.
fn next_layout() -> (i32, i32) {
    if on(Opt::Resolution1680) { (1680, 1050) } else if on(Opt::Resolution1080) { (1920, 1080) } else { (800, 600) }
}

/// The screen size as the box shows it, and whether it waits for a restart (another layout than the one on the screen).
pub fn screen_size() -> ((i32, i32), bool) {
    let waits = next_layout() != cm0102_base::hd::frame_size();
    let size = if waits { crate::apresentacao::chosen_size() } else { crate::apresentacao::window_size() };
    (size.unwrap_or(next_layout()), waits)
}

/// The player chooses screen size `k` of `SIZES`: the window at once when the layout stays, else after a restart.
pub unsafe fn set_screen_size(k: usize) {
    let (w, h) = SIZES[k];
    let l = layout(w, h);
    VALUES[Opt::Resolution1080 as usize].store(l.0 == 1920, Relaxed);
    VALUES[Opt::Resolution1680 as usize].store(l.0 == 1680, Relaxed);
    write();
    crate::apresentacao::choose_size(w, h, l == cm0102_base::hd::frame_size());
}

/// Switches option `k` and writes the file.
pub fn set(k: usize, v: bool) {
    VALUES[k].store(v, Relaxed);
    // one screen size at a time; both off is 800 x 600
    let sizes = [Opt::Resolution1080 as usize, Opt::Resolution1680 as usize];
    if v && sizes.contains(&k) {
        VALUES[sizes[(sizes[0] == k) as usize]].store(false, Relaxed);
    }
    write();
}

fn write() {
    if let Err(e) = std::fs::write(file(), text()) {
        crate::registro::linha(&format!("options: {} not written: {}", file().display(), e));
    }
}

#[cfg(test)]
#[test]
fn layouts_of_the_sizes() {
    let of = |w: i32| SIZES.iter().filter(|s| layout(s.0, s.1).0 == w).count();
    assert_eq!((of(800), of(1680), of(1920)), (2, 5, 7));
    assert!(LAYOUTS.iter().all(|&((w, h), _)| SIZES.contains(&(w, h)) && layout(w, h) == (w, h)));
    assert_eq!((layout_name(0), layout_name(7), layout_name(12)), ("4:3", "16:10", "Wide"));
}

#[cfg(test)]
#[test]
fn file_round_trip() {
    read("hide_private_bids=1\r\nresolution_1080 = 0\nunknown=1\nno_english_foreign_limit=yes\n");
    assert!(on(Opt::HidePrivateBids) && !on(Opt::Resolution1080) && !on(Opt::NoEnglishForeignLimit));
    let t = text();
    read(&t.replace("=1", "=0"));
    assert!(!on(Opt::HidePrivateBids));
    read(&t);
    assert_eq!(t, text());
    let mut keys: Vec<_> = LIST.iter().map(|e| e.key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), LIST.len());
}
