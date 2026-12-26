use super::*;

// Routines that a patched exe may have changed, called at their address in the game: the exe's own version where
// it differs, else the Rust one (the address jumps to it). Calling the Rust routine by name would skip the exe's changes.
#[allow(clippy::too_many_arguments)]
pub(crate) mod by_address {
    use super::*;

    #[inline(always)]
    pub(crate) unsafe fn init(a0: usize, a1: usize, a2: usize, a3: u32, a4: i32, a5: i32, a6: i32, a7: i32, a8: u32, a9: usize, a10: u32, a11: usize, a12: u32, a13: u32, a14: u32) {
        let f: unsafe extern "thiscall" fn(usize, usize, usize, u32, i32, i32, i32, i32, u32, usize, u32, usize, u32, u32, u32) = core::mem::transmute(0x402ac0usize);
        f(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14)
    }

    #[inline(always)]
    pub(crate) unsafe fn area_layout(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x403350usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn award_manager_load(a0: usize, a1: usize) -> u32 {
        let f: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(0x413fe0usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn club_history_get_current_league_record(a0: usize, a1: *mut u8, a2: *mut i32, a3: *mut usize, a4: u32) -> u32 {
        let f: unsafe extern "C" fn(usize, *mut u8, *mut i32, *mut usize, u32) -> u32 = core::mem::transmute(0x444190usize);
        f(a0, a1, a2, a3, a4)
    }

    #[inline(always)]
    pub(crate) unsafe fn find_club_badge_picture_path(a0: usize, a1: usize) -> i32 {
        let f: unsafe extern "C" fn(usize, usize) -> i32 = core::mem::transmute(0x460450usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn comp_screens_draw_history_winners_tab(a0: usize, a1: i32, a2: i32) {
        let f: unsafe extern "C" fn(usize, i32, i32) = core::mem::transmute(0x4991f0usize);
        f(a0, a1, a2)
    }

    #[inline(always)]
    pub(crate) unsafe fn staff_can_take_job(a0: u32, a1: usize) -> u32 {
        let f: unsafe extern "stdcall" fn(u32, usize) -> u32 = core::mem::transmute(0x4cb990usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn contract_screens_offer_contract_to_staff(a0: usize, a1: usize, a2: u32, a3: u32) {
        let f: unsafe extern "C" fn(usize, usize, u32, u32) = core::mem::transmute(0x4dd0f0usize);
        f(a0, a1, a2, a3)
    }

    #[inline(always)]
    pub(crate) unsafe fn database_generate_extra_non_playing_staff() -> u32 {
        let f: unsafe extern "C" fn() -> u32 = core::mem::transmute(0x527240usize);
        f()
    }

    #[inline(always)]
    pub(crate) unsafe fn database_get_language_name(a0: u32) -> usize {
        let f: unsafe extern "C" fn(u32) -> usize = core::mem::transmute(0x53cee0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn nation_get_english_name(a0: usize) -> usize {
        let f: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x5453f0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn comp_get_english_name(a0: usize) -> usize {
        let f: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x5455a0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn club_get_english_short_name(a0: usize) -> usize {
        let f: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x545770usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn discipline_create_rule_sets(a0: usize, a1: u32) {
        let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(0x55d420usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn display_clear_screen_once(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x55f2c0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn create_default_table(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x58dd50usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn get_wealth_band(a0: usize) -> u8 {
        let f: unsafe extern "thiscall" fn(usize) -> u8 = core::mem::transmute(0x5986b0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn finance_get_days_to_season_start(a0: usize, a1: usize, a2: *mut u32) -> i32 {
        let f: unsafe extern "thiscall" fn(usize, usize, *mut u32) -> i32 = core::mem::transmute(0x59b4c0usize);
        f(a0, a1, a2)
    }

    #[inline(always)]
    pub(crate) unsafe fn find_screen_non_players_input(a0: u32) -> u32 {
        let f: unsafe extern "C" fn(u32) -> u32 = core::mem::transmute(0x5a4950usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn find_screen_players_input(a0: u32) -> u32 {
        let f: unsafe extern "C" fn(u32) -> u32 = core::mem::transmute(0x5a4c00usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn find_fixtures(a0: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: usize, a7: u32, a8: u32, a9: u32) -> u32 {
        let f: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, usize, u32, u32, u32) -> u32 = core::mem::transmute(0x5acbe0usize);
        f(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9)
    }

    #[inline(always)]
    pub(crate) unsafe fn scan_fixtures(a0: usize, a1: *mut i16, a2: *mut i16, a3: *mut u8, a4: u32, a5: i32, a6: i32, a7: i32, a8: i32, a9: i32, a10: u32, a11: u32, a12: u32, a13: u32, a14: usize, a15: u32, a16: u32, a17: u32, a18: u32) -> u32 {
        let f: unsafe extern "thiscall" fn(usize, *mut i16, *mut i16, *mut u8, u32, i32, i32, i32, i32, i32, u32, u32, u32, u32, usize, u32, u32, u32, u32) -> u32 = core::mem::transmute(0x5acee0usize);
        f(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18)
    }

    #[inline(always)]
    pub(crate) unsafe fn get_club_first_fixture_year(a0: usize, a1: usize) -> u16 {
        let f: unsafe extern "thiscall" fn(usize, usize) -> u16 = core::mem::transmute(0x5aee40usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn build_international_date_table(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x5ca4f0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn init_banned_nation_pairs(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x5cc2d0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn circle_plot_points(a0: usize, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: u32, a8: usize) {
        let f: unsafe extern "C" fn(usize, i32, i32, i32, i32, i32, i32, u32, usize) = core::mem::transmute(0x5e7aa0usize);
        f(a0, a1, a2, a3, a4, a5, a6, a7, a8)
    }

    #[inline(always)]
    pub(crate) unsafe fn init_default_table(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x5f9970usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn set_key_ids() -> u32 {
        let f: unsafe extern "C" fn() -> u32 = core::mem::transmute(0x601a40usize);
        f()
    }

    #[inline(always)]
    pub(crate) unsafe fn match_performance(a0: usize, a1: u8) {
        let f: unsafe extern "thiscall" fn(usize, u8) = core::mem::transmute(0x6eecb0usize);
        f(a0, a1)
    }

    #[inline(always)]
    pub(crate) unsafe fn player_setup_apply_line(a0: usize, a1: usize, a2: u32, a3: u32) -> u8 {
        let f: unsafe extern "C" fn(usize, usize, u32, u32) -> u8 = core::mem::transmute(0x7a3a10usize);
        f(a0, a1, a2, a3)
    }

    #[inline(always)]
    pub(crate) unsafe fn can_clubs_field_reserve_sides(a0: usize, a1: usize, a2: u32) -> u32 {
        let f: unsafe extern "thiscall" fn(usize, usize, u32) -> u32 = core::mem::transmute(0x7e6ba0usize);
        f(a0, a1, a2)
    }

    #[inline(always)]
    pub(crate) unsafe fn handle_player_accepted_terms(a0: usize, a1: usize, a2: i32, a3: usize, a4: u32, a5: u32) {
        let f: unsafe extern "thiscall" fn(usize, usize, i32, usize, u32, u32) = core::mem::transmute(0x8c2180usize);
        f(a0, a1, a2, a3, a4, a5)
    }

    #[inline(always)]
    pub(crate) unsafe fn find_next_window_open_date(a0: usize, a1: usize, a2: usize) {
        let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(0x8cf470usize);
        f(a0, a1, a2)
    }

    #[inline(always)]
    pub(crate) unsafe fn setup_transfer_rules(a0: usize) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(0x8d26b0usize);
        f(a0)
    }

    #[inline(always)]
    pub(crate) unsafe fn transfer_rules_can_make_offer(a0: usize, a1: usize, a2: usize, a3: usize, a4: *mut u16) -> u32 {
        let f: unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32 = core::mem::transmute(0x8e8800usize);
        f(a0, a1, a2, a3, a4)
    }

}
