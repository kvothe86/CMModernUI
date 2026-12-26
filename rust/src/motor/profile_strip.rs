use super::*;

// The strip on top of a profile (option `ProfileStrip`): his flag, then birth, age, nationality, wage, contract, value
// and internationals, instead of the line "Born 18.8.08 (Age 18). Belgian.". They are widgets of the screen, so a
// network client gets them from the host like the rest.

/// Adds the strip at `y` (0x1e high, the line's place); the first 0x18 units are left for the view button.
pub(crate) unsafe fn profile_strip(s: Staff, y: usize) {
    let print: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text = || [0u8; 0xc8];
    let ptr = |b: &mut [u8; 0xc8]| b.as_mut_ptr() as usize;
    let date = |at: usize, b: &mut [u8; 0xc8]| {
        date_get_numeric_date_string(at as *const GameDate, b.as_mut_ptr() as usize, 0xc8, 0xff);
    };
    let (mut born, mut age, mut nationality, mut wage, mut expires, mut value, mut caps) = (text(), text(), text(), text(), text(), text(), text());

    if read_u16(s.addr() + staff::DATE_OF_BIRTH_YEAR) == 1900 {
        print(ptr(&mut born), c"%d".as_ptr() as usize, read_u16(s.addr() + staff::YEAR_OF_BIRTH) as i32); // only the year is known
    } else {
        date(s.addr() + staff::DATE_OF_BIRTH, &mut born);
    }
    print(ptr(&mut age), c"%d".as_ptr() as usize, s.age() as i8 as i32);
    profile_screen_nationality(s.addr(), &mut nationality, &mut text());
    let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), s));
    if !contract.is_null() {
        exe::staff_contract_format_wage_text(contract, ptr(&mut wage), 2, 2);
        date(contract.addr() + contract::CONTRACT_EXPIRES, &mut expires);
    }
    if s.player().addr() != 0 {
        let amount = exe::cash_get_display_amount(&(s.value() as u32), 6);
        exe::cash_format_money(ptr(&mut value), 0xc8, amount, 6);
    }
    print(ptr(&mut caps), c"%d / %d".as_ptr() as usize, s.int_apps() as i32, s.int_goals() as i32);

    profile_area(0x6e, y, 0x30c, y + 0x1e, 1, 0, 1, 0, 2, 0, usize::MAX);
    let nation = s.nation().addr();
    let team = if nation != 0 { exe::database_get_national_team(nation) as usize } else { 0 };
    if nation != 0 {
        let mut flag = text();
        print(ptr(&mut flag), c"flag:%s".as_ptr() as usize, nation + 4);
        picture_item([0x86, y + 3, 0x9e, y + 0x1b], ptr(&mut flag));
    }
    let weights = [12u8, 6, 14, 20, 14, 16, 14];
    let table = profile_area(0xa2, y + 1, 0x30c, y + 0x1d, 7, weights.as_ptr() as usize, 2, 0, 1, 0, usize::MAX);
    let fields = [(c"Born", born), (c"Age", age), (c"Nationality", nationality), (c"Wage", wage), (c"Contract Ends", expires), (c"Value", value),
        (c"Caps / Goals", caps)];
    // (gold heads over light values in the calm look, as in the panels below)
    let (dim, gold) = (colour_word(G_GUI_COLOUR_PALE_GREY), colour_word(G_GUI_COLOUR_YELLOW));
    let (head_ink, ink) = if on(Opt::CalmLook) && on(Opt::ModernLook) { (gold, dim) } else { (dim, gold) };
    for (col, (head, mut text)) in fields.into_iter().enumerate() {
        if text[0] == 0 {
            text[0] = b'-';
        }
        profile_cell(table, col, 0, 0, 0, 0xc, 1, head_ink, head.as_ptr() as usize);
        if col == 2 && team != 0 {
            profile_cell_button(table, col, 1, 0, 0, 0xc, 2, ink, ptr(&mut text), 0x7d5, team);
        } else {
            profile_cell(table, col, 1, 0, 0, 0xc, 2, ink, ptr(&mut text));
        }
    }
}
