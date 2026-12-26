use super::*;

/// Person -> club of their contract (get_contract, result stored in G_CONTRACT_LOOKUP_RESULT); 0 with no contract or a
/// type-5 contract (+0x35 & 0x3f).
pub(crate) unsafe fn contract_club_excluding_type5(person: usize) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (transfer_manager_club_by_id(c.club())).addr() }
}

/// Finds the slot for an offer in pointer vector `v` (capacity `cap`; the slots from `lidas` on count as empty: the
/// vector that has just grown), and the rival offer; returns (slot, rival).
///
/// The slot of `inicial` (the lowest free slot stored at `+0x85e`), otherwise the first empty one; an offer from the
/// same buyer for the same target gives its slot; the first offer from another buyer for the target is the rival. It
/// stops at the empty slot once it has counted the `conta` offers or when it is the first offer for the target.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn find_offer_slot_and_rival(v: usize, lidas: i32, cap: i32, count: i32, target: usize, buyer: usize, initial: i32, first: bool) -> (i32, i32) {
    let (mut vaga, mut rival, mut contadas) = (initial, -1i32, 0i32);
    let mut i = 0i32;
    while i < cap {
        let e = Offer(if i < lidas { read_usize(v + 4 * i as usize) } else { 0 });
        if !e.is_null() {
            contadas += 1;
            if e.target_staff_id() == target {
                if e.buyer_club_id() == buyer {
                    covered!("cqf_1 same slot");
                    vaga = i; // cqf1: the offer slot of the same buyer
                } else if rival == -1 {
                    rival = i;
                }
            }
        } else {
            if vaga == -1 {
                vaga = i;
            }
            if contadas == count || first {
                break;
            }
        }
        i += 1;
    }
    (vaga, rival)
}

/// Shows transfer_manager.cpp's "Memory Allocation Error" box with version, file, line and text (sprintf into 0xae24d0,
/// translated title/body, GUI message box).
pub(crate) unsafe fn show_out_of_memory_box(row: u32, text: usize) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32, usize) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(0xa8d514, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
    let s = version(nome.as_mut_ptr(), ext.as_mut_ptr(), row, text);
    format(0xae24d0, 0x9a8120, s, nome.as_ptr(), ext.as_ptr(), row, text);
    translate(0xae28bc, 0x9a8108);
    translate(0xae26c4, 0x9a7ff8, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bc, 0xae26c4, 0);
}

/// Adds a transfer offer: puts the offer in an array slot (the stored one, the same buyer's for the same target or the
/// first empty one; grows by 50 when full), copies the fields, gives the serial number, links rival offers for the
/// player, schedules the answer (28 days with a human, otherwise the reply deadline) and posts the news. Ret 8; SEH
/// frame with no destructor on the normal path (only the `new` of the offer and of the lists):
/// `TRANSFER_MANAGER::add_transfer_offer(offer, terms)`. The lowest stored free slot (`lowest_free_slot()`) is read and
/// set back to −1; an offer with no fee (`fee()` = 0) loses `instalments()`. Vector full (`offer_count()` =
/// `offer_capacity()`): grows by 50 (calloc `exe::crt_calloc` the first time, otherwise realloc `exe::crt_realloc` with
/// the 50 new ones zeroed; out of memory, the box (line 0x4d2) and the game ends). The slot
/// (`find_offer_slot_and_rival`); none: the "Error" box (line 0x511) and nothing. The slot's old offer is removed
/// (`remove_offer`); a new one (`exe::crt_operator_new` of 0x41 bytes, `exe::new_transfer_offer`) receives a copy of
/// the fields (the date `offer::DUE_DATE` through `exe::date_operator_3d`, the low nibble of `offer::COMPLETION_TIMING`
/// and of `offer::OFFER_KIND`), the slot index (`offer::SLOT_INDEX`, also in the incoming offer),
/// `offer::NEGOTIATION_INDEX` = −1, `offer::STATUS` and `offer::TERMS_STATE` zeroed, `offer::PLAYER_AWARE` 2 becomes 1,
/// and the serial number (`offer::SERIAL` = `next_serial()`, which goes up; also in the incoming one). With an exchange
/// (`exchange_players()`), a new list (`exe::new_llist`) with a copy of the exchange (`exe::llist_copy_from`). With a
/// rival, the slot joins the rival's list of offers for the player (+0, `exe::llist_add_tail`), or a new one with the
/// rival and it. The deadline: with `pre_contract()`, status 7 and 28 days if the buyer is human
/// (`exe::human_manager_is_human_club` with 0, 1, 0, 0), otherwise nothing; without `pre_contract()`, 28 days if the
/// seller (the club of the target's contract) is human, otherwise the reply deadline (`get_offer_response_delay`),
/// scheduled (`schedule_offer`) if it gives days or slices. The news: loan offered (`post_loan_offer_news` with the
/// terms) or offer made (`post_offer_made_news`). The target's 8-byte record (`person_flags()`): bit 0 of +0 and
/// `person_transfer_record::OFFER_COUNT` goes up; +2 of each exchange player goes up. A human buyer and a target with a
/// player sheet (`player()`): `exe::scout_manager_add_to_shortlist` (`G_SCOUT_MANAGER`, target, 0).
/// Original: `TRANSFER_MANAGER::add_transfer_offer` (0x8be300, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_transfer_offer(this: usize, offer: usize, terms: u32) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let exit: unsafe extern "C" fn(i32) -> ! = core::mem::transmute(FN_CRT_EXIT);

    let target = offer.target_staff_id();
    let buyer = offer.buyer_club_id();
    let initial = (this.lowest_free_slot() as usize) as i32;
    this.set_lowest_free_slot((u32::MAX as usize) as i32);
    let first = read_u8(this.person_flags().wrapping_add(target.wrapping_mul(8)) + 1) == 0;
    if offer.fee() == 0 {
        offer.set_instalments(0);
    }
    if this.offer_count() == this.offer_capacity() {
        let cap = (this.offer_capacity() as u32).wrapping_add(0x32);
        this.set_offer_capacity(cap as usize);
        if read_usize(this.addr()) == 0 {
            write_usize(this.addr(), exe::crt_calloc(cap, 4));
        } else {
            let p = exe::crt_realloc(read_usize(this.addr()), cap.wrapping_mul(4));
            write_usize(this.addr(), p);
            if p == 0 {
                show_out_of_memory_box(0x4d2, 0xa8e940);
                write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
                exe::game_fatal_cleanup();
                exe::shared_noop_ret0_5a8f60();
                exit(-1);
            }
            core::ptr::write_bytes((p + 4 * cap as usize - 200) as *mut u32, 0, 0x32);
        }
    }
    let cap = this.offer_capacity() as i32;
    let (slot_k, rival) = find_offer_slot_and_rival(read_usize(this.addr()), cap, cap, this.offer_count() as i32, target, buyer, initial, first);
    if slot_k == -1 {
        show_error_at(0xa8d514, 0x511);
        return;
    }
    let slot = |k: i32| read_usize(this.addr()).wrapping_add(4 * k as usize);
    let old = read_usize(slot(slot_k));
    if old != 0 {
        exe::transfer_manager_remove_offer(this, old);
    }
    let mem = exe::crt_operator_new(0x41);
    let new = if mem != 0 { exe::new_transfer_offer(mem) } else { 0 };
    ADDING_OFFER.fetch_add(1, Relaxed);
    write_usize(slot(slot_k), new);
    this.set_offer_count(this.offer_count().wrapping_add(1));
    let o = read_usize(slot(slot_k));
    for k in [0usize, 4, 8, 0xc] {
        write_usize(o + k, read_usize(offer.addr() + k));
    }
    write_u8(o + offer::TERMS_STATE, offer.terms_state());
    write_u8(o + offer::JOB_TYPE, offer.job_type());
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(o + offer::DUE_DATE, (tmp.as_mut_ptr()) as usize, offer.addr() + offer::DUE_DATE);
    write_u8(o + offer::DUE_SLICE, offer.due_slice());
    write_usize(o + offer::FEE, offer.fee());
    write_u8(o + offer::OFFER_TYPE, offer.offer_type());
    for k in [0x20usize, 0x24, 0x28] {
        write_usize(o + k, read_usize(offer.addr() + k));
    }
    for k in [0x2cusize, 0x2d, 0x2e, 0x2f] {
        write_u8(o + k, read_u8(offer.addr() + k));
    }
    write_u8(o + offer::COMPLETION_TIMING, (offer.completion_timing() & 0xf) | (read_u8(o + offer::COMPLETION_TIMING) & 0xf0));
    write_usize(o + offer::OFFER_KIND, (offer.offer_kind() & 0xf) | (read_usize(o + offer::OFFER_KIND) & !0xf));
    write_usize(o + offer::APPEARANCE_FEE, offer.appearance_fee());
    write_u8(o + offer::APPEARANCE_GAMES, offer.appearance_games());
    write_usize(o + offer::INTERNATIONAL_FEE, offer.international_fee());
    write_u8(o + offer::INTERNATIONAL_GAMES, offer.international_games());
    write_u8(o + offer::SELL_ON_PERCENT, offer.sell_on_percent());
    write_u8(o + offer::INSTALMENTS, offer.instalments());
    write_usize(read_usize(slot(slot_k)) + offer::SLOT_INDEX, slot_k as u32 as usize);
    offer.set_slot_index(slot_k as u32 as usize);
    write_usize(read_usize(slot(slot_k)) + offer::NEGOTIATION_INDEX, u32::MAX as usize);
    write_u8(read_usize(slot(slot_k)) + offer::STATUS, 0);
    write_u8(read_usize(slot(slot_k)) + offer::TERMS_STATE, 0);
    let o = read_usize(slot(slot_k));
    if read_u8(o + offer::PLAYER_AWARE) == 2 {
        write_u8(o + offer::PLAYER_AWARE, 1);
    }
    write_usize(read_usize(slot(slot_k)) + offer::SERIAL, this.next_serial());
    offer.set_serial(read_usize(read_usize(slot(slot_k)) + offer::SERIAL));
    this.set_next_serial(this.next_serial().wrapping_add(1));
    if !offer.exchange_players().is_null() {
        let mem = exe::crt_operator_new(0xe);
        let l = if mem != 0 { exe::new_llist(mem) } else { 0 };
        write_usize(read_usize(slot(slot_k)) + 4, l);
        exe::llist_copy_from(read_usize(read_usize(slot(slot_k)) + 4), offer.exchange_players());
    }
    if rival != -1 { // cqf1: the rival links the offers
        // the lists copy the 4 bytes of the index (the original passes the address of the stack variables)
        let (vaga_l, rival_l) = (slot_k, rival);
        covered!("cqf_1 rival offers linked");
        let list = read_usize(read_usize(slot(rival)));
        if list != 0 {
            (exe::llist_add_tail(list, (&vaga_l) as *const i32 as usize, 4) as u32); // cqf1: the slot in the list of the rival
            write_usize(read_usize(slot(slot_k)), read_usize(read_usize(slot(rival))));
        } else {
            let mem = exe::crt_operator_new(0xe);
            let l = if mem != 0 { exe::new_llist(mem) } else { 0 };
            (exe::llist_add_tail(l, (&rival_l) as *const i32 as usize, 4) as u32);
            (exe::llist_add_tail(l, (&vaga_l) as *const i32 as usize, 4) as u32);
            write_usize(read_usize(slot(rival)), l);
            write_usize(read_usize(slot(slot_k)), l);
        }
    }
    let seller = contract_club_excluding_type5((transfer_manager_staff_by_id(target)).addr());
    // simplification: the two dwords the original pushes to 0x8c6220 have only the low byte written (the rest is leftover from the
    // stack); 0x8c6220 reads the bytes (days as u8, slices as u8)
    let (mut dias, mut fatias) = (0u8, 0u8);
    let agenda = if offer.pre_contract() != 0 {
        let h = exe::human_manager_is_human_club((transfer_manager_club_by_id(buyer)).addr(), 0, (1) as u8 as u32, (0) as usize as u32, 0);
        write_u8(read_usize(slot(slot_k)) + offer::STATUS, 7);
        if h != 0 {
            dias = 0x1c;
            true
        } else {
            false
        }
    } else if seller != 0 && exe::human_manager_is_human_club(seller, 0, (1) as u8 as u32, (0) as usize as u32, 0) != 0 {
        dias = 0x1c;
        true
    } else {
        exe::transfer_manager_get_offer_response_delay(this, read_usize(slot(slot_k)), &mut dias, &mut fatias);
        dias != 0 || fatias != 0
    };
    if agenda {
        covered!("cqf_1 schedule by deadline");
        exe::transfer_manager_schedule_offer(this, read_usize(slot(slot_k)), dias as u32, fatias as u32); // cqf1: the offer deadline
    }
    let o = read_usize(slot(slot_k));
    if read_u8(o + offer::OFFER_TYPE) == 1 {
        exe::transfer_manager_post_loan_offer_news(this, o, terms);
    } else {
        exe::transfer_manager_post_offer_made_news(this, o);
    }
    let reg = this.person_flags().wrapping_add(offer.target_staff_id().wrapping_mul(8));
    write_u8(reg, read_u8(reg) | 1);
    let reg = this.person_flags().wrapping_add(offer.target_staff_id().wrapping_mul(8));
    write_u8(reg + person_transfer_record::OFFER_COUNT, read_u8(reg + person_transfer_record::OFFER_COUNT).wrapping_add(1));
    ADDING_OFFER.fetch_sub(1, Relaxed);
    let swap = offer.exchange_players();
    if !swap.is_null() {
        swap.set_cursor(swap.head());
        let mut n = exe::llist_get_next(offer.exchange_players());
        while n != 0 {
            let r = this.person_flags().wrapping_add(read_usize(n).wrapping_mul(8)) + 2;
            write_u8(r, read_u8(r).wrapping_add(1));
            n = exe::llist_get_next(offer.exchange_players());
        }
    }
    if exe::human_manager_is_human_club((transfer_manager_club_by_id(offer.buyer_club_id())).addr(), 0, (1) as u8 as u32, (0) as usize as u32, 0) != 0 {
        let p = transfer_manager_staff_by_id(offer.target_staff_id());
        if p.player().addr() != 0 {
            exe::scout_manager_add_to_shortlist(read_usize(G_SCOUT_MANAGER), p, 0);
        }
    }
}

/// Offer status (+0x2c) is 2, 3, 4, 0x10, 0x14, or 0xf with +0x2e >= 3 (the test that lets the under-offer mark be
/// cleared).
pub(crate) unsafe fn is_offer_settled(e: Offer) -> bool {
    match e.status() {
        2 | 3 | 0x14 | 0x10 | 4 => true,
        0xf => e.response_round() >= 3,
        _ => false,
    }
}

/// Screens only: the club accepts the loan request; the contract decision, the news, and without agreement status 0xf,
/// the shortlists, the 10-day scheduling and bit 0 of the player record. Ret 8:
/// `TRANSFER_MANAGER::accept_loan_offer(slot, mark)`, only from the transfer screen (0x8ef1e0) and the news
/// (`exe::newsitem_auto_respond`). With `mark`, `offer::PLAYER_AWARE` = 1. The contract decision
/// (`schedule_decision_for_transfer` on `G_CONTRACT_MANAGER`), status 8 and the offer-accepted news
/// (`post_offer_accepted_news`); decision 0: nothing more. Otherwise the refusal-to-move news
/// (`post_player_rejects_move_news` with 0), status 0xf with `offer::RESPONSE_ROUND` = 3, the player leaves the buyer's
/// scouting lists (`clear_bid_markers_for_player`) and each exchange player those of the seller (the club of the
/// player's contract), and the offer is scheduled for 10 days (`schedule_offer`). If it and all offers for the player
/// (+0) are settled (`is_offer_settled`), bit 0 of the player's 8-byte record (`person_flags()`) is cleared.
/// Original: `TRANSFER_MANAGER::accept_loan_offer` (0x8c0660, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn accept_loan_offer(this: usize, slot: *mut usize, mark: u32) {
    let this = TransferManagerFields(this);
    covered!("cqf_1 accept loan");
    if mark != 0 {
        write_u8(*slot + offer::PLAYER_AWARE, 1);
    }
    let d = exe::contract_manager_schedule_decision_for_transfer(read_usize(G_CONTRACT_MANAGER), *slot);
    write_u8(*slot + offer::STATUS, 8);
    exe::transfer_manager_post_offer_accepted_news(this, *slot);
    if d == 0 {
        return;
    }
    exe::transfer_manager_post_player_rejects_move_news(this, *slot, 0);
    write_u8(*slot + offer::STATUS, 0xf);
    write_u8(*slot + offer::RESPONSE_ROUND, 3);
    let o = *slot;
    let player = transfer_manager_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID));
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let seller = if !c.is_null() { transfer_manager_club_by_id(c.club()) } else { Club(0) };
    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), transfer_manager_club_by_id(read_usize(o + offer::BUYER_CLUB_ID)), player);
    let swap = Llist(read_usize(o + offer::EXCHANGE_PLAYERS));
    if !swap.is_null() {
        swap.set_cursor(swap.head());
        let mut n = exe::llist_get_next(read_usize(o + offer::EXCHANGE_PLAYERS));
        while n != 0 {
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), seller, transfer_manager_staff_by_id(read_usize(n)));
            n = exe::llist_get_next(read_usize(o + offer::EXCHANGE_PLAYERS));
        }
    }
    exe::transfer_manager_schedule_offer(this, *slot, 10, 0);
    let o = *slot;
    if !is_offer_settled(Offer(o)) {
        return;
    }
    let list = Llist(read_usize(o));
    if !list.is_null() {
        list.set_cursor(list.head());
        let mut n = exe::llist_get_next(read_usize(o));
        while n != 0 {
            if !is_offer_settled(Offer(read_usize(read_usize(this.addr()).wrapping_add(4 * read_usize(n))))) {
                return;
            }
            n = exe::llist_get_next(read_usize(o));
        }
    }
    let r = this.person_flags().wrapping_add(read_usize(o + offer::TARGET_STAFF_ID).wrapping_mul(8));
    if read_u8(r) & 1 != 0 {
        write_u8(r, read_u8(r) & 0xfe);
    }
}

/// If the offer and every other offer for the same player (its list at +0) are settled, clears bit 0 of the player's
/// 8-byte flags record in [this+0x86e].
pub(crate) unsafe fn clear_under_offer_mark(this: TransferManagerFields, offer: Offer) {
    if !is_offer_settled(offer) {
        return;
    }
    let list = Llist(read_usize(offer.addr()));
    if !list.is_null() {
        list.set_cursor(list.head());
        let mut n = exe::llist_get_next(read_usize(offer.addr()));
        while n != 0 {
            if !is_offer_settled(Offer(read_usize(read_usize(this.addr()).wrapping_add(4 * read_usize(n))))) {
                return;
            }
            n = exe::llist_get_next(read_usize(offer.addr()));
        }
    }
    let r = this.person_flags().wrapping_add(offer.target_staff_id().wrapping_mul(8));
    if read_u8(r) & 1 != 0 {
        write_u8(r, read_u8(r) & 0xfe);
    }
}

/// Finds the nation's transfer rules among the 28 objects at [this+0x8ac] (matching +0xa); None if none.
pub(crate) unsafe fn nation_transfer_rules_opt(this: TransferManagerFields, nation: usize) -> Option<usize> {
    for k in 0..0x1c {
        let p = this.addr() + transfer_manager_fields::TRANSFER_RULES + 4 * k;
        if read_usize(read_usize(p) + transfer_rules::NATION_ID) == nation {
            return Some(read_usize(p));
        }
    }
    None
}

/// Handles a player accepting terms: marks the agreement of the target (or the exchange player); outside loans, the
/// reply news and the offer follow-up; for loans, a squad above 50 or the nation rule refuse, otherwise completes at
/// once (contract, history, numbers, record, status 0x14 in 5 days). Ret 0x14; SEH frame for the local date, without a
/// destructor: `TRANSFER_MANAGER::handle_player_accepted_terms(person, slot, contract, kind, news)`, from the
/// acceptance of a contract (0x4cf413). Slot outside the vector: the "Error" box (0xe0c, 0xe11) and nothing; empty
/// slot: nothing. `response_round` is zeroed. The offer's target accepted: `terms_state` = `terms_state::ACCEPTED` and
/// `job_type` = `kind`; A = the buyer, B = the club of the target's contract (type 5 does not count). Otherwise the
/// person is an exchange player: his node in the exchange (`exchange_players()`) gets 2 and the type (+4, +6); A = the
/// club of the target's contract, B = the buyer (no exchange: box 0xe4d; without the node, nothing found: A and B the
/// original leaves without a value, the copy uses 0). Outside a loan (`offer_type()` ≠ 1): the reply news
/// (`exe::transfer_manager_post_contract_response_news` with A, B, 2 and the offer) and the offer follow-up
/// (`advance_offer_to_club_approval`). On a loan: A's squad (`database_count_club_squad`) + 1 above 50, reason 4;
/// otherwise the rule of A's nation (`club::NATION`) answers (vtable `transfer_rules_vtable::CAN_LOAN_PLAYER` with the
/// buyer and the target) with the reason. With a reason: the refusal
/// (`exe::transfer_manager_post_loan_cancelled_news`), status `offer_status::CANCELLED`, the end
/// (`transfer_manager_close_offer_contract_offers`), the target leaves the buyer's lists and the exchange players those
/// of the club of the target's contract (`clear_bid_markers_for_player`), 5 days (`schedule_offer`) and the mark
/// (`clear_under_offer_mark`). Without a reason, the loan happens at once: the terms
/// (`exe::transfer_manager_post_loan_accepted_news`), the rule of the buyer's nation (vtable +8, or +4 outside a loan),
/// the signed contract (`sign_loan_contract`), the person's `squad_selected_for()` `euro_registration::REGISTERED`
/// becomes `euro_registration::REGISTERED_ON_LOAN`, the history (`add_loan_records`), the scouting list
/// (`is_on_shortlist`/`update_staff_status` with 5), `hold_bans_for_loan`, the numbers (`set_squad_number`,
/// `staff_set_squad_flags`, `club_uses_squad_numbers`/`allocate_squad_number`), `clear_awol`, the record of the past
/// transfer (`add_past_transfer`: the person, the `names::ID` of its `first_name()`, `second_name()` and
/// `common_name()`, the ids of A and B, 0, 2 and today), status `offer_status::COMPLETED` with 5 days, the mark, the
/// end (`transfer_manager_close_offer_contract_offers`) and the person out of the lists
/// (`suspend_clubs_shortlisting_player` with 1).
/// Original: `TRANSFER_MANAGER::handle_player_accepted_terms` (0x8c2180, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn handle_player_accepted_terms(this: usize, person: usize, slot: i32, contract: usize, kind: u32, news: u32) {
    let this = TransferManagerFields(this);
    let person = Staff(person);
    let squad: unsafe extern "C" fn(usize, u32, u32) -> i8 = core::mem::transmute(FN_DATABASE_COUNT_CLUB_SQUAD);
    if slot < 0 {
        show_error_at(0xa8d514, 0xe0c);
        return;
    }
    if slot >= this.offer_capacity() as i32 {
        show_error_at(0xa8d514, 0xe11);
        return;
    }
    let offer = Offer(read_usize(read_usize(this.addr()).wrapping_add(4 * slot as usize)));
    if offer.is_null() {
        return;
    }
    offer.set_response_round(0);
    // a = edi of the original, b = [esp+0x1c]
    let (mut a, mut b) = (0usize, 0usize);
    if read_usize(person.addr()) == offer.target_staff_id() {
        offer.set_terms_state(terms_state::ACCEPTED);
        offer.set_job_type(kind as u8);
        a = (transfer_manager_club_by_id(offer.buyer_club_id())).addr();
        let c = contract_of_staff_cached(person);
        b = if c == 0 || read_u8(c + contract::CONTRACT_TYPE) & 0x3f == 5 { 0 } else { (transfer_manager_club_by_id(read_usize(c + contract::CLUB))).addr() };
    } else if offer.exchange_players().is_null() {
        show_error_at(0xa8d514, 0xe4d);
    } else {
        let swap = offer.exchange_players();
        swap.set_cursor(swap.head());
        let mut n = exe::llist_get_next(offer.exchange_players());
        while n != 0 {
            if read_usize(n) == read_usize(person.addr()) {
                write_u8(n + 4, 2);
                write_u8(n + 6, kind as u8);
                let c = contract_of_staff_cached(Staff((transfer_manager_staff_by_id(offer.target_staff_id())).addr()));
                a = if c != 0 { (transfer_manager_club_by_id(read_usize(c + contract::CLUB))).addr() } else { 0 };
                b = (transfer_manager_club_by_id(offer.buyer_club_id())).addr();
                break;
            }
            n = exe::llist_get_next(offer.exchange_players());
        }
    }
    if offer.offer_type() != 1 {
        // simplification: the reply (2) goes in a dword with leftover high bytes in the original; 0x8d8e90 reads the byte
        exe::transfer_manager_post_contract_response_news(this, person, a, b, 2, offer, 0, news, 0);
        covered!("cqf_2 follow the offer");
        exe::transfer_manager_advance_offer_to_club_approval(this, offer); // cqf2: a oferta segue
        return;
    }
    covered!("cqf_2 loan");
    let mut reason: u32 = 0;
    if (squad(a, 0, 0) as i32) + 1 > 0x32 { // cqf2: o elenco cheio
        reason = 4;
    } else if let Some(r) = nation_transfer_rules_opt(this, read_usize(a + club::NATION)) {
        if r != 0 {
            let can: unsafe extern "thiscall" fn(usize, usize, usize, u32, *mut u32) = core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::CAN_LOAN_PLAYER));
            can(r, (transfer_manager_club_by_id(offer.buyer_club_id())).addr(), (transfer_manager_staff_by_id(offer.target_staff_id())).addr(), 0, &mut reason);
        }
    }
    if reason as u16 != 0 {
        covered!("cqf_2 loan refused");
        exe::transfer_manager_post_loan_cancelled_news(this, offer, reason);
        offer.set_status(offer_status::CANCELLED);
        exe::transfer_manager_close_offer_contract_offers(this, offer);
        let target = transfer_manager_staff_by_id(offer.target_staff_id());
        let c = contract_of_staff_cached(target);
        let owner = if c != 0 { transfer_manager_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) };
        exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), transfer_manager_club_by_id(offer.buyer_club_id()), target);
        let swap = offer.exchange_players();
        if !swap.is_null() {
            swap.set_cursor(swap.head());
            let mut n = exe::llist_get_next(offer.exchange_players());
            while n != 0 {
                exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), owner, transfer_manager_staff_by_id(read_usize(n)));
                n = exe::llist_get_next(offer.exchange_players());
            }
        }
        exe::transfer_manager_schedule_offer(this, offer, 5, 0);
        clear_under_offer_mark(this, offer);
        return;
    }
    covered!("cqf_2 immediate loan");
    exe::transfer_manager_post_loan_accepted_news(this, offer, contract);
    if let Some(r) = nation_transfer_rules_opt(this, read_usize((transfer_manager_club_by_id(offer.buyer_club_id())).addr() + club::NATION)) {
        if r != 0 {
            let k = if offer.offer_type() == 0 { 4 } else { 8 };
            let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(read_usize(read_usize(r) + k));
            f(r, offer.addr());
        }
    }
    exe::contract_manager_sign_loan_contract(read_usize(G_CONTRACT_MANAGER), contract);
    if person.squad_selected_for() == euro_registration::REGISTERED {
        person.set_squad_selected_for(euro_registration::REGISTERED_ON_LOAN);
    }
    exe::staff_records_add_loan_records(read_usize(G_STAFF_RECORDS), person, b, a);
    if exe::shortlist_manager_is_on_shortlist(this.shortlist_manager(), person, a) != 0 {
        (exe::shortlist_manager_update_staff_status(this.shortlist_manager(), person, a, 5, 0) as usize);
    }
    exe::discipline_hold_bans_for_loan(read_usize(G_DISCIPLINE), transfer_manager_staff_by_id(offer.target_staff_id()));
    exe::squad_manager_set_squad_number(read_usize(G_SQUAD_MANAGER), transfer_manager_staff_by_id(offer.target_staff_id()), a, 0);
    exe::staff_set_squad_flags(person, 1);
    if exe::human_manager_is_human_club(a, 0, (1) as u32, (0) as u32, 0) == 0 && exe::squad_manager_club_uses_squad_numbers(read_usize(G_SQUAD_MANAGER), a, 0) != 0 {
        exe::squad_manager_allocate_squad_number(read_usize(G_SQUAD_MANAGER), a, person);
    }
    exe::awol_clear_awol(read_usize(G_AWOL), person);
    // the past transfer record, 0x25 bytes: +0 the person, +4/+8/+0xc the +0x33 of its pointers +4/+8/+0xc,
    // +0x10 and +0x14 the ids of A and B, +0x18 0, +0x1c 2, +0x1d today
    let mut reg = [0u8; 0x28];
    let r = reg.as_mut_ptr() as usize;
    exe::date_date_54a110(r + past_transfer::DATE);
    write_usize(r + past_transfer::TO_CLUB_ID, read_usize(a));
    write_usize(r + past_transfer::FROM_CLUB_ID, read_usize(b));
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(r + past_transfer::DATE, (tmp.as_mut_ptr()) as usize, G_CURRENT_DATE);
    write_usize(r, read_usize(person.addr()));
    write_usize(r + past_transfer::FIRST_NAME_ID, read_usize(person.first_name() + names::ID));
    write_usize(r + past_transfer::SECOND_NAME_ID, read_usize(person.second_name() + names::ID));
    write_usize(r + past_transfer::COMMON_NAME_ID, read_usize(person.common_name() + names::ID));
    write_u8(r + past_transfer::MOVE_TYPE, 2);
    write_usize(r + past_transfer::FEE, 0);
    exe::transfer_manager_add_past_transfer(this, reg.as_mut_ptr());
    offer.set_status(offer_status::COMPLETED);
    exe::transfer_manager_schedule_offer(this, offer, 5, 0); // cqf2: the loan completed in 5 days
    clear_under_offer_mark(this, offer);
    exe::transfer_manager_close_offer_contract_offers(this, offer);
    exe::shortlist_manager_suspend_clubs_shortlisting_player(this.shortlist_manager(), person, 1);
}

/// Shows the "Error" box "v%s %s.%s %d" for source file `arquivo` and line, then clears G_MOUSE_LEFT_BUTTON_DOWN.
pub(crate) unsafe fn show_error_box(file: usize, row: u32) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(file, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
    let s = version(nome.as_mut_ptr(), ext.as_mut_ptr(), row);
    format(0xae24d0, 0x9870e8, s, nome.as_ptr(), ext.as_ptr(), row);
    exe::gui_show_message_box(0x9870e0, 0xae24d0, 0);
    write_usize(G_MOUSE_LEFT_BUTTON_DOWN, 0);
}

/// The computer seller answers a bid: loan bids are refused without looking at anything else; unless a rule makes it
/// accept, the floor fee and the other offers, the exchange value, the cash, exchange and clause options; an option
/// worth less than the bid / 0.85 accepts, the best one under the bid / 0.75 becomes a counter offer, otherwise
/// refuses. Ret 8; SEH frame without a destructor (the slot's local date): `TRANSFER_MANAGER::ai_respond_to_bid(slot,
/// dry_run)`, the computer seller club's answer to a bid. The target is `target_staff_id()` of the offer, the buyer
/// `buyer_club_id()` and the seller the club of the target's contract (`exe::contract_manager_get_contract`, in
/// `G_CONTRACT_LOOKUP_RESULT`; except type 5).
///
/// - Target without a player sheet (`player()`): status `offer_status::CANCELLED` and the offer in the next slice
/// (`schedule_offer`: push 0; push 1; push offer).
///
/// - Loan bid (`offer_type()` = 1): refused without looking at anything else (`reject_loan_offer`: push 0; push 0; push
/// slot), outside the dry run.
///
/// - The seller must accept (`transfer_manager_selling_club_must_accept`, stdcall(offer, 0, 0)): accepted
/// (`accept_transfer_bid`: push 0; push slot), outside the dry run.
///
/// - Human seller (`exe::human_manager_is_human_club` with 1, 1) with a manager (`exe::database_get_club_manager`) who
/// answers (`FN_HUMAN_MANAGER_IS_ON_HOLIDAY` on `G_HUMAN_MANAGER`): his rule 0
/// (`exe::human_manager_get_holiday_option`: push manager; push 0) with an exchange, or equal to 1: refusal
/// (`reject_transfer_offer`: push 0; push 0; push slot).
///
/// - The floor (`exe::contract_manager_calc_asking_price`: push 1; push 1; push &reason; push target; push buyer; push
/// seller; mov ecx, `G_CONTRACT_MANAGER`) and, outside the dry run, the other offers of list +0 that are not active:
/// their value (`exe::transfer_offer_get_weighted_value` with 0, 0, 1, 0, 1) above the floor becomes the floor and
/// zeroes the reason. The total (`exe::transfer_offer_get_total_value` with 1, 0, 0, 1), the asking price
/// (`exe::transfer_offer_get_weighted_value` with 0, 0, 1, 1, 1) and the value k
/// (`exe::transfer_offer_get_weighted_value` with 0, 1, 1, 1, 1). Each exchange player (`exchange_players()`): the
/// position word (`position_mask`: the first bit of 1, 2, 4, 0x10, 8; otherwise 0x20 or 0x40) in the local slot, his
/// value for the seller (`value_player_for_club` with −1, 0) up to floor − k and, outside the dry run, if the seller
/// does not accept him (`exe::shortlist_manager_club_wants_player` with 1) the exchange is refused. The price is the
/// larger of floor and k.
///
/// - The options (cash `build_cash_offer_option`, exchange `make_exchange_option`, clause `build_clause_offer_option`):
/// with none, refusal with the reason (`reject_transfer_offer` with 1). The most attractive one is the best; the first
/// whose value (`exe::transfer_offer_get_weighted_value` with 0, 0, 1, 1, 1) × 0.85 is below the asking price, with no
/// refused exchange: accepted (outside the dry run). No best: the box (line 0x1eee) and the refusal, without freeing
/// the options.
///
/// - Otherwise: the best one's value (`exe::transfer_offer_get_weighted_value` with 0, 0, 0, 0, 1) × 0.75 below the
/// asking price, type (`offer_kind()` & 0xf) not 1 or 2 and outside the dry run: the counter offer (the low nibble of
/// `offer::COMPLETION_TIMING` of the offer into the best one and `add_transfer_negotiation`: push 0; push best; push
/// offer). Otherwise the refusal (`reject_transfer_offer` with 1), with reason 10 if the total was below 0.55 of the
/// target's value (`value()`) with a 2 million difference, or below 0.1 with 100 thousand (outside the dry run). The
/// options are destroyed (`exe::drop_transfer_offer`) and freed.
/// Original: `TRANSFER_MANAGER::ai_respond_to_bid` (0x8c8090, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn ai_respond_to_bid(this: usize, slot: usize, dry_run: u32) {
    let this = TransferManagerFields(this);
    let value: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32) -> i32 = core::mem::transmute(FN_TRANSFER_OFFER_GET_WEIGHTED_VALUE);
    // simplification: the local slot (esp+0x58) the original leaves with stack leftover outside the date (+0x1b), of the position word,
    // of +0xb and bits 2..4 and 0..1 of +0x24; 0x840d80 reads here only the position, +0x24 (type 4) and +0xf (compared with
    // the swap player, who is not the seller’s): the copy zeroes
    let mut vl = [0u8; 0x28];
    let pv = ShortlistSlot(vl.as_mut_ptr() as usize);
    let mut best_attraction: i8 = -1;
    let mut swap_refused: u32 = 0;
    exe::date_date_54a110(pv.addr() + shortlist_slot::DATE);
    vl[0x24] = (vl[0x24] & 0xe4) | 4;
    pv.set_price(10000u32 as i32);
    let o = Offer(read_usize(slot));
    let target = Staff((transfer_manager_staff_by_id(o.target_staff_id())).addr());
    let buyer = transfer_manager_club_by_id(o.buyer_club_id());
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), target));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let seller = if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (transfer_manager_club_by_id(c.club())).addr() };
    if target.player().is_null() {
        o.set_status(offer_status::CANCELLED);
        exe::transfer_manager_schedule_offer(this, o, 1, 0);
        return;
    }
    let mut reason: u32 = 0;
    let mut n: i8 = 0;
    if o.offer_type() == 1 {
        if dry_run == 0 {
            exe::transfer_manager_reject_loan_offer(this, slot, 0, 0);
        }
        return;
    }
    if exe::transfer_manager_selling_club_must_accept(read_usize(slot), 0, 0) != 0 {
        if dry_run == 0 {
            exe::transfer_manager_accept_transfer_bid(this, slot, 0);
        }
        return;
    }
    if seller != 0 && exe::human_manager_is_human_club(seller, 1, 1, 0, 0) != 0 && exe::human_manager_is_on_holiday(read_usize(G_HUMAN_MANAGER), exe::database_get_club_manager(seller)) != 0 {
        if exe::human_manager_get_holiday_option(read_usize(G_HUMAN_MANAGER), 0, exe::database_get_club_manager(seller)) != 0 && !o.exchange_players().is_null() {
            exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 0, 0);
            return;
        }
        if exe::human_manager_get_holiday_option(read_usize(G_HUMAN_MANAGER), 0, exe::database_get_club_manager(seller)) == 1 {
            exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 0, 0);
            return;
        }
        // fix (DEFEITOS_DO_ORIGINAL 0x8c8233): option 2 ("reject offers below the asking price") rejected only offers
        // with exchange players; the rest went to the AI, which accepts ~70% of the price
        if exe::human_manager_get_holiday_option(read_usize(G_HUMAN_MANAGER), 0, exe::database_get_club_manager(seller)) == 2 {
            let total = exe::transfer_offer_get_total_value(o, 1, 0, 0, 1);
            if total < target.value() as i32 {
                fixed!("0x8c8233", "on holiday: offer of {} below the asking price {} rejected", total, target.value() as i32);
                exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 0, 0);
                return;
            }
        }
    }
    let mut floor = exe::contract_manager_calc_asking_price(read_usize(G_CONTRACT_MANAGER), seller, buyer, target, (&mut reason) as *mut u32 as u32, 1, 1);
    let l = Llist(read_usize(o.addr()));
    if !l.is_null() && dry_run == 0 {
        l.set_cursor(l.head());
        loop {
            let p = transfer_manager_llist_next(Llist(read_usize(o.addr())));
            if p == 0 {
                break;
            }
            let k = read_usize(p);
            let other = read_usize(read_usize(this.addr()).wrapping_add(k.wrapping_mul(4)));
            if k != o.slot_index() && !is_offer_status_settled(Offer(other)) {
                let v = value(other, 0, 0, 1, 0, 1);
                if v > floor {
                    floor = v;
                    reason = 0;
                }
            }
        }
    }
    let total = exe::transfer_offer_get_total_value(o, 1, 0, 0, 1);
    let request = value(o.addr(), 0, 0, 1, 1, 1);
    let k = value(o.addr(), 0, 1, 1, 1, 1);
    let t = o.exchange_players();
    if !t.is_null() {
        t.set_cursor(t.head());
        let ceiling = floor.wrapping_sub(k);
        let mut p = transfer_manager_llist_next(o.exchange_players());
        while p != 0 {
            let j = Staff((transfer_manager_staff_by_id(read_usize(p))).addr());
            let m = exe::formation_get_position_mask(j.player());
            let w: u16 = if m & 1 != 0 {
                1
            } else if m & 2 != 0 {
                2
            } else if m & 4 != 0 {
                4
            } else if m & 0x10 != 0 {
                0x10
            } else if m & 8 != 0 {
                8
            } else if m & 0x20 != 0 {
                0x20
            } else {
                0x40
            };
            pv.set_position((w) as i16);
            let mut out: i32 = 0;
            let mut v = exe::shortlist_manager_value_player_for_club(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), seller, j, pv, &mut out, -1, 0);
            if v > ceiling {
                v = ceiling;
            }
            if dry_run == 0 && exe::shortlist_manager_club_wants_player(this.shortlist_manager(), j, seller, v, 1) == 0 {
                swap_refused = 1;
            }
            p = transfer_manager_llist_next(o.exchange_players());
        }
    }
    let price = if k > floor { // cqe1: the price by value k
        covered!("cqe_1 price by k");
        k
    } else {
        floor
    };
    let mut options = [0usize; 4];
    let mut attraction = [0i8; 4];
    if exe::transfer_manager_build_cash_offer_option(this, buyer, target, &mut options[0], &mut attraction[0], price) != 0 {
        n = 1;
    }
    if exe::transfer_manager_build_exchange_offer_option(this, buyer, target, o, &mut options[n as usize], &mut attraction[n as usize], price) != 0 {
        n += 1;
    }
    if exe::transfer_manager_build_clause_offer_option(this, buyer, target, &mut options[n as usize], &mut attraction[n as usize], price) != 0 {
        n += 1;
    }
    let mut aceito = false;
    let mut best: usize = 0;
    if n > 0 {
        let request_f = request as f64;
        for i in 0..n as usize {
            if attraction[i] > best_attraction {
                best = options[i];
                best_attraction = attraction[i];
            }
            let v = value(options[i], 0, 0, 1, 1, 1);
            if v as f64 * read_f64(rdata::F64_0_85) < request_f && swap_refused == 0 { // cqe1: the option × 0.85 below the asking price;
                covered!("cqe_1 accepts");
                if dry_run == 0 {
                    exe::transfer_manager_accept_transfer_bid(this, slot, 0);
                }
                aceito = true;
                break;
            }
        }
    }
    if n == 0 {
        exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 1, reason);
        return;
    }
    if best == 0 {
        show_error_box(0xa8d514, 0x1eee);
        exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 1, reason);
        return;
    }
    if !aceito {
        let request_f = request as f64;
        let v = value(best, 0, 0, 0, 0, 1);
        let kind = o.offer_kind() & 0xf;
        if v as f64 * read_f64(rdata::F64_0_75) < request_f && kind != 1 && kind != 2 && dry_run == 0 { // cqe1: a contraproposta;
            covered!("cqe_1 counter-offer");
            write_u8(best + offer::COMPLETION_TIMING, (read_u8(best + offer::COMPLETION_TIMING) & 0xf0) | (o.completion_timing() & 0xf));
            exe::transfer_manager_add_transfer_negotiation(this, o, best, 0);
        } else {
            let w = target.value() as i32;
            let (tf, wf) = (total as f64, w as f64);
            if (tf < wf * read_f64(rdata::F64_0_55) && w.wrapping_sub(total) > 2000000)
                || (tf < wf * read_f64(rdata::F64_0_1) && w.wrapping_sub(total) > 100000 && dry_run == 0)
            {
                reason = 10;
            }
            exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 1, reason);
        }
    }
    for i in 0..n as usize {
        let s = options[i];
        if s != 0 {
            exe::drop_transfer_offer(s);
            exe::crt_operator_delete(s);
        }
    }
}

/// Screens only: the offer copy without its lists, with the contract built from the new loan terms, becomes a
/// negotiation; returns the copy's index. Ret 0x14; SEH frame for the local offer:
/// `TRANSFER_MANAGER::add_loan_negotiation(o, a2, a3, a4, a5)`, only from the transfer screen (0x8fb5e0). A local
/// STAFF_CONTRACT (`construct_staff_contract`) and a local offer (`exe::new_transfer_offer`) with the offer's fields
/// (the date `offer::DUE_DATE` through `exe::date_operator_3d`; the low nibble of `completion_timing` and of
/// `offer_kind`; lists +0 and `exchange_players` empty); the contract from the current one
/// (`init_from_current_contract`: push a5; push a4; push a3; push a2; push club `buyer_club_id()`; push target
/// `target_staff_id()`; lea ecx, contract) goes into the list at `loan_negotiations()` (created if missing:
/// `exe::crt_operator_new` of 0xe bytes and `exe::new_llist`; `exe::llist_add_tail` with 0x50 bytes) and the copy
/// becomes a negotiation (`add_transfer_negotiation`: push 0; push &copy; push offer). Returns `slot_index()` of the
/// copy (the index); the copy is destroyed (`exe::drop_transfer_offer`).
/// Original: `TRANSFER_MANAGER::add_loan_negotiation` (0x8bee50, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn add_loan_negotiation(this: usize, o: usize, a2: u32, a3: u32, a4: u32, a5: u32) -> u32 {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let mut contract = [0u8; 0x50];
    let pc = contract.as_mut_ptr() as usize;
    // simplification: the high nibble of +0x30 and bits 4..31 of the copy’s +0x31 the original leaves with stack leftovers; here zero
    let mut copy_offer = [0u8; 0x44];
    let po = Offer(copy_offer.as_mut_ptr() as usize);
    exe::new_staff_contract(pc);
    exe::new_transfer_offer(po);
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let club = transfer_manager_club_by_id(o.buyer_club_id());
    po.set_target_staff_id(o.target_staff_id());
    po.set_job_type(o.job_type());
    po.set_buyer_club_id(o.buyer_club_id());
    po.set_terms_state(o.terms_state());
    write_usize(po.addr(), read_usize(o.addr()));
    po.set_exchange_players(o.exchange_players());
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(po.addr() + offer::DUE_DATE, tmp.as_mut_ptr() as usize, o.addr() + offer::DUE_DATE);
    po.set_fee(o.fee());
    po.set_offer_type(o.offer_type());
    po.set_due_slice(o.due_slice());
    po.set_serial(o.serial());
    po.set_player_aware(o.player_aware());
    po.set_negotiation_index(o.negotiation_index());
    po.set_response_round(o.response_round());
    po.set_slot_index(o.slot_index());
    po.set_status(o.status());
    po.set_pre_contract(o.pre_contract());
    po.set_completion_timing((po.completion_timing() & 0xf0) | (o.completion_timing() & 0xf));
    po.set_offer_kind((po.offer_kind() & !0xf) | (o.offer_kind() & 0xf));
    po.set_appearance_fee(o.appearance_fee());
    po.set_appearance_games(o.appearance_games());
    po.set_international_fee(o.international_fee());
    po.set_instalments(o.instalments());
    po.set_international_games(o.international_games());
    po.set_sell_on_percent(o.sell_on_percent());
    po.set_exchange_players(Llist(0));
    write_usize(po.addr(), 0);
    exe::staff_contract_init_from_current_contract(pc, target, club, a2, a3, a4, a5);
    if this.loan_negotiations() == 0 {
        let m = exe::crt_operator_new((0xe) as u32);
        let l = if m != 0 { exe::new_llist(m) } else { 0 };
        this.set_loan_negotiations(l);
    }
    exe::llist_add_tail(this.loan_negotiations(), pc, 0x50);
    exe::transfer_manager_add_transfer_negotiation(this, o, po, 0);
    let r = po.slot_index() as u32;
    exe::drop_transfer_offer(po);
    r
}

/// Person -> club of their exe::contract_manager_get_contract(get_contract, stored in G_CONTRACT_LOOKUP_RESULT), type 5 included; 0 without
/// contract.
pub(crate) unsafe fn contract_club_any_type(person: Staff) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() { 0 } else { (transfer_manager_club_by_id(c.club())).addr() }
}

/// ORs into `m` the flag (0x40/0x50/0x10/0x30/0x20) for the reputation scope of the person vs the seller's manager
/// (+0xcf); other scopes return `antes` unchanged.
pub(crate) unsafe fn reputation_scope_flags(person: usize, seller: Club, m: u32, before: u32) -> u32 {
    match exe::database_get_reputation_scope(person, seller.manager().addr()) as i8 {
        0 => m | 0x40,
        1 => m | 0x50,
        2 => m | 0x10,
        3 => m | 0x30,
        4 => m | 0x20,
        _ => before,
    }
}

/// Rates the person for a position with the given flags for the seller club (MATCH_MAN score_player_for_role `lineup_slot_score`
/// with the original's fixed arguments).
pub(crate) unsafe fn score_player_for_seller(person: Staff, position: u16, marks: u32, seller: usize) -> i32 {
    let rating: unsafe extern "C" fn(usize, usize, usize, u32, u32, usize, usize, usize, i32, u32, u32, u32, u32, u32, usize) -> i32 =
        core::mem::transmute(FN_MATCH_MAN_SCORE_PLAYER_FOR_ROLE);
    rating(person.addr(), person.player().addr(), 0, position as u32, marks, seller, 0, 0, -1, 0, 0, 0, 0, 0, 0)
}

/// Builds the exchange option: a new offer at the price with attraction 50; for the target and the 25 slots of the
/// seller's shortlist, buyer players in the same position, free of offers and exchanges, with interest of at least 3.15
/// and rating above 0.9 of the candidate's join the exchange (up to 3): attraction rises 20 or 5 and their value leaves
/// the price. Ret 0x18; SEH frame for the local LLIST: `TRANSFER_MANAGER::make_exchange_option(buyer, target, offer,
/// out, attraction, value)`, the exchange option of the AI's answer to a bid (`ai_respond_to_bid`). The seller is the
/// club of the target's contract (`exe::contract_manager_get_contract`, in `G_CONTRACT_LOOKUP_RESULT`); the local LLIST
/// (`exe::new_llist`/`exe::drop_llist`). The target's contract with the seller
/// (`exe::contract_manager_get_contract_for_club`). Without the seller's scouting list (byte `club_shortlist::ACTIVE`
/// of the 9-byte record in `[shortlist_manager() + shortlist_manager_fields::CLUB_SHORTLISTS]`): 0. Otherwise the
/// buyer's squad (`database_collect_club_squad` with 0: 50 slots), the new offer (`exe::crt_operator_new` of 0x41 bytes
/// and `exe::new_transfer_offer`) in *out, prepared (`exe::transfer_offer_init_transfer_offer`: push value; push buyer;
/// push target; mov ecx, offer), attraction 50, `fee` = value and the ceiling = value × 1.1 (_ftol). For the target
/// (slot −1, except a contract with status 7) and the 25 slots of the seller's list (`shortlist_slot::TARGET_STAFF_ID`,
/// excluding the seller's own players), while the exchange does not have 3: the position (`position_mask`), the flags
/// (0x4800, or 0x4900 outside status 2 and 3; outside 5, | 0x80 and the range) and the base rating. Then the target
/// himself and the 50 of the squad with the same position: a contract with the candidate's current club
/// (`exe::contract_manager_get_contract_for_club`) of a type other than 5, at the buyer, without a sheet
/// (`FN_CONTRACT_MANAGER_GET_LOAN_CONTRACT`), without bits 0x30 of `staff_state::STATUS_FLAGS` of the 79-byte record,
/// floor (`exe::contract_manager_calc_asking_price` with 0, 1, 1) up to the ceiling; with no offer
/// (`get_offers_for_player`), exchange (`get_exchange_offers_for_player` in the local list) or exchange negotiation of
/// the target (`get_exchange_negotiations_for_player`), or only this offer's exchange (`slot_index()`); the seller can
/// reach him (`can_club_bid_for_player` with 0, 1); interest (`staff_interest_in_joining_club`: push 0; push status;
/// push 0; push 1; push seller; push player; mov ecx, `shortlist_manager()`) of at least 3.15; his rating / the base
/// above 0.9: the attraction rises 20 (higher rating) or 5, between 0 and 100; not yet in the exchange
/// (`exchange_players()`, created if missing), he joins it (`exe::llist_add_tail` with 7 bytes: id, 0, status), his
/// value (`value_player_for_club` with −1, 1) is taken off the ceiling and off `fee()` (at least 0), and the slot ends.
/// Returns 1.
/// Original: `TRANSFER_MANAGER::make_exchange_option` (0x8c8860, transfer_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn make_exchange_option(this: usize, buyer: usize, target: usize, offer: usize, out: *mut usize, attraction: *mut i8, value: i32) -> u32 {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let interest: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32, usize) -> f64 = core::mem::transmute(FN_SHORTLIST_MANAGER_STAFF_INTEREST_IN_JOINING_CLUB);
    let seller = contract_club_any_type(Staff(target));
    let mut list = [0u8; 0x10]; // a LLIST local (0xe bytes)
    let pl = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(pl);
    let cv = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), target, seller));
    let reg = read_usize(this.shortlist_manager() + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add(read_usize(seller).wrapping_mul(9));
    if read_u8(reg + club_shortlist::ACTIVE) == 0 { // cqe2: the seller without an active scouting list
        exe::drop_llist(pl);
        return 0;
    }
    let mut squad = [0usize; 50];
    exe::database_collect_club_squad(buyer, squad.as_mut_ptr(), 0);
    let m = exe::crt_operator_new((0x41) as u32);
    let new = Offer(if m != 0 { exe::new_transfer_offer(m) } else { 0 });
    *out = new.addr();
    exe::transfer_offer_init_transfer_offer(new, target, buyer, value);
    covered!("cqe_2 option built");
    *attraction = 0x32; // cqe2: the attraction of the option
    new.set_fee(value as u32 as usize); // cqe2: the option price
    let mut ceiling = ftol(value as f64 * read_f64(rdata::F64_1_1));
    // simplification: the position, the base rating, the marks and the status carry over from one slot to the next (the original leaves them on the
    // stack without value up to the first slot with record +0x61; a candidate without a record does not happen: they start at zero). The flags
    // outside 0..4 of the reach (which 0x5408c0 does not return) would be the previous ebp, initially the offer pointer.
    let mut position: u16 = 0;
    let mut base: i32 = 0;
    let mut marks: u32 = 0;
    let mut status: u8 = 0;
    let mut ebp: u32 = m as u32;
    let status_of_slot = |i: i8| (read_u8(read_usize(reg).wrapping_add((i as i32 * 0x25) as usize) + shortlist_slot::FLAGS) >> 1) & 0xf;
    let mut i: i8 = -1;
    loop {
        let t = new.exchange_players();
        if !t.is_null() && read_u16(t.addr()) == 3 {
            break;
        }
        'vaga: {
            let cand = Staff(if i == -1 {
                if cv.squad_status() & 0xf0 == 0x70 {
                    break 'vaga;
                }
                target
            } else {
                let id = read_usize(read_usize(reg).wrapping_add((i as i32 * 0x25) as usize) + shortlist_slot::TARGET_STAFF_ID) as i32;
                if id <= -1 { // cqe2: the slot without a target
                    break 'vaga;
                }
                let p = transfer_manager_staff_by_id(id as usize);
                if p.club_job().addr() == seller {
                    break 'vaga;
                }
                covered!("cqe_2 slot with target");
                p.addr()
            });
            let cc = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), cand, contract_club_any_type(cand)));
            let mut j: i8 = -1;
            loop {
                'jogador: {
                    let x = if j == -1 {
                        if cand.player().is_null() {
                            break 'jogador;
                        }
                        position = exe::formation_get_position_mask(cand.player());
                        marks = 0x4800;
                        status = if i == -1 { cc.squad_status() >> 4 } else { status_of_slot(i) };
                        if status != 2 && status != 3 {
                            marks = 0x4900;
                        }
                        if status == 5 {
                            ebp = marks;
                        } else {
                            marks |= 0x80;
                            ebp = reputation_scope_flags(cand.addr(), Club(seller), marks, ebp);
                        }
                        base = score_player_for_seller(cand, position, ebp, seller);
                        cand.addr()
                    } else {
                        let x = squad[j as usize];
                        if x == 0 || read_usize(x) as i32 >= read_usize(G_STAFF_COUNT) as i32 || read_usize(x + staff::PLAYER) == 0 {
                            break 'jogador;
                        }
                        if exe::formation_get_position_mask(read_usize(x + staff::PLAYER)) != position {
                            break 'jogador;
                        }
                        x
                    };
                    let cx = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), x, contract_club_any_type(cand)));
                    if cx.is_null() || read_usize(x + staff::CLUB_JOB) != buyer || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), x) != 0 {
                        break 'jogador;
                    }
                    if read_u8(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(x).wrapping_mul(staff_state::SIZE)) + staff_state::STATUS_FLAGS) & 0x30 != 0 || cx.contract_type() & 0x3f == 5 {
                        break 'jogador;
                    }
                    if exe::contract_manager_calc_asking_price(read_usize(G_CONTRACT_MANAGER), buyer, 0, x, (0) as u32, 1, 1) > ceiling {
                        break 'jogador;
                    }
                    exe::llist_clear(pl);
                    if exe::transfer_manager_get_offers_for_player(this, x, 0, 0) != 0 || exe::transfer_manager_get_exchange_offers_for_player(this, x, pl) != 0 || exe::transfer_manager_get_exchange_negotiations_for_player(this, target, 0) != 0 {
                        if read_u16(pl.addr()) != 1 {
                            break 'jogador;
                        }
                        pl.set_cursor(pl.head());
                        let p = transfer_manager_llist_next(pl);
                        if offer.slot_index() != read_usize(p) {
                            break 'jogador;
                        }
                    }
                    if exe::transfer_manager_can_club_bid_for_player(this, x, seller, (0) as *mut u16, 1) == 0 {
                        break 'jogador;
                    }
                    // simplification: at the target the original pushes the status with the high bytes of ecx that 0x8ce990 left (garbage);
                    // in the slots, with those of 0x25 × slot; 0x846920 receives a char: only the byte counts
                    let st = if i == -1 {
                        (cc.squad_status() >> 4) as u32
                    } else {
                        ((i as i32 * 0x25) as u32 & 0xffff_ff00) | status_of_slot(i) as u32
                    };
                    let r = interest(this.shortlist_manager(), x, seller, 1, 0, st, 0);
                    if !(r >= read_f64(rdata::F64_3_15)) { // cqe2: the interest below 3.15;
                        break 'jogador;
                    }
                    covered!("cqe_2 interest");
                    if status == 5 {
                        ebp = marks;
                    } else {
                        marks |= 0x80;
                        ebp = reputation_scope_flags(x, Club(seller), marks, ebp);
                    }
                    let nx = score_player_for_seller(Staff(x), position, ebp, seller);
                    if nx == 0 || base == 0 {
                        break 'jogador;
                    }
                    if !(nx as f64 / base as f64 > read_f64(rdata::F64_0_9)) { // cqe2: the rating up to 0.9 of the base;
                        break 'jogador;
                    }
                    covered!("cqe_2 swap rating");
                    let a = if nx > base { (*attraction).wrapping_add(20) } else { (*attraction).wrapping_add(5) };
                    *attraction = if a < 0 { 0 } else if a > 100 { 100 } else { a };
                    if new.exchange_players().is_null() {
                        let m = exe::crt_operator_new((0xe) as u32);
                        let l = if m != 0 { exe::new_llist(m) } else { 0 };
                        new.set_exchange_players(Llist(l));
                    }
                    let t = new.exchange_players();
                    t.set_cursor(t.head());
                    loop {
                        let p = transfer_manager_llist_next(new.exchange_players());
                        if p == 0 {
                            break;
                        }
                        if read_usize(p) == read_usize(x) {
                            break 'jogador;
                        }
                    }
                    // simplification: the 7th byte of the item the original copies from the stack without value; here zero
                    let mut item = [0u8; 8];
                    write_usize(item.as_mut_ptr() as usize, read_usize(x));
                    item[5] = status;
                    exe::llist_add_tail(new.exchange_players(), item.as_mut_ptr() as usize, 7);
                    let entry = read_usize(reg).wrapping_add((i as i32 * 0x25) as usize);
                    let mut away: i32 = 0;
                    let v = exe::shortlist_manager_value_player_for_club(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), seller, x, entry, &mut away, -1, 1);
                    covered!("cqe_2 player in the swap");
                    ceiling = ceiling.wrapping_sub(v);
                    let r = (new.fee() as i32).wrapping_sub(v); // cqe2: his value comes out of the price
                    new.set_fee(if r < 0 { 0 } else { r as u32 as usize });
                    break 'vaga;
                }
                j += 1;
                if j >= 0x32 {
                    break;
                }
            }
        }
        i += 1;
        if i >= 0x19 {
            break;
        }
    }
    exe::drop_llist(pl);
    1
}

/// The byte snapshot of an option offer for the comparer: the 0x41 bytes without the pointer +4, without +0x1a,
/// +0x20..+0x23 and +0x31..+0x34, and only the low nibble of +0x30 (what `exe::new_transfer_offer` and `exe::transfer_offer_init_transfer_offer` do not fill keeps
/// whatever was in the new memory), plus the exchange items (id, 0, status: the 7th byte comes from the original's
/// stack).
pub(crate) unsafe fn option_offer_snapshot(o: Offer) -> Vec<u8> {
    let mut v: Vec<u8> = (0..0x41).filter(|&k| !(4..8).contains(&k) && k != 0x1a && !(0x20..0x24).contains(&k) && !(0x31..0x35).contains(&k))
        .map(|k| if k == 0x30 { read_u8(o.addr() + k) & 0xf } else { read_u8(o.addr() + k) }).collect();
    let l = o.exchange_players();
    if !l.is_null() {
        v.extend_from_slice(&read_u16(l.addr()).to_le_bytes());
        let mut in_the = l.head();
        while in_the != 0 {
            let item = read_usize(in_the);
            v.extend((0..6).map(|k| read_u8(item + k)));
            in_the = read_usize(in_the + llist_node::NEXT);
        }
    }
    v
}

/// Person -> contract record via the index at `campo` (+0 contract, +4 loan) of their 79-byte staff state record, into
/// the 0x50-byte vector at [vetor]; 0 if id out of range or index negative.
pub(crate) unsafe fn staff_contract_by_field(person: Staff, field: usize, array: usize) -> usize {
    let id = read_usize(person.addr()) as i32;
    if id >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    let k = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add((id as usize).wrapping_mul(staff_state::SIZE)) + field) as i32;
    if k < 0 { 0 } else { (k as usize).wrapping_mul(0x50).wrapping_add(read_usize(array)) }
}

/// Offer status (+0x2c) is 2, 3, 4, 0x10, 0x14, or 0xf with +0x2e >= 3 (the test the original repeats).
pub(crate) unsafe fn is_offer_status_settled(o: Offer) -> bool {
    let s = o.status();
    matches!(s, 2 | 3 | 4 | 0x10 | 0x14) || (s == 0xf && o.response_round() >= 3)
}

/// If the offer's exchange list (+4) has count 0, destroys and frees it and zeroes +4.
pub(crate) unsafe fn free_empty_exchange_list(o: Offer) {
    let l = o.exchange_players();
    if read_i16(l.addr()) != 0 {
        return;
    }
    if !l.is_null() {
        exe::drop_llist(l);
        exe::crt_operator_delete(l);
    }
    o.set_exchange_players(Llist(0));
}

/// The seller accepts the bid: status 5; for a player job, target interest below 0.75 gives the refusal to move;
/// exchange players wanting more than 1.5 times the seller's wage cap leave, with their value added to the fee; the
/// offer goes to the next slice. Ret 8; SEH frame with no destructor on the normal path (the local STAFF_CONTRACT of
/// `construct_staff_contract`): `TRANSFER_MANAGER::accept_transfer_bid(slot, mark)`, the selling club accepts the bid.
/// The target is `target_staff_id()`, the buyer `buyer_club_id()` and the seller the club of the target's contract
/// (except type 5). `response_round` = 0; with `mark`, `player_aware` = 1 and the player marked as under offer in the
/// scouting list (`mark_player_under_offer`: push +0 of the offer; push buyer; push target; mov ecx,
/// `shortlist_manager()` -> thiscall, ret 0xc). `response_round` = 0, status 5 (`offer_status::ACCEPTED`); the count of
/// human managers (`news_club_has_human_manager`, stdcall: ecx = `G_NEWS` is not read) between buyer and seller; the
/// acceptance news (`post_offer_accepted_news`).
///
/// - Player job (`job_type()` = `job_kind::PLAYER`): the status the buyer would give (1 if human; otherwise
/// `get_squad_status_for_club`: push 0; push buyer; push target, ret 0xc) goes in the low byte of the `mark` dword, and
/// the target's interest (`staff_interest_in_joining_club`: push &reason; push that dword; push 0; push 0; push buyer;
/// push target; mov ecx, `shortlist_manager()` -> thiscall, ret 0x18, returns ST0) below 0.75 (or NaN): the refusal to
/// move (`post_player_rejects_move_news`: push reason; push offer, ret 8), status 0xf (`offer_status::COLLAPSED`),
/// `response_round` = 3, the bids unmarked (`clear_bid_markers_for_player`), 10 days (`schedule_offer`), with the offer
/// active and closed together with those of list +0 (`transfer_offer_closed`, stdcall) bit 0 of the target's 8-byte
/// record in `person_flags()` cleared, and the status in the scouting list
/// (`exe::shortlist_manager_find_club_shortlist_entry`: push 0; push type ≠ 0xb; push target; push buyer, ret 0x10;
/// found, `update_staff_status`: push the dword with the low byte = role ≠ 0xb and the high bytes from the entry
/// pointer; push 1; push buyer; push target, ret 0x10). End.
///
/// - Otherwise, each exchange player (`exchange_players()`): human seller, +5 = 2; his desired contract
/// (`exe::staff_contract_set_to_desired_contract`: push 0; push 0; push 0xb; push +5 (only the byte is read); push −1;
/// push seller; push person; lea ecx, contract -> thiscall, ret 0x1c) and the seller's wage cap (`get_club_finance`:
/// push seller; mov ecx, `G_FINANCE_TABLE`, ret 4; `get_max_wage`: push +5; push person; mov ecx, finances, ret 8): cap
/// × 1.5 below the wage, he leaves the exchange: his value (`calc_player_value`: push 0; push −1; push 0; push buyer;
/// push person; mov ecx, `G_CONTRACT_MANAGER`, ret 0x14) is added to `fee()`, the news
/// (`exe::transfer_manager_post_swap_player_rejects_news`: push value; push person; push offer, ret 0xc), removal from
/// the list (`manager_manager_remove`: push node; mov ecx, list, ret 4), byte +2 of his record in `person_flags()`
/// drops 1; with an AI seller, the AI's answer (`ai_respond_to_bid`: push 1; push slot, ret 8) and, if the offer is
/// active, the empty exchange is freed and end. At the end of the list, the empty exchange is freed.
///
/// - Human manager: the contract talks news (`post_contract_talks_news`); the offer rescheduled for the next slice
/// (`schedule_offer`: push 1; push 0); with an exchange and an AI seller, each exchange player's entry in the seller's
/// list (`exe::shortlist_manager_find_club_shortlist_entry` with 0, 0) receives the offer's index `slot_index()` in
/// `shortlist_slot::OFFER_REF`.
/// Original: `TRANSFER_MANAGER::accept_transfer_bid` (0x8c0080, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn accept_transfer_bid(this: usize, slot: usize, mark: u32) {
    let this = TransferManagerFields(this);
    let human_manager_record_checked: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
    let interest: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32, *mut u32) -> f64 = core::mem::transmute(FN_SHORTLIST_MANAGER_STAFF_INTEREST_IN_JOINING_CLUB);
    let value: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_PLAYER_VALUE);
    let mut contract = [0u8; 0x60];
    let pc = contract.as_mut_ptr() as usize;
    exe::new_staff_contract(pc);
    let o0 = Offer(read_usize(slot));
    let target = transfer_manager_staff_by_id(o0.target_staff_id());
    let buyer = transfer_manager_club_by_id(o0.buyer_club_id());
    let seller = contract_club_filtered(target.addr(), true);
    let o = Offer(read_usize(slot));
    o.set_response_round(0);
    if mark != 0 {
        o.set_player_aware(1);
        exe::shortlist_manager_mark_player_under_offer(this.shortlist_manager(), target, buyer, read_usize(read_usize(slot)));
    }
    o.set_response_round(0);
    o.set_status(offer_status::ACCEPTED);
    let mut humanos: u8 = 0;
    if human_manager_record_checked((transfer_manager_club_by_id(o.buyer_club_id())).addr()) != 0 {
        humanos = 1;
    }
    if seller != 0 && human_manager_record_checked(seller) != 0 {
        humanos = humanos.wrapping_add(1);
    }
    exe::transfer_manager_post_offer_accepted_news(this, o);
    if o.job_type() == job_kind::PLAYER {
        let e = if transfer_manager_is_human_club(buyer.addr()) { 1 } else { exe::shortlist_manager_get_squad_status_for_club(this.shortlist_manager(), target, buyer, 0) };
        let dw = (mark & 0xffff_ff00) | e as u32;
        let mut reason: u32 = 0;
        let r = interest(this.shortlist_manager(), target.addr(), buyer.addr(), 0, 0, dw, &mut reason);
        covered!("cqd_2 loan");
        if !(r >= 0.75) { // cqd2: the target does not want to move
            exe::transfer_manager_post_player_rejects_move_news(this, o, reason);
            o.set_status(offer_status::COLLAPSED);
            o.set_response_round(3);
            let a2 = transfer_manager_staff_by_id(o.target_staff_id());
            let current = contract_club_filtered(a2.addr(), false);
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), transfer_manager_club_by_id(o.buyer_club_id()), a2);
            let l = o.exchange_players();
            if !l.is_null() {
                l.set_cursor(l.head());
                loop {
                    let p = transfer_manager_llist_next(o.exchange_players());
                    if p == 0 {
                        break;
                    }
                    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), current, transfer_manager_staff_by_id(read_usize(p)));
                }
            }
            exe::transfer_manager_schedule_offer(this, o, 0xa, 0);
            'fechar: {
                if !is_offer_status_settled(o) {
                    break 'fechar;
                }
                let l = read_usize(o.addr());
                if l != 0 {
                    write_usize(l + llist::CURSOR, read_usize(l + llist::HEAD));
                    loop {
                        let p = transfer_manager_llist_next(Llist(read_usize(o.addr())));
                        if p == 0 {
                            break;
                        }
                        if exe::transfer_offer_is_closed(read_usize(read_usize(this.addr()).wrapping_add(read_usize(p).wrapping_mul(4)))) == 0 {
                            break 'fechar;
                        }
                    }
                }
                let m = this.person_flags().wrapping_add(o.target_staff_id().wrapping_mul(8));
                if read_u8(m) & 1 != 0 {
                    write_u8(m, read_u8(m) & 0xfe);
                }
            }
            let ne = (o.job_type() != job_kind::PLAYER) as u32;
            let x = exe::shortlist_manager_find_club_shortlist_entry(this.shortlist_manager(), transfer_manager_club_by_id(o.buyer_club_id()), transfer_manager_staff_by_id(o.target_staff_id()), ne, 0);
            if x != 0 {
                // simplification: the original pushes the setne with the high bytes of the entry pointer; 0x843e10 only reads the byte
                let t = (x as u32 & 0xffff_ff00) | (read_u8(x) != 0xb) as u32;
                ((exe::shortlist_manager_update_staff_status(this.shortlist_manager(), transfer_manager_staff_by_id(o.target_staff_id()), transfer_manager_club_by_id(o.buyer_club_id()), 1, t) as usize) as u8);
            }
            return;
        }
    }
    if !o.exchange_players().is_null() {
        let l = o.exchange_players();
        l.set_cursor(l.head());
        let mut p = transfer_manager_llist_next(o.exchange_players());
        while p != 0 {
            let person = transfer_manager_staff_by_id(read_usize(p));
            if transfer_manager_is_human_club(seller) {
                write_u8(p + 5, 2);
            }
            let job = read_u8(p + 5);
            // simplification: the original pushes edx with byte +5 and the high bytes of what 0x600a50 left in it; 0x85fc50
            // reads only the byte (mov cl, [esp+0x284])
            let salary = exe::staff_contract_set_to_desired_contract(pc, person, seller, (u32::MAX) as u32 as i32, job as u32, 0xb, 0, 0);
            let t = exe::finance_get_max_wage(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), seller), person, job as u32);
            covered!("cqd_2 expensive swap");
            if (t as f64 * 1.5) < salary as f64 { // cqd2: the exchange player too expensive
                let v = value(read_usize(G_CONTRACT_MANAGER), person.addr(), buyer.addr(), 0, u32::MAX, 0).wrapping_add(o.fee() as i32);
                exe::transfer_manager_post_swap_player_rejects_news(this, o, person, v);
                exe::llist_remove(o.exchange_players(), p);
                let m = this.person_flags().wrapping_add(read_usize(person.addr()).wrapping_mul(8)) + 2;
                write_u8(m, read_u8(m).wrapping_sub(1));
                o.set_fee(v as u32 as usize);
                if seller != 0 && !transfer_manager_is_human_club(seller) {
                    exe::transfer_manager_ai_respond_to_bid(this, slot, 1);
                    if is_offer_status_settled(o) {
                        free_empty_exchange_list(o);
                        return;
                    }
                }
            }
            p = transfer_manager_llist_next(o.exchange_players());
        }
        free_empty_exchange_list(o);
    }
    if humanos != 0 {
        exe::transfer_manager_post_contract_talks_news(this, o);
    }
    covered!("cqd_2 bid accepted");
    exe::transfer_manager_schedule_offer(this, o, 0, 1); // cqd2: a próxima fatia
    if o.exchange_players().is_null() || transfer_manager_is_human_club(seller) {
        return;
    }
    let l = o.exchange_players();
    l.set_cursor(l.head());
    loop {
        let p = transfer_manager_llist_next(o.exchange_players());
        if p == 0 {
            break;
        }
        let x = exe::shortlist_manager_find_club_shortlist_entry(this.shortlist_manager(), seller, transfer_manager_staff_by_id(read_usize(p)), 0, 0);
        if x != 0 {
            write_usize(x + shortlist_slot::OFFER_REF, o.slot_index());
        }
    }
}

/// Sends news 0xfa0 of an offer made (target, clubs, values, exchange, contract, window) to the interested human
/// managers. Ret 4; SEH frame with no destructor on the normal path (the local news item and date):
/// `TRANSFER_MANAGER::post_offer_made_news(offer)`. The seller is the club of the target's contract (except type 5).
/// The recipients (`exe::transfer_manager_collect_offer_news_recipients`: push 0x1e; push &vector; push 0x3e; push
/// offer; mov ecx, this -> thiscall, ret 0x10); none: nothing. News 0xfa0 (`construct_news_item`: push 0; push 0xfa0;
/// lea ecx, news, ret 8; the data through `set_news_field`: push v; push k; lea ecx, news, ret 8): 0 the target's id,
/// 1..3 the `names::ID` of his `first_name()`/`second_name()`/`common_name()`, 4 the buyer (`buyer_club_id()`), 5 the
/// seller's id (−1 if none), 6 `slot_index()`, 7 `serial()`, 8 `fee()`, 9 the status, 0xa the value
/// (`exe::transfer_offer_get_total_value`: push 1; push 0; push 1; push 0; mov ecx, offer -> thiscall(offer, 0, 1, 0,
/// 1), ret 0x10), 0xb `pre_contract()`, 0xe `offer_kind()` & 0xf. With `pre_contract()`, a seller and the target's role
/// 11..15 (`job_for_club()`; `exe::database_is_player_job`, cdecl): through the target's contract
/// (`exe::contract_manager_get_contract`, without storing into `G_CONTRACT_LOOKUP_RESULT`) its date
/// (`contract_expires()`/`contract_expires_year()`) if it has not arrived yet (otherwise 0, 0) in 0xc/0xd and the type
/// (`contract_type()`, 6 signed bits) in 0xf; without a contract, 0, 0, 0. Each exchange player (`exchange_players()`):
/// the first 3 give the id and the 3 `names::ID` values starting at 0x18; 0x17 the count. The current person (the last
/// of the exchange, or the target) with a national side (`national_job()`) that is a second team
/// (`exe::club_is_national_team`, cdecl): 0x11 its id and flag 1; otherwise −1. The record (`offer_breaks_fee_record`:
/// push 1; push offer; mov ecx, `G_CLUB_RECORDS` -> thiscall, ret 8) adds flag 2: 0x10 the flag; the next free index
/// receives `job_type()`. The news to each recipient (`send_to_club_manager`: push club; push &news; mov ecx, `G_NEWS`
/// -> thiscall, ret 8). With `pre_contract()`: `completion_timing()` & 0xf = 5, the fixed
/// `exe::transfer_manager_get_next_window_dates` (stdcall(&date, 0): ecx is not read) gives 0x12 = 0 if today is the
/// date, otherwise 5, and the date in 0xc/0xd; otherwise 0x12 = 3.
/// Original: `TRANSFER_MANAGER::post_offer_made_news` (0x8d3090, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn post_offer_made_news(this: usize, o: usize) {
    let o = Offer(o);
    let mut target = transfer_manager_staff_by_id(o.target_staff_id());
    let seller = contract_club_filtered(target.addr(), true);
    let mut clubs = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, 0x3e, clubs.as_mut_ptr() as *mut usize, 0x1e);
    if n == 0 {
        return;
    }
    let mut news = [0u32; 0x38];
    let pn = news.as_mut_ptr() as usize;
    exe::new_newsitem(pn, 0xfa0, 0);
    let g = |k: i8, v: u32| { exe::newsitem_set_slot(pn, k, v); };
    g(0, read_usize(target.addr()) as u32);
    g(1, read_usize(target.first_name() + names::ID) as u32);
    g(2, read_usize(target.second_name() + names::ID) as u32);
    g(3, read_usize(target.common_name() + names::ID) as u32);
    g(4, o.buyer_club_id() as u32);
    g(5, if seller != 0 { read_usize(seller) as u32 } else { u32::MAX });
    g(6, o.slot_index() as u32);
    g(7, o.serial() as u32);
    g(8, o.fee() as u32);
    g(9, o.status() as i8 as i32 as u32);
    g(0xa, exe::transfer_offer_get_total_value(o, 0, 1, 0, 1) as u32);
    g(0xb, o.pre_contract() as i8 as i32 as u32);
    g(0xe, (o.offer_kind() & 0xf) as u32);
    if o.pre_contract() != 0 && seller != 0 && exe::database_is_player_job(target.job_for_club() as i8) != 0 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), target));
        if !c.is_null() {
            let (ha, ca) = (read_i16(G_CURRENT_DATE_YEAR) as u16, c.contract_expires_year() as u16);
            if ha < ca || (ha == ca && read_i16(G_CURRENT_DATE) < c.contract_expires()) {
                g(0xc, c.contract_expires() as i32 as u32);
                g(0xd, ca as u32);
            } else {
                g(0xc, 0);
                g(0xd, 0);
            }
            g(0xf, (((c.contract_type() << 2) as i8) >> 2) as i32 as u32);
        } else {
            g(0xc, 0);
            g(0xd, 0);
            g(0xf, 0);
        }
    }
    let mut k: u8 = 0x18;
    let mut count: u8 = 0;
    let l = o.exchange_players();
    if !l.is_null() {
        l.set_cursor(l.head());
        loop {
            let p = transfer_manager_llist_next(o.exchange_players());
            if p == 0 {
                break;
            }
            target = transfer_manager_staff_by_id(read_usize(p));
            if (count as i8) < 3 {
                g(k as i8, read_usize(target.addr()) as u32);
                g(k.wrapping_add(1) as i8, read_usize(target.first_name() + names::ID) as u32);
                g(k.wrapping_add(2) as i8, read_usize(target.second_name() + names::ID) as u32);
                g(k.wrapping_add(3) as i8, read_usize(target.common_name() + names::ID) as u32);
                k = k.wrapping_add(4);
            }
            count = count.wrapping_add(1);
        }
    }
    g(0x17, count as i8 as i32 as u32);
    let mut mark: u8 = 0;
    let s = target.national_job().addr();
    if s != 0 && exe::club_is_national_team(s) != 0 {
        mark = 1;
        g(0x11, read_usize(target.national_job().addr()) as u32);
    } else {
        g(0x11, u32::MAX);
    }
    if exe::club_records_offer_breaks_fee_record(read_usize(G_CLUB_RECORDS), o, 1) != 0 {
        mark |= 2;
    }
    g(0x10, mark as i8 as i32 as u32);
    g(k as i8, o.job_type() as i8 as i32 as u32);
    for i in 0..(n as i8).max(0) as usize {
        exe::news_send_to_club_manager(read_usize(G_NEWS), pn, clubs[i]);
    }
    if o.pre_contract() == 0 {
        return;
    }
    if o.completion_timing() & 0xf != 5 {
        g(0x12, 3);
        return;
    }
    let mut data = [0u8; 8];
    let pd = data.as_mut_ptr() as usize;
    exe::date_date_54a110(pd);
    exe::transfer_manager_get_next_window_dates((pd) as *mut [u32; 2], 0);
    let today_same = read_i16(G_CURRENT_DATE_YEAR) == read_i16(pd + cm_date::YEAR) && read_i16(G_CURRENT_DATE) == read_i16(pd);
    g(0x12, if today_same { 0 } else { 5 });
    g(0xc, read_i16(pd) as i32 as u32);
    g(0xd, read_i16(pd + cm_date::YEAR) as u16 as u32);
}

/// Returns the virtual method at vtable +0x20 of a nation's transfer rules object (4 arguments).
pub(crate) unsafe fn rules_vfunc_20(r: usize) -> unsafe extern "thiscall" fn(usize, usize, usize, usize, u32) -> u32 {
    core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::CAN_LOAN_PLAYER))
}

/// Returns the virtual method at vtable +0x24 of a nation's transfer rules object (5 arguments).
pub(crate) unsafe fn rules_vfunc_24(r: usize) -> unsafe extern "thiscall" fn(usize, usize, usize, u32, usize, u32) -> u32 {
    core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::CAN_END_LOAN))
}

/// Tells whether the club can take the player on loan: current club, contract record, playing role, whether the club
/// can reach him, the rule of the club's nation and of the current club month by month over the loan period; the reason
/// text in the message. Ret 0xc; SEH frame without a destructor (the local date and texts):
/// `TRANSFER_MANAGER::can_loan_player(club, player, msg)`, 1 can and 0 cannot. The current club is that of the player's
/// contract (0x4cf5a0, in `G_CONTRACT_LOOKUP_RESULT`; except type 5); the default local date (`exe::date_date_54a110`)
/// and today's day of the month (`exe::date_get_day_of_month`: mov ecx, `G_CURRENT_DATE` -> thiscall, ret 0). No
/// current club, or with a contract record (`exe::contract_manager_get_loan_contract`: push player; mov ecx,
/// `G_CONTRACT_MANAGER`, ret 4): 0. Role (`job_for_club()`) other than `job_kind::PLAYER`: 0, with the name text
/// (`database_format_staff_name`: push 1; push 0x12c; push text; push player; add esp, 0x10) in `[0xde1f64]`
/// (`FN_LANGLIB_SPRINTF`, cdecl) if there is a message. If the club cannot reach the player (`can_club_bid_for_player`:
/// push 0; push &reason; push club; push player; mov ecx, this, ret 0x10): 0 and, with a message, the text for the
/// reason (0x21 the club of the agreed offer, `agreed_contract_offer`, or the current one, clearing bit 0x40 of the
/// 8-byte record in `[[G_TRANSFER_MANAGER] + transfer_manager_fields::PERSON_FLAGS]` without an offer; 0x27, 7 and 1 in
/// the message; 0x12/0x13; 0x19, 0x28 and 0x1a with the nation's adjective, `nation_get_nationality_adjective`: push
/// 0xd; push 0x64; push text; push nation; add esp, 0x10). The rule of the club's nation (of the 28 at
/// `transfer_manager_fields::TRANSFER_RULES`, the one whose `transfer_rules::NATION_ID` equals the club's `nation()`):
/// virtual +0x20 (push 0; push message; push player; push club; mov ecx, rule) equal to 0 gives 0. The rule of the
/// current club's nation: without it, 1. The loan period (`transfer_manager_get_loan_period`: push &end_year; push
/// &end_month; push &start_year; push &start_month; push player; push contract club; push club; mov ecx, this ->
/// thiscall, ret 0x1c): start equal to end gives 1. Otherwise the date (day of the month, start; `exe::date_set`: push
/// −1; push year; push month; push day; lea ecx, date -> thiscall, ret 0x10) and virtual +0x24 (push 1; push &date;
/// push 0; push player; push current club; mov ecx, rule) different from 0 gives 1; it advances one month
/// (`exe::date_date_549f70`: push −1; push end_year; push end_month; push day; lea ecx, local -> thiscall, ret 0x10)
/// while the end date is after the date, again `exe::date_set` and the virtual (different from 0 gives 1); once past:
/// 0, with "This loan deal cannot go ahead" in the message.
/// Original: `TRANSFER_MANAGER::can_loan_player` (0x8d0040, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn transfer_manager_can_loan_player(this: usize, club: usize, player: usize, msg: usize) -> u32 {
    let this = TransferManagerFields(this);
    let player = Staff(player);
    let club = Club(club);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let period: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize) = core::mem::transmute(FN_TRANSFER_MANAGER_GET_LOAN_PERIOD);
    let current = Club(contract_club_filtered(player.addr(), true));
    let mut data = [0u8; 8];
    let pd = data.as_mut_ptr() as usize;
    exe::date_date_54a110(pd);
    let day = exe::date_get_day_of_month(G_CURRENT_DATE);
    if current.is_null() {
        return 0;
    }
    if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), player) != 0 {
        return 0;
    }
    let mut buf_name = [0u8; 0x130];
    let pn = buf_name.as_mut_ptr() as usize;
    if player.job_for_club() != job_kind::PLAYER {
        if msg != 0 {
            exe::database_format_staff_name(player, pn, 0x12c, 1);
            text(0xde1f64, 0xa8f4dc, pn);
        }
        return 0;
    }
    let mut reason: u16 = 0;
    covered!("cqd_2 club arrives");
    if exe::transfer_manager_can_club_bid_for_player(this, player, club, &mut reason, 0) == 0 { // cqd2: the club cannot reach the player
        if msg == 0 {
            return 0;
        }
        exe::database_format_staff_name(player, pn, 0x12c, 1);
        let mut adj = [0u8; 0x68];
        let pa = adj.as_mut_ptr() as usize;
        let nation = match reason {
            0x21 => {
                let gm = TransferManagerFields(read_usize(G_TRANSFER_MANAGER));
                let id = read_usize(player.addr());
                let m = gm.person_flags().wrapping_add(id.wrapping_mul(8));
                let mut c = current.addr();
                if read_u8(m) & 0x40 != 0 {
                    let a = exe::contract_manager_find_agreed_contract_offer(read_usize(G_CONTRACT_MANAGER), (id) as i32);
                    if a != 0 {
                        c = (transfer_manager_club_by_id(read_usize(a + 4))).addr();
                    } else {
                        let m = gm.person_flags().wrapping_add(read_usize(player.addr()).wrapping_mul(8));
                        write_u8(m, read_u8(m) & 0xbf);
                    }
                }
                let x = read_u8(c + club::SHORT_GENDER_NAME) as i8 as i32;
                text(0xde1f64, 0xa8f468, x, x, pn, c + club::SHORT_NAME);
                return 0;
            }
            0x27 => {
                text(msg, 0xa8f420);
                return 0;
            }
            7 => {
                text(msg, 0xa8f3c4, pn);
                return 0;
            }
            1 => {
                text(msg, 0xa8f378, pn);
                return 0;
            }
            0x12 | 0x13 => {
                text(0xde1f64, 0xa8f2bc, pn);
                return 0;
            }
            0x19 => read_usize(G_NATION_TABLE).wrapping_add(read_usize(KEY_NATION_PAYS_BASQUE).wrapping_mul(nation::SIZE)),
            0x28 => club.nation().addr(),
            0x1a => read_usize(G_NATION_TABLE).wrapping_add(read_usize(KEY_NATION_SPAIN).wrapping_mul(nation::SIZE)),
            _ => return 0,
        };
        exe::nation_get_nationality_adjective(nation, pa, 0x64, 0xd);
        let x = club.short_gender_name() as i8 as i32;
        text(0xde1f64, 0xa8f30c, x, x, 0x64, 0x64, club.addr() + club::SHORT_NAME, pa);
        return 0;
    }
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == club.nation().addr() {
            if r != 0 && rules_vfunc_20(r)(r, club.addr(), player.addr(), msg, 0) == 0 {
                return 0;
            }
            break;
        }
    }
    let mut rule = 0;
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == current.nation().addr() {
            rule = r;
            break;
        }
    }
    if rule == 0 {
        return 1;
    }
    let c2 = contract_club_filtered(player.addr(), false);
    // simplification: the original reads all four as dwords with stack leftovers in the bytes that 0x8d0590 does not write (the month is a
    // byte, the year a word); 0x54a130 and 0x549f70 only read the month byte and the year word (and ecx, 0xffff)
    let (mut im, mut ia, mut fm, mut fa) = (0u32, 0u32, 0u32, 0u32);
    period(this.addr(), club.addr(), c2, player.addr(), &mut im as *mut u32 as usize, &mut ia as *mut u32 as usize,
        &mut fm as *mut u32 as usize, &mut fa as *mut u32 as usize);
    if im as u8 == fm as u8 && ia as u16 == fa as u16 {
        return 1;
    }
    let mut month = im as u8;
    let mut year = ia;
    exe::date_set(pd, day, month as u32, year, (u32::MAX) as i32);
    let v24 = rules_vfunc_24(rule);
    if v24(rule, current.addr(), player.addr(), 0, pd, 1) != 0 {
        return 1;
    }
    loop {
        month = month.wrapping_add(1);
        if (month as i8) > 0xb {
            month = 0;
            year = year.wrapping_add(1);
        }
        let mut t = [0u8; 8];
        let p = exe::date_date_549f70((t.as_mut_ptr() as usize) as *mut [u16; 4], day, fm, fa, u32::MAX);
        let (na, nd) = (read_i16(p + cm_date::YEAR) as u16, read_i16(p));
        let (da, dd) = (read_i16(pd + cm_date::YEAR) as u16, read_i16(pd));
        if !(na > da || (na == da && nd > dd)) {
            if msg != 0 {
                text(msg, 0xa8f288);
            }
            return 0;
        }
        exe::date_set(pd, day, month as u32, year, (u32::MAX) as i32);
        if v24(rule, current.addr(), player.addr(), 0, pd, 1) != 0 {
            return 1;
        }
    }
}

/// Staff id -> person record (0x6e bytes each in G_STAFF_TABLE).
pub(crate) unsafe fn transfer_manager_staff_by_id(id: usize) -> Staff {
    Staff(read_usize(G_STAFF_TABLE).wrapping_add(id.wrapping_mul(staff::SIZE)))
}

/// Club id -> club record (0x245 bytes each in G_CLUB_TABLE).
pub(crate) unsafe fn transfer_manager_club_by_id(id: usize) -> Club {
    club_at(id as isize) // −1 gives the zeroed record (see `club_at`)
}

/// Person -> main contract (CONTRACT_MANAGER::get_contract), also written to G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn transfer_manager_get_contract_stored(person: usize) -> usize {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    c
}

/// If the offer's list at +4 has count 0, destroys and frees it and zeroes +4 (reads the count before the null check,
/// like the original).
pub(crate) unsafe fn free_empty_offer_list(offer: Offer) {
    let l = offer.exchange_players();
    if read_i16(l.addr()) != 0 {
        return;
    }
    if !l.is_null() {
        exe::drop_llist(l);
        exe::crt_operator_delete(l);
    }
    offer.set_exchange_players(Llist(0));
}

/// Cup + round index -> round entry (0x68 bytes each at [copa+0xa3]).
pub(crate) unsafe fn cup_round_entry(cup: Cup, round: u32) -> usize {
    cup.round_table().wrapping_add((round as usize).wrapping_mul(0x68))
}

/// Collects into `lista` the cup's fixtures on the round's date and slice (FIXTURE_MANAGER
/// collect_comp_fixtures_on_day); returns the count.
pub(crate) unsafe fn collect_round_fixtures(cup: Cup, data: usize, round: u32, list: Llist) -> u32 {
    // simplification: the original pushes the day, the slice and the type in registers with leftovers in the high bytes; 0x5abd90 only
    // reads the words and the bytes
    (exe::fixture_manager_collect_comp_fixtures_on_day(read_usize(G_FIXTURE_MANAGER), read_i16(data + cm_date::YEAR) as u16 as u32, read_i16(data) as u16 as u32, read_u8(cup_round_entry(cup, round) + 6) as u32,
        read_usize(read_usize(cup.addr() + 4)) as u32, round, cup.stage_index() as u32, list) as u32) & 0xffff
}

/// Fixture `f` is on the round entry's scheduled date: day, year (+cup year +0x40), slice and the league type (+0x44)
/// match.
pub(crate) unsafe fn fixture_on_round_date(cup: Cup, e: usize, f: Fixture) -> bool {
    (f.day() as i16) as u16 as i32 == read_i16(e + 3) as i32
        && (f.year() as i16) as u16 as i32 == read_u8(e + 5) as i8 as i32 + cup.year() as i32
        && f.time_slice() as i32 == read_u8(e + 6) as i8 as i32
        && f.stage_index() == cup.stage_index()
}

/// Removes the player from the offer's part-exchange list (or from his other offers), his value goes to the price, the
/// news, the computer seller's reply and the offer goes on. Ret 0x10; SEH frame with no destructor on the normal path
/// (the local list): `TRANSFER_MANAGER::remove_exchange_player(person, offer, so_esta, reason)`, from the contract
/// offer to the player (`offer_contract_to_offer_player`), the confirmation by the club (`confirm_offer_by_club`), the
/// release of the offer's players (`detach_offer_players`) and the screen. Only this one (`so_esta`): without the
/// exchange list (`offer::EXCHANGE_PLAYERS`), nothing; with the person in it (+0 of each item = id), he leaves
/// (`exe::llist_remove`), his 8-byte record (`person_flags()` + id × 8, +2) loses an offer, the news
/// (`exe::transfer_manager_post_exchange_player_removed_news` with the value = `value()` of the person + `offer::FEE`
/// of the offer and the reason) and, with the owner of the target's contract (`exe::contract_manager_get_contract`,
/// except type 5) being the computer (`exe::human_manager_is_human_club`), its answer (`ai_respond_to_bid` with &offer
/// and 1): a resolved offer (status 2, 3, 0x14, 0x10, 4, or 0xf with `offer::RESPONSE_ROUND` ≥ 3) only frees the empty
/// list; otherwise the price (`offer::FEE`) becomes the value and the offer goes on (`advance_offer_to_club_approval`).
/// At the end, the empty list is freed. Otherwise, with the person in some offer (+2 of the record): his offers by the
/// club (`get_exchange_offers_for_player` into a local list), except this one; in each, he leaves the exchange list
/// (the empty list is freed) and, from the first one that had him, the price becomes `value()` + the price, the news
/// (reason 0) and the offer goes on.
/// Original: `TRANSFER_MANAGER::remove_exchange_player` (0x8c41c0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn remove_exchange_player(this: usize, person: usize, offer: usize, so_esta: u32, reason: u32) {
    let this = TransferManagerFields(this);
    let person = Staff(person);
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    let minus_one = |p: usize| {
        let a = this.person_flags() + read_usize(p) * 8 + 2;
        write_u8(a, read_u8(a).wrapping_sub(1));
    };
    let mut offer = offer;
    if so_esta != 0 {
        let c = Contract(transfer_manager_get_contract_stored((transfer_manager_staff_by_id(read_usize(offer + offer::TARGET_STAFF_ID))).addr()));
        let owner = if !c.is_null() && c.contract_type() & 0x3f != 5 { transfer_manager_club_by_id(c.club()) } else { Club(0) };
        let swap = Llist(read_usize(offer + offer::EXCHANGE_PLAYERS));
        if swap.is_null() {
            exe::drop_llist(l);
            return;
        }
        swap.set_cursor(swap.head());
        let mut it = exe::llist_get_next(read_usize(offer + offer::EXCHANGE_PLAYERS));
        while it != 0 && read_usize(person.addr()) != read_usize(it) {
            it = exe::llist_get_next(read_usize(offer + offer::EXCHANGE_PLAYERS));
        }
        if it != 0 {
            exe::llist_remove(read_usize(offer + offer::EXCHANGE_PLAYERS), it);
            minus_one(person.addr());
            let v = person.value().wrapping_add(read_usize(offer + offer::FEE));
            exe::transfer_manager_post_exchange_player_removed_news(this, offer, person, v, reason);
            if !owner.is_null() && exe::human_manager_is_human_club(owner, 0, 1, 0, 0) == 0 {
                exe::transfer_manager_ai_respond_to_bid(this, (&mut offer) as *mut usize as usize, 1);
                let s = read_u8(offer + offer::STATUS);
                if matches!(s, 2 | 3 | 0x14 | 0x10 | 4) || (s == 0xf && read_u8(offer + offer::RESPONSE_ROUND) >= 3) {
                    free_empty_offer_list(Offer(offer));
                    exe::drop_llist(l);
                    return;
                }
            }
            covered!("cqc_7 leaves the offer exchange");
            write_usize(offer + offer::FEE, v);
            exe::transfer_manager_advance_offer_to_club_approval(this, offer);
        }
        free_empty_offer_list(Offer(offer));
    } else {
        if read_u8(this.person_flags() + read_usize(person.addr()) * 8 + 2) != 0 {
            exe::transfer_manager_get_exchange_offers_for_player(this, transfer_manager_staff_by_id(read_usize(offer + offer::TARGET_STAFF_ID)), l);
            l.set_cursor(l.head());
            let mut found = false;
            let mut it = exe::llist_get_next(l);
            while it != 0 {
                let o = Offer(read_usize(read_usize(this.addr()) + read_usize(it) * 4));
                if o.addr() != offer {
                    if !o.exchange_players().is_null() {
                        let t = o.exchange_players();
                        t.set_cursor(t.head());
                        let mut x = exe::llist_get_next(o.exchange_players());
                        while x != 0 {
                            if read_usize(person.addr()) == read_usize(x) {
                                found = true;
                                exe::llist_remove(o.exchange_players(), x);
                                minus_one(person.addr());
                                break;
                            }
                            x = exe::llist_get_next(o.exchange_players());
                        }
                        free_empty_offer_list(o);
                    }
                    if found {
                        covered!("cqc_7 leaves the other exchanges");
                        let v = person.value().wrapping_add(o.fee());
                        exe::transfer_manager_post_exchange_player_removed_news(this, o, person, v, 0);
                        o.set_fee(v);
                        exe::transfer_manager_advance_offer_to_club_approval(this, o);
                    }
                }
                it = exe::llist_get_next(l);
            }
        }
    }
    exe::drop_llist(l);
}

/// The person's work permit at the club; returns (needs, offer, granted).
///
/// Whether one is needed (`player_needs_work_permit`: push 0; push club; push person; mov ecx, this -> thiscall, ret 0xc), the person's
/// contract offer to the club (`contract_offer`: push club id; push person id; mov ecx, [0xae1050] -> thiscall, ret 8) and
/// whether it is granted (`is_work_permit_granted`: push 0; push 0; push offer; push club nation +0x53; push person; mov ecx, this ->
/// thiscall, ret 0x14, no random draw).
pub(crate) unsafe fn check_work_permit(this: TransferManagerFields, person: usize, club: Club) -> (bool, usize, bool) {
    if exe::transfer_manager_player_needs_work_permit(this, person, club, 0) == 0 {
        return (false, 0, false);
    }
    let r = exe::contract_manager_find_contract_offer(read_usize(G_CONTRACT_MANAGER), read_usize(person) as u32, read_usize(club.addr()) as u32);
    if r == 0 {
        return (true, 0, false);
    }
    (true, r, exe::transfer_manager_is_work_permit_granted(this, person, club.nation().addr(), r, 0, 0) != 0)
}

/// Checks the offer's work permits: of the target at the buyer (refused: the offer collapses, status 0x10, rescheduled
/// in 10 days, returns 0) and of each part-exchange player at the seller (refused: he leaves the exchange and his value
/// goes to the price); the news and the offer goes on. Ret 8: `TRANSFER_MANAGER::check_offer_work_permits(offer,
/// quiet)`, from the processing of the offer (status 0xa, 0x8c6880) and the completion (0x8cbc40). The owner of the
/// target's contract (`exe::contract_manager_get_contract`, `G_CONTRACT_LOOKUP_RESULT`; any type). Target
/// (`target_staff_id()`) with a permit to request at the buyer (`buyer_club_id()`) and a proposal, not granted
/// (check_work_permit): the offer collapses (`post_offer_collapsed_news` with 0x13), status `offer_status::CANCELLED`,
/// the proposals closed (`transfer_manager_close_offer_contract_offers`), the bid marks removed
/// (`clear_bid_markers_for_player` on the list manager `shortlist_manager()`: the buyer and the target, then the owner
/// of the target's contract and each exchange player), rescheduled in 10 days (`schedule_offer`) and returns 0. Granted
/// (or no proposal) and without `quiet`: the grant news (`exe::transfer_manager_post_work_permit_granted_news`). Then,
/// each exchange player (`exchange_players()`) at the owner of the target's contract: refused, the news
/// (`exe::transfer_manager_post_exchange_player_permit_refused_news` with value `value()` + the price), he leaves the
/// exchange (`exe::llist_remove`), his 8-byte record loses an offer and the price (`fee()`) becomes the value; granted
/// without `quiet`, the news. The empty list is freed; without `quiet`, the offer goes on
/// (`advance_offer_to_club_approval`). Returns 1.
/// Original: `TRANSFER_MANAGER::check_offer_work_permits` (0x8c7690, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn check_offer_work_permits(this: usize, offer: usize, quiet: u32) -> u32 {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let target = transfer_manager_staff_by_id(offer.target_staff_id());
    let buyer = transfer_manager_club_by_id(offer.buyer_club_id());
    let c = transfer_manager_get_contract_stored(target.addr());
    let owner = if c != 0 { transfer_manager_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) };
    let (precisa, proposta, concedida) = check_work_permit(this, target.addr(), buyer);
    if precisa {
        if proposta != 0 && !concedida {
            covered!("cqc_7 permit refused");
            exe::transfer_manager_post_offer_collapsed_news(this, offer, buyer, 0x13);
            offer.set_status(offer_status::CANCELLED); // cqc7: the offer falls through over the permit
            exe::transfer_manager_close_offer_contract_offers(this, offer);
            let target = transfer_manager_staff_by_id(offer.target_staff_id());
            let c = transfer_manager_get_contract_stored(target.addr());
            let owner = if c != 0 { transfer_manager_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) };
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), transfer_manager_club_by_id(offer.buyer_club_id()), target);
            if !offer.exchange_players().is_null() {
                let t = offer.exchange_players();
                t.set_cursor(t.head());
                let mut it = exe::llist_get_next(offer.exchange_players());
                while it != 0 {
                    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), owner, transfer_manager_staff_by_id(read_usize(it)));
                    it = exe::llist_get_next(offer.exchange_players());
                }
            }
            exe::transfer_manager_schedule_offer(this, offer, 0xa, 0);
            return 0;
        }
        if quiet == 0 {
            exe::transfer_manager_post_work_permit_granted_news(this, target, buyer, offer);
        }
    }
    if !offer.exchange_players().is_null() {
        let t = offer.exchange_players();
        t.set_cursor(t.head());
        let mut it = exe::llist_get_next(offer.exchange_players());
        while it != 0 {
            let x = Staff((transfer_manager_staff_by_id(read_usize(it))).addr());
            let (precisa, proposta, concedida) = check_work_permit(this, x.addr(), owner);
            if precisa {
                if proposta != 0 && !concedida {
                    covered!("cqc_7 exchange refused by the permit");
                    let v = x.value().wrapping_add(offer.fee());
                    exe::transfer_manager_post_exchange_player_permit_refused_news(this, offer, x, v);
                    exe::llist_remove(offer.exchange_players(), it);
                    let a = this.person_flags() + read_usize(x.addr()) * 8 + 2;
                    write_u8(a, read_u8(a).wrapping_sub(1));
                    offer.set_fee(v);
                } else if quiet == 0 {
                    exe::transfer_manager_post_work_permit_granted_news(this, x, owner, offer);
                }
            }
            it = exe::llist_get_next(offer.exchange_players());
        }
        free_empty_offer_list(offer);
    }
    if quiet == 0 {
        exe::transfer_manager_advance_offer_to_club_approval(this, offer);
    }
    1
}

/// Person -> club of their contract (stored in G_CONTRACT_LOOKUP_RESULT); 0 without contract, or for type 5 (+0x35)
/// when `sem_5`.
pub(crate) unsafe fn contract_club_filtered(person: usize, without_5: bool) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() || (without_5 && c.contract_type() & 0x3f == 5) {
        0
    } else {
        (transfer_manager_club_by_id(c.club())).addr()
    }
}

/// Club is controlled by a human manager (HUMAN_MANAGER is_human_club with 0,1,0,0).
pub(crate) unsafe fn transfer_manager_is_human_club(club: usize) -> bool {
    exe::human_manager_is_human_club(club, 0, 1, (0) as u32, 0) != 0
}

/// Reschedules the offer `dias` days ahead (TRANSFER_MANAGER::schedule_offer, 0 slices).
pub(crate) unsafe fn schedule_offer_days(this: TransferManagerFields, o: Offer, days: u32) {
    exe::transfer_manager_schedule_offer(this, o, days, 0);
}

/// Next node of a game LLIST (`next_list_item`), advancing its cursor.
pub(crate) unsafe fn transfer_manager_llist_next(l: Llist) -> usize {
    (exe::llist_get_next(l) as u32) as usize
}

/// The block that `0x8c63a0` repeats: clears shortlist bid markers.
///
/// Takes the club of the target's contract (without looking at type 5); the buyer's (`+8`) bids for the target (`+0xc`)
/// are unmarked on the watch list (`0x84aeb0`: push player; push club; mov ecx, [this+0x856] -> thiscall, ret 8), and
/// so are those of the contract club for each player in the exchange (list at `+4`, cursor at the start).
pub(crate) unsafe fn clear_offer_bid_markers(this: TransferManagerFields, o: Offer) {
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let current = contract_club_filtered(target.addr(), false);
    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), transfer_manager_club_by_id(o.buyer_club_id()), target);
    let l = o.exchange_players();
    if l.is_null() {
        return;
    }
    l.set_cursor(l.head());
    loop {
        let p = transfer_manager_llist_next(o.exchange_players());
        if p == 0 {
            break;
        }
        exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), current, transfer_manager_staff_by_id(read_usize(p)));
    }
}

/// One slice of the transfer day: window notices, overdue offers rescheduled, the slice's bucket processed; in slice 2
/// the base date moves to tomorrow, instalments at month end, nation rules; on day 100 the +0x1e of non-EU persons at
/// the club for years. Ret 8; SEH frame with no destructor on the normal path (the local dates):
/// `TRANSFER_MANAGER::daily_update(today, slice)`. Without a base date (year `transfer_manager_fields::CURRENT_YEAR`
/// zeroed), it becomes today (`exe::date_operator_3d`: push today; push out; lea ecx, `[this +
/// transfer_manager_fields::CURRENT_DATE]` -> thiscall, ret 8) and slice `transfer_manager_fields::CURRENT_SLICE`
/// today's. Only with today equal to the base and the slice equal to `transfer_manager_fields::CURRENT_SLICE`: in slice
/// 0 the window notices (`update_transfer_window_news`: push today; mov ecx, this -> thiscall, ret 4); on a day that is
/// a multiple of 7, each overdue offer (date `offer::DUE_DATE`/`offer::DUE_YEAR` before today; status `offer::STATUS`
/// not 0x13, 7, 8 or 0xa) is rescheduled for tomorrow (`schedule_offer` with 1 day); slice
/// `transfer_manager_fields::CURRENT_SLICE` goes up 1; the free transfer queue (`process_free_transfer_queue`: mov ecx,
/// this -> thiscall, ret 0); the current bucket (0xe-byte lists at this+0x18 +
/// 0xe·(3·`transfer_manager_fields::DAY_CURSOR` + slice), cursor at the start): each valid index of vector `[this]`
/// (count `transfer_manager_fields::OFFER_CAPACITY`) with today's offer and of this slice (`offer::DUE_SLICE`) is
/// processed (`process_due_offer`: push slot; mov ecx, this -> thiscall, ret 4); the bucket is emptied
/// (`exe::llist_clear`). In slice 2: the base becomes tomorrow (`exe::date_add_days` push 1; push out; mov ecx, base ->
/// thiscall, ret 8 and `exe::date_operator_3d`), `transfer_manager_fields::CURRENT_SLICE` goes back to 0,
/// `transfer_manager_fields::DAY_CURSOR` goes up (from 49 back to 0); when the month changes from today to tomorrow
/// (`exe::date_get_month`: mov ecx, date -> thiscall, ret 0), the instalments (`pay_transfer_instalments`); on day 0,
/// the old transfers to the archives (`exe::transfer_manager_clear_old_past_transfers`) and the work permits
/// (`update_work_permits`); virtual +0 of each of the 28 nation rules (`[this +
/// transfer_manager_fields::TRANSFER_RULES]`, push today; mov ecx, rules); on a day that is a multiple of 7, the
/// permits again. In slice 0 (other than slice 2), the future transfers (`process_due_future_transfers`). On day 100 of
/// slice 2: the day-100 dates of 5, 2 and 10 years ago (`exe::new_date`: push year; push 0x64; lea ecx, local ->
/// thiscall, ret 8) and, for each person (0x6e-byte records in `G_STAFF_TABLE`, count `G_STAFF_COUNT`, reread) with
/// date +0x3e/+0x40 before the 2-year one, a club (`[[staff::CLUB_JOB] + club::NATION]`) in a nation (`[+0x71]`) with
/// id `KEY_CONTINENT_EUROPE` and not EU-eligible there (`database_is_staff_eu_national`: push club; push person; add
/// esp, 8 -> cdecl): `staff::SECOND_NATION` (the second nationality) = the club's nation (`club::NATION`), if it is
/// `KEY_NATION_SPAIN` or `KEY_NATION_PORTUGAL`; if the date is before the 5-year one and it is not `KEY_NATION_ITALY`,
/// `KEY_NATION_FINLAND` or `KEY_NATION_RUSSIA`; or if the date is before the 10-year one.
/// Original: `TRANSFER_MANAGER::daily_update` (0x8c5880, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_manager_daily_update(this: usize, today: usize, slice: u32) {
    let community: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(FN_DATABASE_IS_STAFF_EU_NATIONAL);
    let f = slice as u8;
    let mut t20 = [0u8; 8];
    if read_i16(this + transfer_manager_fields::CURRENT_YEAR) == 0 {
        exe::date_operator_3d(this + transfer_manager_fields::CURRENT_DATE, t20.as_mut_ptr() as usize, today);
        write_u8(this + transfer_manager_fields::CURRENT_SLICE, f);
    }
    if read_i16(today + cm_date::YEAR) != read_i16(this + transfer_manager_fields::CURRENT_YEAR) || read_i16(today) != read_i16(this + transfer_manager_fields::CURRENT_DATE) || read_u8(this + transfer_manager_fields::CURRENT_SLICE) != f {
        return;
    }
    if f == 0 {
        exe::transfer_manager_update_transfer_window_news(this, today);
    }
    if read_i16(today) as i32 % 7 == 0 {
        let mut i: i32 = 0;
        while i < read_usize(this + transfer_manager_fields::OFFER_CAPACITY) as i32 {
            let o = read_usize(read_usize(this).wrapping_add((i as usize).wrapping_mul(4)));
            if o != 0 {
                let (ha, oa) = (read_i16(today + cm_date::YEAR) as u16, read_i16(o + offer::DUE_YEAR) as u16);
                let expired = ha > oa || (ha == oa && read_i16(today) > read_i16(o + offer::DUE_DATE));
                let s = read_u8(o + offer::STATUS);
                if expired && s != 0x13 && s != 7 && s != 8 && s != 0xa {
                    schedule_offer_days(TransferManagerFields(this), Offer(o), 1);
                }
            }
            i += 1;
        }
    }
    write_u8(this + transfer_manager_fields::CURRENT_SLICE, read_u8(this + transfer_manager_fields::CURRENT_SLICE).wrapping_add(1));
    exe::transfer_manager_process_free_transfer_queue(this);
    let balde = |this: usize| {
        let k = (read_u8(this + transfer_manager_fields::DAY_CURSOR) as i8 as i32) * 3 + f as i8 as i32;
        this.wrapping_add((k as isize * 0xe) as usize).wrapping_add(0x18)
    };
    let l = Llist(balde(this));
    l.set_cursor(l.head());
    loop {
        let p = transfer_manager_llist_next(Llist(balde(this)));
        if p == 0 {
            break;
        }
        let idx = read_usize(p) as i32;
        if idx < read_usize(this + transfer_manager_fields::OFFER_CAPACITY) as i32 && idx >= 0 {
            let slot = read_usize(this).wrapping_add(idx as usize * 4);
            let o = read_usize(slot);
            if o != 0 && read_i16(today + cm_date::YEAR) == read_i16(o + offer::DUE_YEAR) && read_i16(today) == read_i16(o + offer::DUE_DATE)
                && read_u8(o + offer::DUE_SLICE) == f { // cqd1: a oferta desta fatia
                covered!("cqd_1 offer of the day");
                exe::transfer_manager_process_due_offer(this, slot);
            }
        }
    }
    exe::llist_clear(balde(this));
    if f == 2 {
        let (mut t28, mut t30) = ([0u8; 8], [0u8; 8]);
        let r = exe::date_add_days(this + transfer_manager_fields::CURRENT_DATE, t28.as_mut_ptr() as usize, 1);
        exe::date_operator_3d(this + transfer_manager_fields::CURRENT_DATE, t30.as_mut_ptr() as usize, r);
        write_u8(this + transfer_manager_fields::CURRENT_SLICE, 0);
        let j = read_u8(this + transfer_manager_fields::DAY_CURSOR).wrapping_add(1);
        write_u8(this + transfer_manager_fields::DAY_CURSOR, j);
        if (j as i8) >= 0x32 {
            write_u8(this + transfer_manager_fields::DAY_CURSOR, 0);
        }
        let tomorrow = exe::date_add_days(today, t30.as_mut_ptr() as usize, 1);
        let m = exe::date_get_month(today);
        if m != exe::date_get_month(tomorrow) {
            covered!("cqd_1 instalments of the month");
            exe::transfer_manager_pay_transfer_instalments(this); // cqd1: the instalments at the turn of the month
        }
        if read_i16(today) == 0 {
            exe::transfer_manager_clear_old_past_transfers(this);
            exe::transfer_manager_update_work_permits(this);
        }
        for k in 0..0x1c {
            let r = read_usize(this + transfer_manager_fields::TRANSFER_RULES + k * 4);
            if r != 0 {
                let v: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(read_usize(read_usize(r)));
                v(r, today);
            }
        }
        if read_i16(today) as i32 % 7 == 0 {
            exe::transfer_manager_update_work_permits(this);
        }
    } else if f == 0 {
        exe::transfer_manager_process_due_future_transfers(this);
    }
    if read_i16(today) != 100 || f != 2 {
        return;
    }
    // simplification: the original pushes the year in eax with leftover in the high 16 bits; 0x549ef0 only reads the words
    let year = read_i16(today + cm_date::YEAR) as u16;
    let (mut d5, mut d2, mut d10) = ([0u8; 8], [0u8; 8], [0u8; 8]);
    let p5 = exe::new_date(d5.as_mut_ptr() as usize, 100, year.wrapping_sub(5) as u32);
    let p2 = exe::new_date(d2.as_mut_ptr() as usize, 100, year.wrapping_sub(2) as u32);
    let p10 = exe::new_date(d10.as_mut_ptr() as usize, 100, year.wrapping_sub(10) as u32);
    let mut s = read_usize(G_STAFF_TABLE);
    let mut i: i32 = 0;
    while i < read_usize(G_STAFF_COUNT) as i32 {
        if meets_residency_naturalisation(Staff(s), p2, p5, p10, community) {
            write_usize(s + staff::SECOND_NATION, read_usize(read_usize(s + staff::CLUB_JOB) + club::NATION));
        }
        i += 1;
        s += 0x6e;
    }
}

/// Condition for day 100 of `transfer_manager_daily_update`: the person's date (+0x3e/+0x40) is older than the 2/5/10-year threshold of the
/// club's European non-member nation (Spain/Portugal 2, most 5, Italy/Finland/Russia 10) [inference: residency
/// naturalisation].
pub(crate) unsafe fn meets_residency_naturalisation(s: Staff, p2: usize, p5: usize, p10: usize, community: unsafe extern "C" fn(usize, usize) -> u32) -> bool {
    let before = |d: usize| {
        let (da, sa) = (read_i16(d + cm_date::YEAR) as u16, (s.date_joined_club_year() as i16) as u16);
        da > sa || (da == sa && read_i16(d) > (s.date_joined_club() as i16))
    };
    if !before(p2) {
        return false;
    }
    let j = s.club_job();
    if j.is_null() {
        return false;
    }
    let c = j.nation();
    if c.is_null() {
        return false;
    }
    let n = c.continent();
    if n == 0 || read_usize(n) != read_usize(KEY_CONTINENT_EUROPE) || community(s.addr(), c.addr()) != 0 {
        return false;
    }
    let id = read_usize(c.addr());
    if id == read_usize(KEY_NATION_SPAIN) || id == read_usize(KEY_NATION_PORTUGAL) {
        return true;
    }
    if before(p5) && id != read_usize(KEY_NATION_ITALY) && id != read_usize(KEY_NATION_FINLAND) && id != read_usize(KEY_NATION_RUSSIA) {
        return true;
    }
    before(p10)
}

/// Dispatches the offer due today by its status: seller response, acceptance, player contract, permits, completion,
/// removal or a new round of the offer. Ret 4; SEH frame (the local lists, built by `exe::new_llist` and destroyed by
/// `exe::drop_llist` in the same order): `TRANSFER_MANAGER::process_due_offer(slot)`, the offer that falls due today,
/// by status `status()`. The seller is the club of the target's contract (`target_staff_id()`; except type 5), the
/// buyer `buyer_club_id()`.
///
/// - 0: without a seller, the bid acceptance (`accept_transfer_bid`: push 0; push slot -> thiscall, ret 8). Human
/// seller: status 4, 14 days (`schedule_offer`) and the bids unmarked (clear_offer_bid_markers). Otherwise, without
/// flag `offer::OFFER_TYPE` = 1, the AI's answer (`ai_respond_to_bid`: push 0; push slot, ret 8); with it, the seller's
/// prediction (`shortlist_manager_predict_selling_club_response`, stdcall(seller, target, 0 i64, buyer, −1 i64, 1): ecx
/// = `shortlist_manager()` is not read): refusal, the loan refusal (`reject_loan_offer`: push 0; push 0; push slot ->
/// thiscall, ret 0xc); accepted, the decision (`schedule_decision_for_transfer`: push offer; mov ecx,
/// `G_CONTRACT_MANAGER` -> thiscall, ret 4), status 8 and the acceptance news (`post_offer_accepted_news`: push offer,
/// ret 4); with the decision, the refusal-to-move news (`post_player_rejects_move_news`: push 0; push offer, ret 8),
/// status 0xf, `offer::RESPONSE_ROUND` = 3, the bids unmarked, 10 days, and if the offer and those of the list at +0
/// are closed (`transfer_offer_closed`, stdcall(offer)), bit 0 of the target's 8-byte record in `person_flags()` is
/// cleared.
///
/// - 2, 3, 4, 0xf, 0x10, 0x14: with 0xf and `response_round()` < 3, `offer::RESPONSE_ROUND` = 3 and 10 days; otherwise
/// the offer is removed (`remove_offer`: push offer, ret 4).
///
/// - 1: human buyer: status 4, the bids unmarked and 10 days; otherwise
/// `exe::transfer_manager_submit_loan_contract_offer` (push slot, ret 4) with `offer::OFFER_TYPE` = 1 or
/// `exe::transfer_manager_review_ai_club_bid` (push 0; push slot, ret 8).
///
/// - 5, 6: human buyer: status 9 and 10 days; otherwise the contract to the target (`offer_contract_to_offer_player`:
/// push offer; push target; push buyer, ret 0xc).
///
/// - 7 with an exchange (`exchange_players()`): human seller: status 8 and 10 days; otherwise, on a copy of the list
/// (`exe::llist_copy_from`: push list; lea ecx, local, ret 4), the contract to each exchange player until the offer
/// becomes active.
///
/// - 0xa: the permits (`check_offer_work_permits`: push 0; push offer, ret 8). 0xe: the completion
/// (`try_complete_offer`: push 0; push offer, ret 8).
///
/// - 0x11, 0x12: status 0; with `terms_state()`, the offer passes to the clubs (`advance_offer_to_club_approval`: push
/// offer, ret 4); otherwise, with a human manager at the contract club (`news_club_has_human_manager`, stdcall(club):
/// ecx = `G_NEWS` is not read), the offer-made news (`post_offer_made_news`: push offer, ret 4) and 28 days; otherwise
/// the offer value (`exe::transfer_offer_get_weighted_value`: mov ecx, offer -> thiscall(offer, 0, 0, 0, 0, 1), ret
/// 0x14) and the seller's prediction (seller, target, value, buyer, −1, 0): 0 accepts (`accept_transfer_bid`), 1 or 2
/// refuses (`reject_transfer_offer`: push 0; push 0; push slot, ret 0xc).
/// Original: `TRANSFER_MANAGER::process_due_offer` (0x8c63a0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn process_due_offer(this: usize, slot: usize) {
    let mut l1 = [0u8; 0x10];
    exe::new_llist(l1.as_mut_ptr() as usize);
    process_due_offer_body(TransferManagerFields(this), slot);
    exe::drop_llist(l1.as_mut_ptr() as usize);
}

/// Body of TRANSFER_MANAGER::process_due_offer (`process_due_offer`): advances the offer in slot `vaga` by its status (AI
/// response, rejection, contract, permits, completion, news, rescheduling).
pub(crate) unsafe fn process_due_offer_body(this: TransferManagerFields, slot: usize) {
    let human_manager_record_checked: unsafe extern "stdcall" fn(usize) -> u32 = core::mem::transmute(FN_NEWS_CLUB_HAS_HUMAN_MANAGER);
    let o = Offer(read_usize(slot));
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let seller = contract_club_filtered(target.addr(), true);
    let buyer = transfer_manager_club_by_id(o.buyer_club_id());
    let s = o.status();
    if s == 0 {
        if seller == 0 {
            exe::transfer_manager_accept_transfer_bid(this, slot, 0);
            return;
        }
        if transfer_manager_is_human_club(seller) {
            o.set_status(offer_status::LAPSED);
            schedule_offer_days(this, o, 0xe);
            clear_offer_bid_markers(this, o);
            return;
        }
        if read_u8(read_usize(slot) + offer::OFFER_TYPE) != 1 {
            covered!("cqd_1 AI reply");
            exe::transfer_manager_ai_respond_to_bid(this, slot, 0); // cqd1: the AI response to the bid
            return;
        }
        if exe::shortlist_manager_predict_selling_club_response(seller, target, 0, buyer, -1, 1) != 0 {
            exe::transfer_manager_reject_loan_offer(this, slot, 0, 0);
            return;
        }
        let r = exe::contract_manager_schedule_decision_for_transfer(read_usize(G_CONTRACT_MANAGER), read_usize(slot));
        write_u8(read_usize(slot) + offer::STATUS, 8);
        exe::transfer_manager_post_offer_accepted_news(this, read_usize(slot));
        if r == 0 {
            return;
        }
        exe::transfer_manager_post_player_rejects_move_news(this, read_usize(slot), 0);
        write_u8(read_usize(slot) + offer::STATUS, 0xf);
        write_u8(read_usize(slot) + offer::RESPONSE_ROUND, 3);
        clear_offer_bid_markers(this, Offer(read_usize(slot)));
        schedule_offer_days(this, Offer(read_usize(slot)), 0xa);
        let o3 = Offer(read_usize(slot));
        if exe::transfer_offer_is_closed(o3) == 0 {
            return;
        }
        let l = read_usize(o3.addr());
        if l != 0 {
            write_usize(l + llist::CURSOR, read_usize(l + llist::HEAD));
            loop {
                let p = transfer_manager_llist_next(Llist(read_usize(o3.addr())));
                if p == 0 {
                    break;
                }
                if exe::transfer_offer_is_closed(read_usize(read_usize(this.addr()).wrapping_add(read_usize(p).wrapping_mul(4)))) == 0 {
                    return;
                }
            }
        }
        let m = this.person_flags().wrapping_add(o3.target_staff_id().wrapping_mul(8));
        if read_u8(m) & 1 != 0 {
            write_u8(m, read_u8(m) & 0xfe);
        }
        return;
    }
    if matches!(s, 2 | 3 | 4 | 0xf | 0x10 | 0x14) {
        if s == 0xf && o.response_round() < 3 {
            o.set_response_round(3);
            schedule_offer_days(this, o, 0xa);
        } else {
            exe::transfer_manager_remove_offer(this, o);
        }
        return;
    }
    if s == 1 {
        if transfer_manager_is_human_club(buyer.addr()) {
            o.set_status(offer_status::LAPSED);
            clear_offer_bid_markers(this, o);
            schedule_offer_days(this, o, 0xa);
        } else if read_u8(read_usize(slot) + offer::OFFER_TYPE) == 1 {
            exe::transfer_manager_submit_loan_contract_offer(this, slot);
        } else {
            exe::transfer_manager_review_ai_club_bid(this, slot, 0);
        }
        return;
    }
    if s == 5 || s == 6 {
        if transfer_manager_is_human_club(buyer.addr()) {
            o.set_status(offer_status::AWAITING_HUMAN_CONTRACT_OFFER);
            schedule_offer_days(this, o, 0xa);
        } else {
            covered!("cqd_1 contract to the player");
            exe::transfer_manager_offer_contract_to_offer_player(this, buyer, transfer_manager_staff_by_id(o.target_staff_id()), o); // cqd1: the contract to the target
        }
        return;
    }
    if !o.exchange_players().is_null() && s == 7 {
        if transfer_manager_is_human_club(seller) {
            o.set_status(offer_status::AWAITING_PLAYER_DECISION);
            schedule_offer_days(this, o, 0xa);
            return;
        }
        let mut l2 = [0u8; 0x10];
        let l = l2.as_mut_ptr() as usize;
        exe::new_llist(l);
        exe::llist_copy_from(l, o.exchange_players());
        write_usize(l + llist::CURSOR, read_usize(l + llist::HEAD));
        loop {
            let p = transfer_manager_llist_next(Llist(l));
            if p == 0 {
                break;
            }
            exe::transfer_manager_offer_contract_to_offer_player(this, seller, transfer_manager_staff_by_id(read_usize(p)), o);
            let s2 = o.status();
            if matches!(s2, 2 | 3 | 4 | 0x10 | 0x14) || (s2 == 0xf && o.response_round() >= 3) {
                break;
            }
        }
        exe::drop_llist(l);
        return;
    }
    if s == 0xa {
        exe::transfer_manager_check_offer_work_permits(this, o, 0);
        return;
    }
    if s == 0xe {
        exe::transfer_manager_try_complete_offer(this, o, 0);
        return;
    }
    if s != 0x11 && s != 0x12 {
        return;
    }
    o.set_status(offer_status::SUBMITTED);
    if o.terms_state() != terms_state::NONE {
        exe::transfer_manager_advance_offer_to_club_approval(this, o);
        return;
    }
    let club = contract_club_filtered((transfer_manager_staff_by_id(o.target_staff_id())).addr(), false);
    if human_manager_record_checked(club) != 0 {
        exe::transfer_manager_post_offer_made_news(this, o);
        schedule_offer_days(this, o, 0x1c);
        return;
    }
    let v = exe::transfer_offer_get_weighted_value(o, 0, 0, 0, 0, 1);
    let r = exe::shortlist_manager_predict_selling_club_response(seller, transfer_manager_staff_by_id(o.target_staff_id()), v as i64, buyer, -1, 0);
    if r == 0 {
        exe::transfer_manager_accept_transfer_bid(this, slot, 0);
    } else if (r as i8) > 0 && (r as i8) <= 2 {
        exe::transfer_manager_reject_transfer_offer(this, (slot) as usize as *mut usize, 0, 0);
    }
}

/// Checks an offer's restrictions: completion date, board veto, budget (1.1 times, plus the shortlist offers), squad
/// room and the nation rule; 0 allows, 1 or 2 block. Ret 0x10; SEH frame (the local date and list, the list built by
/// `exe::new_llist` and destroyed by `exe::drop_llist`): `TRANSFER_MANAGER::check_offer_restrictions(o, decides,
/// reason, without_squad)`; 0 allows, 1 or 2 block. The buyer is `buyer_club_id()`, the target `target_staff_id()` and
/// the seller the club of his contract (except type 5).
///
/// - With `completion_timing()` & 0xf and status not `offer_status::FUTURE_TRANSFER`: the completion date
/// (`transfer_manager_get_offer_completion_date`: push &date; push offer, ret 8) goes into the reason; a reason
/// different from 0 gives 2; today before the date gives 0.
///
/// - Without `without_squad`, a target with a player sheet (`player()`) and type 11..15 in `job_type()`
/// (`exe::database_is_player_job`, cdecl of the byte): the decider is the seller with `pre_contract()` = 0 and the
/// seller not obliged to accept (`transfer_manager_selling_club_must_accept`, stdcall(offer, 0, 0)), or the decider is
/// the buyer: the veto (`check_board_veto`: push reason; push decider; push target; push seller; push buyer; push
/// offer, ret 0x18) gives 2.
///
/// - The buyer's budget (`get_club_finance`: push buyer; mov ecx, `G_FINANCE_TABLE`, ret 4;
/// `exe::finance_get_transfer_budget`: push 0 ×4; push target; mov ecx, finances, ret 0x14, returns i64; negative
/// becomes 0) rounded to the next step (`exe::cash_step_up`: push 4; lea ecx, &money, ret 4) and the offer value
/// (`exe::transfer_offer_get_total_value`: mov ecx, offer -> thiscall(offer, 0, 1, 1, 0), ret 0x10). The decider is the
/// buyer: value > budget × 1.1: reason 3; a human buyer gives 1; otherwise the budget plus the `fee()` of the buyer's
/// offers (`find_club_offer_for_player`: push 0; push buyer; push person, ret 0xc) for the players on his scouting list
/// (`collect_club_shortlist_entries`: push &list; push buyer; mov ecx, `shortlist_manager()`, ret 8) exceeding the
/// value gives 1, otherwise 2. Within budget, no room in the squad (`check_squad_limits`: push reason; push
/// without_squad; push offer; push club, ret 0x10) gives 1.
///
/// - The decider is the seller: no room in his squad gives 1. Reason 0. With an exchange (`exchange_players()`) or type
/// 11..15: the rule of the decider's nation (`[this + transfer_manager_fields::TRANSFER_RULES]`, the one whose
/// `transfer_rules::NATION_ID` equals the decider's `nation()`): virtual `transfer_rules_vtable::CAN_MAKE_OFFER` (push
/// reason; push `G_CURRENT_DATE`; push decider; push offer; mov ecx, rule) different from 0 gives 0; reason 9 with
/// `completion_timing()` & 0xf = 5 gives 0; otherwise 2. No rule: 0.
/// Original: `TRANSFER_MANAGER::check_offer_restrictions` (0x8cfc90, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn check_offer_restrictions(this: usize, o: usize, decides: usize, reason: *mut u16, without_squad: u32) -> u8 {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let decides = Club(decides);
    let mut data = [0u8; 8];
    let pd = data.as_mut_ptr() as usize;
    exe::date_date_54a110(pd);
    let buyer = transfer_manager_club_by_id(o.buyer_club_id());
    let target = Staff((transfer_manager_staff_by_id(o.target_staff_id())).addr());
    let seller = contract_club_filtered(target.addr(), true);
    if o.completion_timing() & 0xf != 0 && o.status() != offer_status::FUTURE_TRANSFER {
        let r = exe::transfer_manager_get_offer_completion_date(this, o, pd);
        if !reason.is_null() {
            *reason = r;
        }
        if r != 0 {
            return 2;
        }
        let (ha, da) = (read_i16(G_CURRENT_DATE_YEAR) as u16, read_i16(pd + cm_date::YEAR) as u16);
        if ha < da || (ha == da && read_i16(G_CURRENT_DATE) < read_i16(pd)) {
            return 0;
        }
    }
    if without_squad == 0 && !target.player().is_null() && exe::database_is_player_job(o.job_type() as i8) != 0 {
        let mut vetar = false;
        if decides.addr() == seller && o.pre_contract() == 0 && exe::transfer_manager_selling_club_must_accept(o, 0, (0) as u32) == 0 {
            vetar = true;
        } else if decides == buyer {
            vetar = true;
        }
        if vetar && exe::transfer_manager_check_board_veto(this, o, buyer, seller, target, decides, reason) != 0 {
            return 2;
        }
    }
    let mut b = exe::finance_get_transfer_budget(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), buyer), target.addr() as u32, 0, 0, 0, 0);
    if b < 0 {
        b = 0;
    }
    let mut money = b as u32;
    // fix (DEFEITOS_DO_ORIGINAL 0x8cfe51): the original extends the rounded budget with cdq; near 2.147 billion the
    // rounding passes the limit and it turns negative ("do not currently have enough funds"); taken unsigned
    let v = exe::cash_step_up(&mut money as *mut u32 as usize, 4) as u32 as i64;
    if (v as i32) < 0 {
        fixed!("0x8cfe51", "rounded budget {} taken unsigned (the original would take {})", v, v as i32);
    }
    let t = exe::transfer_offer_get_total_value(o, 0, 1, 1, 0);
    if decides == buyer {
        covered!("cqd_1 budget");
        if t as f64 > v as f64 * 1.1 { // cqd1: acima do orçamento
            if !reason.is_null() {
                *reason = 3;
            }
            if transfer_manager_is_human_club(buyer.addr()) {
                return 1;
            }
            let mut l = [0u8; 0x10];
            let pl = Llist(l.as_mut_ptr() as usize);
            exe::new_llist(pl);
            exe::shortlist_manager_collect_club_shortlist_entries(this.shortlist_manager(), buyer, pl);
            pl.set_cursor(pl.head());
            let mut sum = v;
            loop {
                let p = transfer_manager_llist_next(pl);
                if p == 0 {
                    break;
                }
                let x = Offer(exe::transfer_manager_find_club_offer_for_player(this, transfer_manager_staff_by_id(read_usize(p)), buyer, 0));
                if !x.is_null() {
                    sum = sum.wrapping_add(x.fee() as i32 as i64);
                }
            }
            exe::drop_llist(pl);
            return if sum > t as i64 { 1 } else { 2 };
        }
        if exe::transfer_manager_check_squad_limits(this, buyer, o, without_squad, reason) == 0 {
            return 1;
        }
    }
    if seller == decides.addr() && exe::transfer_manager_check_squad_limits(this, seller, o, without_squad, reason) == 0 {
        return 1;
    }
    if !reason.is_null() {
        *reason = 0;
    }
    if o.exchange_players().is_null() && exe::database_is_player_job(o.job_type() as i8) == 0 {
        return 0;
    }
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == decides.nation().addr() {
            if r == 0 {
                return 0;
            }
            let rule: unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32 =
                core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::CAN_MAKE_OFFER));
            if rule(r, o.addr(), decides.addr(), G_CURRENT_DATE, reason) != 0 {
                return 0;
            }
            if *reason == 9 && o.completion_timing() & 0xf == 5 {
                return 0;
            }
            return 2;
        }
    }
    0
}

/// Contract record -> club record (id at +4); 0 for no contract, type not checked.
pub(crate) unsafe fn transfer_manager_club_of_contract(c: Contract) -> usize {
    if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() }
}

/// Calls the finance routine `rotina` (sales `add_players_sold` or purchases `pay_players_bought`) on finances `fin` with the value
/// sign-extended to 64 bits.
pub(crate) unsafe fn post_finance_amount(routine: usize, fin: usize, v: i32) {
    let f: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(routine);
    f(fin, v as u32, (v >> 31) as u32);
}

/// Constructs a local news item of the given type (NEWSITEM::NEWSITEM).
pub(crate) unsafe fn transfer_manager_construct_news_item(n: usize, kind: u32) {
    exe::new_newsitem(n, kind, 0);
}

/// Sends a news item to the club's manager (G_NEWS send_to_club_manager).
pub(crate) unsafe fn send_news_to_club_manager(n: usize, club: usize) {
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
}

/// The comparers' rehearsal: the copy runs without the news items and without the club totals (`add_transfer_totals`), which
/// allocate or deliver and cannot run twice. FORMER_CLUB_FEE_DELIVERIES counts the deliveries the original routine
/// would make (they may change [0xae1080] through the automatic reply of a human on holiday).
pub(crate) static FORMER_CLUB_FEE_DRY_RUN: AtomicBool = AtomicBool::new(false);
pub(crate) static FORMER_CLUB_FEE_DELIVERIES: AtomicU32 = AtomicU32::new(0);

/// Pays former clubs their fee cuts: for a player over 22, (offer fee / 20) / sum of weights × the weight of each of up
/// to five former clubs goes into the buyer's sales; news 0xfc3 goes to the former club when the cut exceeds 11 ×
/// reputation − 10000. Ret 4; SEH frame without a destructor; this is not used:
/// `TRANSFER_MANAGER::pay_former_club_fee_cuts(o)`, from a completed transfer with a fee (`fee()`) of a player without
/// +0x69 (`finalise_transfer`). A player (`target_staff_id()` of the offer) over 22 years old (`age()`): news 0xfc3
/// (local; 0 = id, 1..3 = the `names::ID` of `first_name()`/`second_name()`/`common_name()`, 4 = the buyer
/// `buyer_club_id()`, 7 = the contract club or −1); the sum (16 bits) of the weights (byte
/// `staff_state::FORMER_CLUB_WEIGHT`) of the five former-club slots of the 79-byte record (`G_STAFF_STATE_TABLE`, step
/// 5, club at `staff_state::FORMER_CLUB_ID`, −1 = empty slot; a sum of 0 becomes 1). Each slot with a club: ((fee / 20)
/// / sum) × weight (a weight below 1 counts as 1) goes into the sales of the BUYER's finances
/// (`european_cup_club_finance` with `buyer_club_id()`, `add_players_sold`; this is what the original does); above 11 ×
/// reputation (`reputation()`) − 10000 of the slot's club, the news with 5 = the amount and 6 = the club id goes to its
/// manager.
/// Original: `TRANSFER_MANAGER::pay_former_club_fee_cuts` (0x8e4f20, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_former_club_fee_cuts(_this: usize, o: usize) {
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    if ((p.age() as u8) as i8) < 0x17 { // cqb6: só acima de 22 anos
        return;
    }
    covered!("cqb_6 share of previous clubs");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
        transfer_manager_construct_news_item(n, 0xfc3);
    }
    let r = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE));
    let mut sum: i16 = 0;
    for k in 0..5 {
        if read_usize(r + staff_state::FORMER_CLUB_ID + 5 * k) as i32 != -1 {
            sum = sum.wrapping_add(read_u8(r + staff_state::FORMER_CLUB_WEIGHT + 5 * k) as i8 as i16);
        }
    }
    let twenty = (o.fee() as i32) / 20;
    let divisor = if sum == 0 { 1 } else { sum as i32 };
    if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
        set_news_slot(n, 0, read_usize(p.addr()) as u32);
        set_news_slot(n, 1, read_usize(p.first_name() + names::ID) as u32);
        set_news_slot(n, 2, read_usize(p.second_name() + names::ID) as u32);
        set_news_slot(n, 3, read_usize(p.common_name() + names::ID) as u32);
        set_news_slot(n, 4, o.buyer_club_id() as u32);
    }
    let c = Contract((injury_main_contract_stored(p.addr())).addr());
    let v7 = if c.is_null() || c.contract_type() & 0x3f == 5 || transfer_manager_club_of_contract(c) == 0 {
        u32::MAX
    } else {
        let c2 = Contract((injury_main_contract_stored(p.addr())).addr());
        // simplification: the original reads [0] if the second contract were missing; unreachable (the same contract has just passed)
        if !c2.is_null() && c2.contract_type() & 0x3f != 5 { read_usize(transfer_manager_club_of_contract(c2)) as u32 } else { u32::MAX }
    };
    if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
        set_news_slot(n, 7, v7);
    }
    for k in 0..5 {
        let r = read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE)) + 5 * k;
        let i = read_usize(r + staff_state::FORMER_CLUB_ID);
        if i as i32 == -1 {
            continue;
        }
        let weight = read_u8(r + staff_state::FORMER_CLUB_WEIGHT) as i8;
        let weight = if weight < 1 { 1 } else { weight as i32 };
        let club = friendly_club_by_id(i);
        let value = twenty.wrapping_div(divisor).wrapping_mul(weight); // cqb6: the slot share
        let fin = european_cup_club_finance((friendly_club_by_id(o.buyer_club_id())).addr());
        covered!("cqb_6 share paid");
        post_finance_amount(0x599800, fin, value); // cqb6: enters the sales of the buyer
        if value > (club.reputation() as i32).wrapping_mul(11).wrapping_sub(10000) {
            FORMER_CLUB_FEE_DELIVERIES.fetch_add(1, Relaxed);
            if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
                set_news_slot(n, 5, value as u32);
                set_news_slot(n, 6, read_usize(club.addr()) as u32);
                send_news_to_club_manager(n, club.addr());
            }
        }
    }
}

/// Pays the next-sale percentage: binary-searches the person's clause with the contract club; the cut (percentage ×
/// offer fee plus exchange players, or the person's value) from 1000 up: news, transfer totals, paid into the clause
/// club and out of the contract club. Ret 8: `TRANSFER_MANAGER::pay_next_sale_percentage(p, o)`, from a completed
/// transfer with the person's flag 8 (`settle_previous_transfer_clauses`). With a contract (and a contract club), looks
/// by binary search (`exe::crt_bsearch`, 0xd-byte entries in `next_sale_percentages()`, count
/// `next_sale_percentage_count()`, comparison 0x8e54d0) for the clause with +1 = contract club id and +9 = person id.
/// Found: the base is the offer fee (`fee()`) plus the value (`staff::VALUE`) of each exchange player
/// (`exchange_players()`, LLIST of ids, cursor restarted) when the person is the offer's one (`target_staff_id()`);
/// otherwise the person's value for the contract club (`calc_player_value` with 0, −1, 0). The cut = percentage (byte
/// +0, signed) × base / 100; from 1000 up: the news (`post_sale_percentage_news`, with 1 if it was the offer's person),
/// the club's transfer totals (`add_transfer_totals` on `G_CLUB_RECORDS`: the cut, the contract club, the clause club
/// `sell_on_clause::RECEIVING_CLUB_ID`), the cut goes into the clause club's sales and out through the contract club's
/// purchases. The clause stays (`remove_next_sale_percentage` is what removes it).
/// Original: `TRANSFER_MANAGER::pay_next_sale_percentage` (0x8cb0f0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn pay_next_sale_percentage(this: usize, p: usize, o: usize) -> u32 {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let c = injury_main_contract_stored(p);
    if c.is_null() || transfer_manager_club_of_contract(c) == 0 {
        return 0;
    }
    let mut key = [0u8; 0xd];
    core::ptr::write_unaligned(key.as_mut_ptr().add(9) as *mut usize, read_usize(p));
    let c2 = injury_main_contract_stored(p);
    // simplification: the original reads [0] if the second contract were missing; unreachable (the same contract has just passed)
    let id_club = if !c2.is_null() { read_usize(transfer_manager_club_of_contract(c2)) } else { usize::MAX };
    core::ptr::write_unaligned(key.as_mut_ptr().add(1) as *mut usize, id_club);
    let search: unsafe extern "C" fn(*const u8, usize, usize, u32, usize) -> usize = core::mem::transmute(FN_CRT_BSEARCH);
    let e = search(key.as_ptr(), this.next_sale_percentages(), this.next_sale_percentage_count(), 0xd, 0x8e54d0);
    if e == 0 {
        return 0;
    }
    let (base, da_oferta) = if read_usize(p) == o.target_staff_id() {
        let mut v = o.fee() as i32;
        let l = o.exchange_players();
        if !l.is_null() {
            l.set_cursor(l.head());
            let mut i = exe::llist_get_next(o.exchange_players());
            while i != 0 {
                v = v.wrapping_add(read_usize((staff_records_staff_by_id(read_usize(i))).addr() + staff::VALUE) as i32);
                i = exe::llist_get_next(o.exchange_players());
            }
        }
        (v, 1u32)
    } else {
        let club = transfer_manager_club_of_contract(Contract((injury_main_contract_stored(p)).addr()));
        let value: unsafe extern "thiscall" fn(usize, usize, usize, u32, i32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_PLAYER_VALUE);
        (value(read_usize(G_CONTRACT_MANAGER), p, club, 0, -1, 0), 0)
    };
    let part = (read_u8(e) as i8 as i32).wrapping_mul(base) / 100;
    if part < 1000 {
        return 0;
    }
    covered!("cqb_6 percentage paid");
    if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
        exe::transfer_manager_post_sale_percentage_news(this, e, part, o, da_oferta);
    }
    let da_clausula = friendly_club_by_id(read_usize(e + sell_on_clause::RECEIVING_CLUB_ID));
    let fin_recebe = european_cup_club_finance(da_clausula.addr());
    let fin_paga = european_cup_club_finance(transfer_manager_club_of_contract(Contract((injury_main_contract_stored(p)).addr())));
    let of_contract = transfer_manager_club_of_contract(Contract((injury_main_contract_stored(p)).addr()));
    if !FORMER_CLUB_FEE_DRY_RUN.load(Relaxed) {
        exe::club_records_add_transfer_totals(read_usize(G_CLUB_RECORDS), part, of_contract, friendly_club_by_id(read_usize(e + sell_on_clause::RECEIVING_CLUB_ID)));
    }
    post_finance_amount(0x599800, fin_recebe, part);
    post_finance_amount(0x599890, fin_paga, part);
    1
}

/// For the comparer: finds the person's next-sale clause (bsearch in [this+0x880]) and returns the finances of the
/// clause club and of the contract club; None if no clause.
pub(crate) unsafe fn clause_finance_regions(this: TransferManagerFields, p: usize) -> Option<(usize, usize)> {
    let c = injury_main_contract_stored(p);
    if c.is_null() || transfer_manager_club_of_contract(c) == 0 {
        return None;
    }
    let mut key = [0u8; 0xd];
    core::ptr::write_unaligned(key.as_mut_ptr().add(9) as *mut usize, read_usize(p));
    core::ptr::write_unaligned(key.as_mut_ptr().add(1) as *mut usize, read_usize(transfer_manager_club_of_contract(c)));
    let e = exe::crt_bsearch((key.as_ptr()) as usize, this.next_sale_percentages(), (this.next_sale_percentage_count()) as u32, 0xd, 0x8e54d0);
    if e == 0 {
        return None;
    }
    Some((european_cup_club_finance((friendly_club_by_id(read_usize(e + sell_on_clause::RECEIVING_CLUB_ID))).addr()), european_cup_club_finance(transfer_manager_club_of_contract(c))))
}

/// Sends news 0xfa7: the person, the percentage, the two clause clubs, the cut and the buyer (or the contract club), to
/// the managers of the clause club and the seller. Ret 0x10; SEH frame without a destructor; this is not used:
/// `TRANSFER_MANAGER::post_sale_percentage_news(e, part, o, of_offer)`, from the percentage paid
/// (`pay_next_sale_percentage`). News 0xfa7 (local): 0..3 the clause's person (`sell_on_clause::PERSON_ID`: id and the
/// `names::ID` of `first_name()`/`second_name()`/`common_name()`), 4 = the percentage (byte +0), 5 = the clause club
/// (`sell_on_clause::RECEIVING_CLUB_ID`), 6 = the selling club (`sell_on_clause::PAYING_CLUB_ID`), 7 = the cut, 8 =
/// `of_offer`, 9 = the buyer (`buyer_club_id()` of the offer) with `of_offer`; otherwise the id of the contract club
/// (`exe::contract_manager_get_contract`; without a contract or without a club: ends without delivering). Goes to the
/// managers of the clause club and of the seller (`send_to_club_manager`).
/// Original: `TRANSFER_MANAGER::post_sale_percentage_news` (0x8db3a0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn post_sale_percentage_news(_this: usize, e: usize, part: i32, o: usize, of_offer: u32) {
    let o = Offer(o);
    covered!("cqb_6 percentage news");
    let p = Staff((staff_records_staff_by_id(read_usize(e + sell_on_clause::PERSON_ID))).addr());
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    transfer_manager_construct_news_item(n, 0xfa7);
    set_news_slot(n, 0, read_usize(p.addr()) as u32);
    set_news_slot(n, 1, read_usize(p.first_name() + names::ID) as u32);
    set_news_slot(n, 2, read_usize(p.second_name() + names::ID) as u32);
    set_news_slot(n, 3, read_usize(p.common_name() + names::ID) as u32);
    set_news_slot(n, 4, read_u8(e) as i8 as i32 as u32);
    set_news_slot(n, 5, read_usize(e + sell_on_clause::RECEIVING_CLUB_ID) as u32);
    set_news_slot(n, 6, read_usize(e + sell_on_clause::PAYING_CLUB_ID) as u32);
    set_news_slot(n, 7, part as u32);
    set_news_slot(n, 8, of_offer);
    let v9 = if of_offer != 0 {
        o.buyer_club_id()
    } else {
        let c = injury_main_contract_stored(p.addr());
        if c.is_null() || transfer_manager_club_of_contract(c) == 0 {
            return;
        }
        let c2 = injury_main_contract_stored(p.addr());
        // simplification: the original reads [0] if the second contract were missing; unreachable (the same contract has just passed)
        if !c2.is_null() { read_usize(transfer_manager_club_of_contract(c2)) } else { usize::MAX }
    };
    set_news_slot(n, 9, v9 as u32);
    send_news_to_club_manager(n, (friendly_club_by_id(read_usize(e + sell_on_clause::RECEIVING_CLUB_ID))).addr());
    send_news_to_club_manager(n, (friendly_club_by_id(read_usize(e + sell_on_clause::PAYING_CLUB_ID))).addr());
}

/// Date `a` is after date at `d` (Date operator> `exe::date_operator_3e`, date passed by value).
pub(crate) unsafe fn transfer_manager_date_is_after(a: usize, d: usize) -> bool {
    exe::date_operator_3e(a, read_usize(d) as u32, read_usize(d + cm_date::LEAP_YEAR) as u32) != 0
}

/// Person's name contains `agulha` (strstr) and the offer's club name equals "Falkirk" (0xa8eb48), the hard-coded
/// exception of the original.
pub(crate) unsafe fn is_falkirk_name_exception(p: Staff, agulha: usize, offer: Contract) -> bool {
    let name = p.first_name();
    if name == 0 {
        return false;
    }
    if exe::crt_strstr(name, agulha) == 0 || offer.is_null() {
        return false;
    }
    let mut a = read_usize(G_CLUB_TABLE).wrapping_add(offer.club().wrapping_mul(club::SIZE)) + 4;
    let mut b = 0xa8eb48usize;
    loop {
        let (x, y) = (read_u8(a), read_u8(b));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        a += 1;
        b += 1;
    }
}

/// Decides the work permit: by the permit record (matches and refusals), a non-player by reputation, the 2001
/// exceptions, world reputation above 8500, wage above 34999, youth above 190, under 5 caps no, over 20 with a strong
/// nation yes, and the 16-match national side history (over 11 or 70%), which advances with new matches. Ret 0x14:
/// `TRANSFER_MANAGER::is_work_permit_granted(p, _nation, offer, record, sorteio)`, from the permit in the scouting list
/// (`passes_work_permit_check`, without offer, record or random), from the accepted contract offer
/// (`complete_accepted_contract_offer`, with the offer) and from the offer's permits (`check_offer_work_permits`). The
/// person's contract (`exe::contract_manager_get_contract`, without writing `G_CONTRACT_LOOKUP_RESULT`): of type 2 it
/// is the "loan", otherwise the "contract". With the permit record (the given one, or found by binary search
/// `exe::crt_bsearch` in `work_permits()`, count `work_permit_count()`, 14 bytes, when flag 0x20 exists): without an
/// offer, granted if matches (`work_permit::MATCHES_PLAYED`) > 3 × refusals (`work_permit::MATCHES_MISSED`) or refusals
/// < 4; with an offer, the same rule if the loan ends after the offer (`contract::CONTRACT_EXPIRES`) or the contract
/// club is not the offer's (`contract::CLUB`), and granted if the loan does not end after. Non-player (`non_player()`
/// without sheet `player()`): reputation (`world_reputation()`) above 160. In 2001, the two cases of Collin and Devon
/// at Falkirk. World reputation (`world_reputation()` of the sheet) above 8500 (with random: 8000 + random(1000));
/// offer wage (`.wage()`) above 34999; under 24 years with ability (`potential_ability()`) above 190: granted. Fewer
/// than 5 caps (`int_apps()`): not granted; more than 20 with the nation's reputation (`reputation()`) above 3000 and
/// under 32 years: granted. The history advances with the national side's new matches (`[[G_NATIONAL_TEAMS]+4]` +
/// nation id × 0x6e + 2; each one pushes a zero bit) and the count stays. The window: 16 matches, or those of the
/// two-year period (`count_results_in_period`, up to 16) from 2003; with more than 11 matches marked (random: 11 −
/// random(3) + random(3)) or more than 70% (70 − random(10) + random(10)): granted.
/// Original: `TRANSFER_MANAGER::is_work_permit_granted` (0x8c7950, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn is_work_permit_granted(this: usize, p: usize, _nation: usize, offer: usize, record: usize, draw: u32) -> u32 {
    let this = TransferManagerFields(this);
    let offer = Contract(offer);
    let p = Staff(p);
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    let (emprestimo, contrato) = if !c.is_null() && c.contract_type() & 0x3f != 2 { (0, c.addr()) } else { (c.addr(), 0) };
    let mut reg = record;
    let has_record = if reg != 0 {
        true
    } else if (p.is_null() || (read_usize(p.addr()) as i32) < read_usize(G_STAFF_COUNT) as i32) && read_u8(staff_flags_record(this, p.addr())) & 0x20 != 0 {
        let key = read_usize(p.addr()) as u32;
        reg = exe::crt_bsearch((&key) as *const u32 as usize, this.work_permits(), (this.work_permit_count()) as usize as u32, 0xe, 0x8e55c0);
        reg != 0
    } else {
        false
    };
    if has_record {
        let games = read_u16(reg + work_permit::MATCHES_PLAYED) as u32;
        let recusas = read_u16(reg + work_permit::MATCHES_MISSED) as u32;
        let by_count = games > recusas * 3 || recusas < 4;
        if offer.is_null() {
            if by_count {
                return 1;
            }
        } else {
            let away = (emprestimo != 0 && transfer_manager_date_is_after(offer.addr() + contract::CONTRACT_EXPIRES, emprestimo + contract::CONTRACT_EXPIRES))
                || (contrato != 0 && offer.club() != read_usize(contrato + contract::CLUB));
            if away && by_count {
                return 1;
            }
            if emprestimo != 0 && !transfer_manager_date_is_after(offer.addr() + contract::CONTRACT_EXPIRES, emprestimo + contract::CONTRACT_EXPIRES) {
                return 1;
            }
        }
    }
    let np = p.non_player();
    if !np.is_null() && p.player().is_null() {
        return (np.world_reputation() > 0xa0) as u32;
    }
    if read_i16(G_CURRENT_DATE_YEAR) == 0x7d1 && (is_falkirk_name_exception(p, 0x9b5ac0, offer) || read_i16(G_CURRENT_DATE_YEAR) == 0x7d1 && is_falkirk_name_exception(p, 0x9b5ab0, offer)) {
        covered!("cqb_7 2001 exception");
        return 1;
    }
    let sheet = p.player();
    if draw != 0 {
        if !sheet.is_null() && sheet.world_reputation() as i32 > friendly_random(1000) + 8000 {
            return 1;
        }
    } else if !sheet.is_null() {
        covered!("cqb_7 checks the potential");
        if sheet.world_reputation() > 0x2134 { // cqb7: potential above 8500
            return 1;
        }
    }
    if !offer.is_null() && offer.wage() > 0x88b7 {
        return 1;
    }
    let age = (p.age() as u8) as i8;
    if age < 0x18 && !sheet.is_null() {
        covered!("cqb_7 checks the youngster");
        if sheet.potential_ability() > 0xbe { // cqb7: the young player above 190
            return 1;
        }
    }
    let games = p.int_apps();
    if games < 5 {
        return 0;
    }
    if games > 0x14 {
        let nacao = p.nation();
        if !nacao.is_null() && nacao.reputation() > 0xbb8 && age < 0x20 {
            return 1;
        }
    }
    // the history from the national team’s new matches
    let national_team = read_i16(read_usize(read_usize(G_NATIONAL_TEAMS) + 4).wrapping_add(read_usize(p.nation().addr()).wrapping_mul(0x6e)) + 2);
    let new = national_team.wrapping_sub(read_i16(staff_flags_record(this, p.addr()) + 5));
    if new > 0 {
        for _ in 0..new {
            let h = staff_flags_record(this, p.addr()) + 3;
            write_u16(h, read_u16(h) << 1);
            *(h as *mut u8) &= 0xfe;
        }
    }
    write_i16(staff_flags_record(this, p.addr()) + 5, national_team);
    let year = read_i16(G_CURRENT_DATE_YEAR) as u16;
    let window: i16 = if (year as i32) - 2 < 0x7d1 {
        0x10
    } else {
        let ate = exe::date_get_month(G_CURRENT_DATE) as u32;
        let of = exe::date_get_month(G_CURRENT_DATE) as u32;
        let n = exe::fifa_rankings_count_results_in_period(read_usize(read_usize(G_NATIONAL_TEAMS) + national_teams_fields::FIFA_RANKING), p.nation(), of, (year as u32).wrapping_sub(2), ate, year as u32) as i16;
        if n > 0x10 { 0x10 } else { n }
    };
    let mut marked: i16 = 0;
    let mut k: i16 = 0;
    while k < window && k < 0x10 {
        let mask = 1u16 << k; // ftol(pow(2.0, k)) (0x945ff0 and 0x945640): exact from 0 to 15
        if read_u16(staff_flags_record(this, p.addr()) + 3) & mask != 0 {
            marked += 1;
        }
        k += 1;
    }
    if draw != 0 {
        let a = friendly_random(3);
        let limit = 0xb - a + friendly_random(3);
        if marked as i32 > limit {
            return 1;
        }
        if window == 0 {
            return 0;
        }
        let b = friendly_random(10);
        let limit = 0x46 - b + friendly_random(10);
        return ((marked as i32 * 100) / window as i32 > limit) as u32;
    }
    covered!("cqb_7 national team caps");
    if marked > 0xb { // cqb7: mais de 11 jogos marcados
        return 1;
    }
    if window == 0 {
        return 0;
    }
    ((marked as i32 * 100) / window as i32 > 0x46) as u32
}

/// Returns the squad status for the refusal reason (0x200: 1, 0x400: 2, 0x2000: 5) or that of the contract with the
/// club (`squad_status()` >> 4); no contract, 0. Ret 8; this is not used:
/// `transfer_manager_get_squad_status_for_reason(p, reason)`, from the offer screen. The person's contract
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`) gives the club; the contract with it
/// (`exe::contract_manager_get_contract_for_club`); without it, 0. The reason (signed 16 bits) 0x200 gives 1, 0x400
/// gives 2, 0x2000 gives 5; the others, the contract status (`squad_status()` >> 4). Returns in al.
/// Original: `transfer_manager_get_squad_status_for_reason` (0x8c5800, transfer_manager.cpp, thiscall (this sem uso), ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_manager_get_squad_status_for_reason(_this: usize, p: usize, reason: u32) -> u32 {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    let cc = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, injury_club_of_contract(c)));
    if cc.is_null() {
        return 0;
    }
    match reason as i16 as i32 {
        0x200 => 1,
        0x400 => 2,
        0x2000 => 5,
        _ => (cc.squad_status() >> 4) as u32,
    }
}

/// Returns the address of slot i of the negotiation array; out of range, the start of the array. Ret 4:
/// `TRANSFER_MANAGER::get_negotiation_slot(i)`, from the automatic reply to news items (0x782f70) and from the screens:
/// the address of slot `i` of the negotiation vector (`negotiations()`, count `negotiation_capacity()`, signed);
/// outside the count, the start of the vector.
/// Original: `TRANSFER_MANAGER::get_negotiation_slot` (0x8c6200, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn get_negotiation_slot(this: usize, i: i32) -> usize {
    let this = TransferManagerFields(this);
    if i < this.negotiation_capacity() as i32 {
        this.negotiations().wrapping_add((i as usize).wrapping_mul(4))
    } else {
        this.negotiations()
    }
}

/// The club rejects the loan offer: state 2, the bids unmarked, the news, the offer comes back in 10 days to be
/// removed, the person's offer mark cleared with no open rival, the contract offers closed and the buyer's shortlist
/// status. Ret 0xc: `TRANSFER_MANAGER::reject_loan_offer(slot, mark, reason)`, from the computer seller that refuses
/// every loan bid (`ai_respond_to_bid`, offer with `offer_type()` = 1) and from the scheduled offer
/// (`process_due_offer`). With `mark`, `player_aware` = 1; state 2 (`offer_status::REJECTED`) (refused) straight away;
/// the person's contract goes into `G_CONTRACT_LOOKUP_RESULT` and gives the contract club; the buyer's bids for the
/// player and those of the contract club for the exchange players are removed (`clear_bid_markers_for_player`); the
/// news (`post_offer_rejected_news`); the offer comes back in 10 days (`schedule_offer`) to be removed; with no open
/// rival, the person's offer mark is removed (`person_flags()`); the contract offers (`remove_contract_offer` and,
/// through slot `slot_index()`, `remove_contract_offer_for_transfer` for each exchange player, whose mark +4 is
/// zeroed), with +0x10 = 0 between them; finally the status in the buyer's scouting list
/// (`exe::shortlist_manager_find_club_shortlist_entry`; found, `update_staff_status` with event 1 and type 0). It is
/// the transfer refusal (`reject_transfer_offer`) without the unsettling, without the future transfer, without closing
/// the linked contract offers and without the exchange players' part at the end: the `cpx1_*` helpers (with the dry run
/// OFFER_RESPONSE_DRY_RUN) serve the same way.
/// Original: `TRANSFER_MANAGER::reject_loan_offer` (0x8bfa30, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn reject_loan_offer(this: usize, slot: *mut usize, mark: u32, reason: u32) {
    let o = Offer(*slot);
    if mark != 0 {
        o.set_player_aware(1);
    }
    o.set_status(offer_status::REJECTED);
    covered!("cqa_5 loan refused");
    let seller = contract_club_stored((staff_records_staff_by_id(o.target_staff_id())).addr());
    clear_offer_and_exchange_markers(this, o, seller);
    transfer_manager_post_offer_rejected_news(this, o, reason);
    schedule_offer_unless_dry_run(this, o, 0xa);
    clear_offer_mark_if_closed(TransferManagerFields(this), o);
    // seller 0: without the players’ share of the exchange in the buyer’s list, which this routine does not have
    withdraw_offer_contract_offers(this, o, 0, 0);
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let p = staff_records_staff_by_id(o.target_staff_id());
    if exe::shortlist_manager_find_club_shortlist_entry(shortlist_manager_of(TransferManagerFields(this)), buyer, p, (o.job_type() != job_kind::PLAYER) as u32, 0) != 0 {
        update_shortlist_status(this, p.addr(), buyer.addr(), 1, 0);
    }
}

/// O ensaio do comparador da `check_squad_limits`: a cópia roda sem liberar o jogador escolhido (`add_free_release_records` e `free_transfer_staff` mexem no
/// resto do jogo) e guarda quem seria em SQUAD_LIMITS_RELEASED_PLAYER.
pub(crate) static SQUAD_LIMITS_DRY_RUN: AtomicBool = AtomicBool::new(false);
pub(crate) static SQUAD_LIMITS_RELEASED_PLAYER: AtomicUsize = AtomicUsize::new(0);

/// Job type byte is a player job (DATABASE is_player_job `exe::database_is_player_job`, types 11..15).
pub(crate) unsafe fn transfer_manager_is_player_job(t: u8) -> bool {
    exe::database_is_player_job(t as i8) != 0
}

/// Job type byte is not type 11 (DATABASE `exe::database_is_not_plain_player_job`).
pub(crate) unsafe fn is_not_plain_player_job(t: u8) -> bool {
    exe::database_is_not_plain_player_job(t as i8) != 0
}

/// Job type -> index of the club's staff slot counter (0 coaches 8/0xf, 1 scouts 9, 2 physios 0xa, 3 assistant 6/0xd);
/// None otherwise.
pub(crate) unsafe fn staff_role_slot_group(t: u8) -> Option<usize> {
    match t {
        8 | 0xf => Some(0),
        9 => Some(1),
        0xa => Some(2),
        6 | 0xd => Some(3),
        _ => None,
    }
}

/// Person is non-null and its id is below G_STAFF_COUNT (the person still exists).
pub(crate) unsafe fn staff_id_in_range(p: usize) -> bool {
    p != 0 && (read_usize(p) as i32) < read_usize(G_STAFF_COUNT) as i32
}

/// Writes the failure reason (base + 1 if the club is not the offer's buyer) to `motivo` if given; returns 0.
pub(crate) unsafe fn fail_with_reason(club: Club, o: Offer, reason: *mut u16, base: u16) -> u32 {
    if !reason.is_null() {
        *reason = (read_usize(club.addr()) != o.buyer_club_id()) as u16 + base;
    }
    0
}

/// Person's id is in the free-transfer queue LLIST (G_TRANSFER_MANAGER + 0x92c), rewinding the cursor first.
pub(crate) unsafe fn in_free_transfer_queue(p: usize) -> bool {
    let l = Llist(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    l.set_cursor(l.head());
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        if read_usize(p) == read_usize(e) {
            return true;
        }
        e = exe::llist_get_next(l);
    }
    false
}

/// Checks that the offer keeps the club (with its partner) within 50 players and the coach (5), physio (3), scout (7)
/// and assistant slots; a computer buyer without an exchange releases for free the cheapest player who can leave;
/// otherwise reason 4 or 0x22 (plus 1 for the seller) and 0. Ret 0x10; the map gives it as stdcall, but the two call
/// sites in `check_offer_restrictions` put the manager in ecx and it uses it for `count_club_free_transfer_queue` and
/// `free_transfer_staff`: `TRANSFER_MANAGER::check_squad_limits(club, offer, count_queue, reason)`, from the offer
/// restrictions (`check_offer_restrictions`), for the buyer and for the seller. Null club: the box at line 0x2c3b and
/// 0. The club's partner (`exe::club_get_linked_b_team` with 0 and 1). For the buyer (`buyer_club_id()` of the offer =
/// club id): the offer's person already belongs to it (contract of type 5, again through
/// `exe::contract_manager_get_contract`, with the club; or the loan record `contract_record` with +4 = the club) counts
/// −1; a player by the offer's type `job_type()` counts +1; a staff type by the same byte marks 1; each exchange player
/// (`exchange_players()`, LLIST of ids) who leaves is discounted (player −1, staff −1 by the person's
/// `staff::JOB_FOR_CLUB`). For the seller: without an exchange, 1; the player sold counts −1 and the staff type −1 (by
/// `staff::JOB_FOR_CLUB`); each incoming exchange node adds by byte +6. A positive count: adds the 50 of the squad
/// (+0xd7, pointers with a live id) of the club and of the partner; above 50, minus the club's free queue
/// (`count_club_free_transfer_queue`) if `count_queue`; still above 50: other than a computer buyer without an
/// exchange, the reason (club ≠ buyer) + 4 and 0; otherwise the cheapest of the squad ((`contract::HAPPINESS` of the
/// contract + 100) × value `staff::VALUE`, with `contract::HAPPINESS` ≤ 0, without a sheet, without a type 5 contract
/// in `G_CONTRACT_LOOKUP_RESULT`, without offers `get_offers_for_player`, exchanges `get_exchange_offers_for_player` or
/// future transfer `get_future_transfer`, outside the free queue and with job (`staff::JOB_FOR_CLUB`) 0xb, 0xf or 0xd)
/// leaves for free (`add_free_release_records` on `G_STAFF_RECORDS`, `free_transfer_staff` with −1); none, the reason +
/// 4 and 0. Then the marked staff slots: 5 coaches (+0x19f), 3 physios (+0x1cf), 7 scouts (+0x1b3), those of the club
/// counted by pointer and those of the partner only with a live id, and the assistant (`assistant_manager()` of the
/// club or of the partner, occupied); over the limit, the reason + 0x22 and 0. Returns 1.
/// Original: `TRANSFER_MANAGER::check_squad_limits` (0x8cd450, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn check_squad_limits(this: usize, club: usize, o: usize, count_queue: u32, reason: *mut u16) -> u32 {
    let o = Offer(o);
    let club = Club(club);
    if club.is_null() {
        show_error_at(0xa8d514, 0x2c3b);
        return 0;
    }
    let partner = Club(exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1));
    let mut n: i8 = 0;
    let mut com = [0i8; 4];
    if read_usize(club.addr()) == o.buyer_club_id() {
        let p = staff_records_staff_by_id(o.target_staff_id());
        let c = transfer_manager_get_contract_and_store(p.addr());
        let mut own = false;
        if c != 0 && read_u8(c + contract::CONTRACT_TYPE) & 0x3f == 5 {
            own = contract_club_stored(p.addr()) == club.addr();
        }
        if !own && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 && read_usize(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) + 4) == read_usize(club.addr()) {
            own = true;
        }
        if own {
            n = -1;
        }
        let t = o.job_type();
        if transfer_manager_is_player_job(t) {
            n = n.wrapping_add(1); // cqa5: the offer player counts
        }
        if is_not_plain_player_job(t) {
            if let Some(k) = staff_role_slot_group(t) {
                com[k] = 1;
            }
        }
        let l = o.exchange_players();
        if !l.is_null() {
            for e in llist_items_from_start(l) {
                let t = read_u8((staff_records_staff_by_id(read_usize(e))).addr() + staff::JOB_FOR_CLUB);
                if transfer_manager_is_player_job(t) {
                    n = n.wrapping_sub(1);
                }
                if is_not_plain_player_job(t) {
                    if let Some(k) = staff_role_slot_group(t) {
                        com[k] = com[k].wrapping_sub(1);
                    }
                }
            }
        }
    } else {
        if o.exchange_players().is_null() {
            covered!("cqa_5 seller without exchange");
            return 1; // cqa5: the seller without an exchange has a slot
        }
        let t = read_u8((staff_records_staff_by_id(o.target_staff_id())).addr() + staff::JOB_FOR_CLUB);
        if transfer_manager_is_player_job(t) {
            n = -1;
        }
        if is_not_plain_player_job(t) {
            if let Some(k) = staff_role_slot_group(t) {
                com[k] = -1;
            }
        }
        for e in llist_items_from_start(o.exchange_players()) {
            let t = read_u8(e + 6);
            if transfer_manager_is_player_job(t) {
                n = n.wrapping_add(1);
            }
            if is_not_plain_player_job(t) {
                if let Some(k) = staff_role_slot_group(t) {
                    com[k] = com[k].wrapping_add(1);
                }
            }
        }
    }
    if n > 0 {
        let count = |base: usize, n: &mut i8| {
            for k in 0..0x32 {
                if staff_id_in_range(read_usize(base + club::SQUAD + 4 * k)) {
                    *n = n.wrapping_add(1); // cqa5: each squad member counts
                }
            }
        };
        covered!("cqa_5 counts the squad");
        count(club.addr(), &mut n);
        if !partner.is_null() {
            count(partner.addr(), &mut n);
        }
        if n > 0x32 { // cqa5: the limit of 50 in the squad
            if count_queue != 0 {
                n = n.wrapping_sub(exe::transfer_manager_count_club_free_transfer_queue(this, club) as i8);
            }
            if n > 0x32 {
                if read_usize(club.addr()) != o.buyer_club_id() || exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 || !o.exchange_players().is_null() {
                    covered!("cqa_5 squad full");
                    return fail_with_reason(club, o, reason, 4);
                }
                let mut best = 1000000.0f64;
                let mut chosen = 0usize;
                for k in 0..0x32 {
                    let p = club.squad(k);
                    if !staff_id_in_range(p) || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
                        continue;
                    }
                    // the first contract query does not go to [0xae1080]
                    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
                    if c == 0 {
                        continue;
                    }
                    let s = read_u8(c + contract::HAPPINESS) as i8;
                    let v = (s as f64 + 100.0) * (read_usize(p + staff::VALUE) as i32 as f64);
                    if !(v < best) || s > 0 {
                        continue;
                    }
                    let c = transfer_manager_get_contract_and_store(p);
                    if c != 0 && read_u8(c + contract::CONTRACT_TYPE) & 0x3f == 5 {
                        continue;
                    }
                    if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
                        continue;
                    }
                    let g = read_usize(G_TRANSFER_MANAGER);
                    if exe::transfer_manager_get_offers_for_player(g, p, 0, 0) != 0 || exe::transfer_manager_get_exchange_offers_for_player(g, p, 0) != 0 || exe::transfer_manager_get_future_transfer(g, p, (0) as u32) != 0 {
                        continue;
                    }
                    if in_free_transfer_queue(p) {
                        continue;
                    }
                    if matches!(read_u8(p + staff::JOB_FOR_CLUB), 0xb | 0xf | 0xd) {
                        chosen = p;
                        best = v;
                    }
                }
                if chosen == 0 {
                    return fail_with_reason(club, o, reason, 4);
                }
                covered!("cqa_5 releases the cheapest");
                if SQUAD_LIMITS_DRY_RUN.load(Relaxed) {
                    SQUAD_LIMITS_RELEASED_PLAYER.store(chosen, Relaxed);
                } else {
                    let free: unsafe extern "thiscall" fn(usize, usize, usize, u32, i32, u32) = core::mem::transmute(FN_TRANSFER_MANAGER_FREE_TRANSFER_STAFF);
                    exe::staff_records_add_free_release_records(read_usize(G_STAFF_RECORDS), chosen);
                    free(this, chosen, club.addr(), 0, -1, 0);
                }
            }
        }
    }
    // the staff slots: (count, offset, slots)
    for (k, base, vagas) in [(0usize, 0x19fusize, 5usize), (2, 0x1cf, 3), (1, 0x1b3, 7)] {
        let mut m = com[k];
        if m <= 0 {
            continue;
        }
        for j in 0..vagas {
            if read_usize(club.addr() + base + 4 * j) != 0 {
                m = m.wrapping_add(1);
            }
        }
        if !partner.is_null() {
            for j in 0..vagas {
                if staff_id_in_range(read_usize(partner.addr() + base + 4 * j)) {
                    m = m.wrapping_add(1);
                }
            }
        }
        if m > vagas as i8 {
            return fail_with_reason(club, o, reason, 0x22);
        }
    }
    if com[3] > 0 && (club.assistant_manager() != 0 || (!partner.is_null() && partner.assistant_manager() != 0)) {
        return fail_with_reason(club, o, reason, 0x22);
    }
    1
}

/// With the person's flag 8, binary-searches the person's next-sale percentage clause with the contract club; when not
/// found, clears the flag. Ret 4: `TRANSFER_MANAGER::find_next_sale_percentage(p)`, from the person screens (0x884ea2):
/// without the person's flag 8 (`person_flags()` + id × 8), 0. Her contract (`exe::contract_manager_get_contract`, in
/// `G_CONTRACT_LOOKUP_RESULT`) and the club; without both, 0. The binary search (`exe::crt_bsearch`: cdecl(key, vector
/// `next_sale_percentages()`, count `next_sale_percentage_count()`, 0xd, 0x8e54d0)) by the key with the club id (+1,
/// again through the contract) and the person's (+9), the only two fields the comparison reads; found, returns the
/// record; otherwise flag 8 is cleared and 0.
/// Original: `TRANSFER_MANAGER::find_next_sale_percentage` (0x8d0dd0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_next_sale_percentage(this: usize, p: usize) -> usize {
    let this = TransferManagerFields(this);
    let m = (this.person_flags().wrapping_add(read_usize(p).wrapping_mul(8))) as *mut u8;
    if *m & 8 == 0 {
        return 0;
    }
    if contract_club_stored(p) == 0 {
        return 0;
    }
    let mut key = [0u8; 0x10];
    key[9..13].copy_from_slice(&(read_usize(p) as u32).to_le_bytes());
    // simplification: the original reads the club id without checking the contract (it has just found it); without it, here 0
    let c = contract_club_stored(p);
    let id = if c != 0 { read_usize(c) as u32 } else { 0 };
    key[1..5].copy_from_slice(&id.to_le_bytes());
    let r = exe::crt_bsearch((key.as_ptr()) as usize, this.next_sale_percentages(), (this.next_sale_percentage_count()) as u32, 0xd, 0x8e54d0);
    if r != 0 {
        return r;
    }
    *m = (*m).wrapping_sub(8);
    0
}

/// Address of the person's 8-byte flags record in the transfer manager ([this+0x86e] + id x 8).
pub(crate) unsafe fn staff_flags_record(this: TransferManagerFields, p: usize) -> usize {
    this.person_flags().wrapping_add(read_usize(p).wrapping_mul(8))
}

/// Person's work-permit record (0xe bytes, sorted at [this+0x93a], count +0x93e) by bsearch; 0 if id out of range or
/// flag 0x20 not set.
pub(crate) unsafe fn transfer_manager_find_work_permit(this: TransferManagerFields, p: usize) -> usize {
    if p != 0 && read_usize(p) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    if read_u8(staff_flags_record(this, p)) & 0x20 == 0 {
        return 0;
    }
    let key = [read_usize(p) as u32];
    exe::crt_bsearch((key.as_ptr()) as usize, this.work_permits(), (this.work_permit_count()) as u32, 0xe, 0x8e55c0)
}

/// Adds 1 to the u16 at offset `o` of a work-permit record (+4 games, +6 misses); nothing if the record is null.
pub(crate) unsafe fn increment_permit_counter(r: usize, o: usize) {
    if r != 0 {
        let a = (r + o) as *mut u16;
        core::ptr::write_unaligned(a, core::ptr::read_unaligned(a).wrapping_add(1));
    }
}

/// The comparer's dry run: the copy runs without paying the appearance bonuses (`pay_appearance_money` sends a news item, allocates
/// and pays), as if none paid (without removing the bonus); the permission count does not depend on them.
pub(crate) static APPEARANCE_CLAUSES_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// TRANSFER_MANAGER::pay_appearance_money(person, games, type); returns 0 without calling during the comparer's dry
/// run.
pub(crate) unsafe fn pay_appearance_money_unless_dry_run(this: usize, p: usize, games: i32, kind: u32) -> u32 {
    if APPEARANCE_CLAUSES_DRY_RUN.load(Relaxed) {
        return 0;
    }
    exe::transfer_manager_pay_appearance_money(this, p, games, kind, 0)
}

/// After the match, on both sides: pays the appearance money at 1, 10, 20... 50 games (club by contract, national side
/// by caps since the deal) and removes the paid bonus; in a counting match, adds an appearance to the work permit of
/// those who played and an absence to those left out without injury, ban, call-up or loan. Ret 8:
/// `TRANSFER_MANAGER::update_appearance_clauses_after_match(game, fixture)`, from the end of each match
/// (`close_day_match` and the simulated statistics 0x84be20). For both sides (+0x1c home, +0x20 away): the match counts
/// for work permits with a competition (`competition()`) that is not a national side's (home side through
/// `exe::database_is_national_team`) nor a friendly (`exe::friendly_is_friendly_competition`) and the side's byte
/// (`fixture::HOME_SIDE_MARK` + side) set, or with +0 = −2. A club that is not a national side: the squad
/// (`database_collect_club_squad`, 50 slots; national side: the vector stays as it was) and, when counting, its players
/// with flag 0x20 (the 8-byte record at `person_flags()`). In the 20 match slots (`row_staff_id()` the id,
/// `row_position()` ≠ −5, substitutes with `row_minute_on()` ≠ −1; without a player sheet `player()`, end of the
/// slots): outside a loan (`exe::contract_manager_get_loan_contract`, only at the club) and with the clause flag (2
/// club, 4 national side), the matches (national side: `int_apps()` minus
/// `person_transfer_record::INTERNATIONAL_APPS_AT_DEAL` of the record; club: `contract::CLUB_APPEARANCES` of the
/// contract `exe::contract_manager_get_contract`) that are multiples of 10 up to 50, or 1, pay the bonus
/// (`pay_appearance_money` with type 5 or 2) and, once paid, the bonus is removed
/// (`remove_international_team_appearance_money` or `remove_first_team_appearance_money`). When counting, the marked
/// player adds a match (+4 of the permit) and leaves the list; those remaining, without injury
/// (`get_player_injury_status`), suspension (`is_player_suspended`), call-up (`get_international_duty_club`) or
/// ineligibility (`get_ineligibility_code`), and not loaned by another club (`exe::contract_manager_get_loan_contract`
/// with the contract stored in `G_CONTRACT_LOOKUP_RESULT`), add an absence (+6).
/// Original: `update_appearance_clauses_after_match` (0x8c39f0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn update_appearance_clauses_after_match(this: usize, game: usize, fixture: usize) {
    let game = Fixture(game);
    // simplification: the original’s local squad (esp+0x110) is not filled on the national team side and keeps whatever the stack had
    // (the one from the other side or garbage); here it starts zeroed (empty slot, which the game also produces) and passes from one side to the other
    let mut squad = [0usize; 50];
    let mut side: i8 = 0;
    while side < 2 {
        let club = read_usize(game.addr() + if side == 0 { 0x1c } else { 0x20 });
        let comp = game.competition();
        let away = comp.is_null() || exe::database_is_national_team(game.home_club()) != 0 || exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0;
        let contando = (!away && read_u8(game.addr() + fixture::HOME_SIDE_MARK + side as usize) != 0) || read_usize(game.addr()) as i32 == -2;
        let mask: u8 = if exe::database_is_national_team(club) != 0 {
            4
        } else {
            exe::database_collect_club_squad(club, squad.as_mut_ptr(), 0);
            2
        };
        let mut seguidos = [0usize; 50];
        let mut n: i8 = 0;
        if contando {
            for &p in squad.iter() {
                if p != 0 && (read_usize(p) as i32) < read_usize(G_STAFF_COUNT) as i32 && read_u8(staff_flags_record(TransferManagerFields(this), p)) & 0x20 != 0 {
                    seguidos[n as usize] = p;
                    n += 1;
                }
            }
        }
        let base = fixture + side as usize * 0x625;
        let mut k: i8 = 0;
        while k < 0x14 {
            let v = MatchRecord(base + k as usize * 0x49);
            let id = (v.row_staff_id() as usize) as i32;
            if id != -1 && v.row_position() != 0xfb && (k < 0xb || v.row_minute_on() != 0xff) {
                let p = staff_records_staff_by_id(id as usize);
                if p.player().addr() == 0 {
                    break;
                }
                // fix (DEFEITOS_DO_ORIGINAL 0x8c3ba6): the original skips the loaned player entirely (jne 0x8c3cd3), so
                // the match he played is not taken off the list and counts as an absence on his work permit; only the
                // appearance clauses skip him now
                let loaned = mask == 2 && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0;
                if p.is_null() || (read_usize(p.addr()) as i32) < read_usize(G_STAFF_COUNT) as i32 {
                    let reg = staff_flags_record(TransferManagerFields(this), p.addr());
                    if loaned && contando && read_u8(reg) & 0x20 != 0 {
                        fixed!("0x8c3ba6", "loaned player {:#x}: the match counts for his work permit", p.addr());
                    }
                    if !loaned && read_u8(reg) & mask != 0 {
                        let (jogos, kind): (i16, u8) = if mask == 4 {
                            ((p.int_apps() as u16).wrapping_sub(read_u8(reg + person_transfer_record::INTERNATIONAL_APPS_AT_DEAL) as u16) as i16, 5)
                        } else {
                            let mut j = 0i16;
                            if exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
                                j = read_i16(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p) + contract::CLUB_APPEARANCES);
                            }
                            (j, 2)
                        };
                        // simplification: the original pushes the dword of the type local, with the 3 high bytes of stack garbage;
                        // 0x8cb340 and the news item only read the byte: passed clean
                        if (jogos as i32 % 10 == 0 && jogos <= 0x32) || jogos == 1 { // cpy11: the bonus matches
                            if pay_appearance_money_unless_dry_run(this, p.addr(), jogos as i32, kind as u32) != 0 {
                                covered!("cpy_11 bonus paid");
                                if kind == 5 {
                                    exe::transfer_manager_remove_international_team_appearance_money(this, p);
                                } else {
                                    exe::transfer_manager_remove_first_team_appearance_money(this, p);
                                }
                            }
                        }
                    }
                    if contando && read_u8(staff_flags_record(TransferManagerFields(this), p.addr())) & 0x20 != 0 {
                        let r = transfer_manager_find_work_permit(TransferManagerFields(this), p.addr());
                        covered!("cpy_11 match counted");
                        increment_permit_counter(r, 4); // cpy11: the match counts toward the permit
                        let mut i: i8 = 0;
                        while i < n {
                            if seguidos[i as usize] == p.addr() {
                                seguidos[i as usize] = 0;
                                break;
                            }
                            i += 1;
                        }
                    }
                }
            }
            k += 1;
        }
        if contando && n > 0 {
            for i in 0..n as usize {
                let p = seguidos[i];
                if p == 0 || exe::injury_get_player_injury_status(read_usize(G_INJURY), p) != 0 {
                    continue;
                }
                let comp = game.competition();
                if !comp.is_null() && exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), p, comp, 1, 0) != 0 {
                    continue;
                }
                if (exe::nationalteams_get_international_duty_club(read_usize(G_NATIONAL_TEAMS), p, G_CURRENT_DATE, club, (0) as u32, (0) as u32) as usize) != 0 {
                    continue;
                }
                if !game.competition().is_null() && exe::transfer_manager_get_ineligibility_code(this, p, game) != 0 {
                    continue;
                }
                if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
                    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
                    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
                    let owner = if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() };
                    if owner == club {
                        continue;
                    }
                }
                let r = transfer_manager_find_work_permit(TransferManagerFields(this), p);
                covered!("cpy_11 absence counted");
                increment_permit_counter(r, 6); // cpy11: the foul counts toward the permit
            }
        }
        side += 1;
    }
}

/// Appends the international appearance money (13 bytes) to the array, growing by 50, and sorts it by person. Ret 4:
/// `TRANSFER_MANAGER::add_international_team_appearance_money(record)`: appends the national side appearance bonus (13
/// bytes copied from `record`) to vector `international_appearance_money()` (capacity +0x89c, count
/// `international_appearance_money_count()`); full, grows by 50 at a time (out of memory: box 0x25af and nothing).
/// Sorts by person (qsort `exe::crt_qsort` with 0x8b4e00). The twin for the senior team is
/// `add_first_team_appearance_money`.
/// Original: `add_international_team_appearance_money` (0x8cad90, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn add_international_team_appearance_money(this: usize, record: usize) {
    let this = TransferManagerFields(this);
    covered!("cpy_11 national team bonus stored");
    if !grow_record_vector(this, 0x898, 4, 50, 0xd, 0x25af, 0xa8ebe0) {
        return;
    }
    let n = this.international_appearance_money_count();
    core::ptr::copy_nonoverlapping(record as *const u8, this.international_appearance_money().wrapping_add(n.wrapping_mul(0xd)) as *mut u8, 0xd);
    this.set_international_appearance_money_count(n.wrapping_add(1));
    exe::crt_qsort(this.international_appearance_money(), this.international_appearance_money_count() as u32, 0xd, 0x8b4e00);
}

/// Sends the 0xfa5 news of the agreed transfer, with the completion date, to the human seller and buyer. Ret 4; SEH
/// frame for the local date and news item: `TRANSFER_MANAGER::post_transfer_finalised_news(o)`, from the agreed
/// transfer (`advance_offer_to_club_approval`). The seller: the club of the person's contract
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`) except type 5 (requested again, without
/// storing). News 0xfa5: the person (the id and the three keys), the buyer, the seller (or −1), `slot_index()`,
/// `serial()`, the fee `fee()`, the state `status()`, the total (`exe::transfer_offer_get_total_value` with 0, 1, 0,
/// 1), `pre_contract()`, `job_type()`; the completion date (`transfer_manager_get_offer_completion_date`) after today
/// goes in fields 0xe (day), 0xf (year) and 0xd (the low nibble of `completion_timing()`, signed), otherwise 0, 0, 0;
/// the exchange count (`exchange_players()`) in 0xb. To the human seller (`news_club_has_human_manager`), outside state
/// `offer_status::SELLER_CONFIRMED` and without a pending exchange (`pre_contract()` with nibble
/// `completion_timing()`), and to the human buyer, each in field 0x10.
/// Original: `post_transfer_finalised_news` (0x8da5e0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_transfer_finalised_news(this: usize, o: usize) {
    let o = Offer(o);
    let total: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32) -> u32 = core::mem::transmute(FN_TRANSFER_OFFER_GET_TOTAL_VALUE);
    // the original puts the newspaper in ecx; 0x7875e0 is stdcall (ret 4) and does not read it
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let mut seller = if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (friendly_club_by_id(c.club())).addr() };
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let mut data = [0u8; 8];
    exe::date_date_54a110((data.as_mut_ptr()) as usize);
    if seller != 0 && read_u8(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p) + contract::CONTRACT_TYPE) & 0x3f == 5 {
        seller = 0;
    }
    covered!("cpy_11 transfer finalised news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfa5, 0);
    exe::newsitem_set_slot(nt, 0, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 1, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, o.buyer_club_id() as u32);
    exe::newsitem_set_slot(nt, 5, if seller != 0 { read_usize(seller) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nt, 6, o.slot_index() as u32);
    exe::newsitem_set_slot(nt, 7, o.serial() as u32);
    exe::newsitem_set_slot(nt, 8, o.fee() as u32);
    exe::newsitem_set_slot(nt, 9, o.status() as i8 as u32);
    exe::newsitem_set_slot(nt, 0xa, total(o.addr(), 0, 1, 0, 1));
    exe::newsitem_set_slot(nt, 0xc, o.pre_contract() as i8 as u32);
    exe::newsitem_set_slot(nt, 0x11, o.job_type() as i8 as u32);
    exe::transfer_manager_get_offer_completion_date(this, o, (data.as_mut_ptr()) as usize);
    let (day, year) = (i16::from_le_bytes([data[0], data[1]]), u16::from_le_bytes([data[2], data[3]]));
    let (hoje_dia, hoje_ano) = (read_i16(G_CURRENT_DATE), read_i16(G_CURRENT_DATE_YEAR) as u16);
    if hoje_ano < year || (hoje_ano == year && hoje_dia < day) {
        exe::newsitem_set_slot(nt, 0xe, day as i32 as u32);
        exe::newsitem_set_slot(nt, 0xf, year as u32);
        exe::newsitem_set_slot(nt, 0xd, (((o.completion_timing() << 4) as i8) >> 4) as i32 as u32);
    } else {
        exe::newsitem_set_slot(nt, 0xe, 0);
        exe::newsitem_set_slot(nt, 0xf, 0);
        exe::newsitem_set_slot(nt, 0xd, 0);
    }
    let swap = o.exchange_players();
    exe::newsitem_set_slot(nt, 0xb, if !swap.is_null() { read_u8(swap.addr()) as i8 as u32 } else { 0 });
    let jornal = read_usize(G_NEWS);
    if seller != 0 && exe::news_club_has_human_manager(jornal, seller) != 0 && o.status() != offer_status::SELLER_CONFIRMED && (o.pre_contract() == 0 || o.completion_timing() & 0xf == 0) {
        exe::newsitem_set_slot(nt, 0x10, read_usize(seller) as u32);
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, seller);
    }
    if exe::news_club_has_human_manager(read_usize(G_NEWS), buyer) != 0 {
        exe::newsitem_set_slot(nt, 0x10, read_usize(buyer.addr()) as u32);
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, buyer);
    }
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Person -> main contract (get_contract), without writing G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn get_contract_unstored(p: Staff) -> usize {
    exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p)
}

/// Copies today's date (0xae2c90) into `destino` (Date::operator=).
pub(crate) unsafe fn copy_today_to(target: usize) {
    let mut result = [0u8; 8];
    exe::date_operator_3d(target, (result.as_mut_ptr()) as usize, G_CURRENT_DATE);
}

/// Records the free transfer and, unless record only, pays the club's compensation, removes the person from shortlists,
/// selections, squad, offers and contract, clauses and work permit. Ret 0x14: `TRANSFER_MANAGER::free_transfer_staff(p,
/// club, reason, compensation, so_record)`, from the free transfer queue (`process_free_transfer_queue`), from the end
/// of contracts (0x4c7ac0) and from `check_squad_limits`. A person on loan (`exe::contract_manager_get_loan_contract`):
/// nothing. The past transfer (0x25 bytes in vector `past_transfers()`, capacity +0x866, count `past_transfer_count()`;
/// full, grows by 100 at a time; out of memory: box 0xce9 and nothing): `past_transfer::TO_CLUB_ID` −1,
/// `past_transfer::FROM_CLUB_ID` the club or −1, today's date in `past_transfer::DATE`, the person (the id and the
/// three keys), `past_transfer::MOVE_TYPE` 5 (record only) or 3, `past_transfer::FEE` 0. Record only: done. Otherwise:
/// with a player sheet (`player()`), the history (`archive_player_stats` on `G_PLAYER_STATS` with the reason); with a
/// club, the compensation (−1: with a type 2 contract, the days until the end (`days_to_end_date`) × the wage
/// (`contract::WAGE`) / 7; otherwise 0) paid to the club (`pay_wages`), the status in the scouting lists
/// (`update_staff_status`, event 4, type 2) and, at the current club (`club_job()`), the two line-ups
/// (`remove_player_from_selection` on `G_TACTICS`) and the squad (`database_remove_staff_from_club`), with date
/// `staff::DATE_JOINED_CLUB` set to today; the contract offers of the contract club (`remove_contract_offer`, contract
/// stored in `G_CONTRACT_LOOKUP_RESULT`), the main contract (`remove_contract`), `value` and `squad_selected_for`
/// zeroed, the three clauses (`remove_next_sale_percentage`, `remove_first_team_appearance_money`,
/// `remove_international_team_appearance_money`), the work permit (`update_work_permit_on_move` without a club) and
/// `clear_awol` on `G_AWOL`.
/// Original: `free_transfer_staff` (0x8c1af0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn free_transfer_staff(this: usize, p: usize, club: usize, reason: u32, compensation: i32, so_record: u32) {
    let this = TransferManagerFields(this);
    let p = Staff(p);
    if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
        return;
    }
    if !grow_record_vector(this, 0x862, 4, 100, 0x25, 0xce9, 0xa8e998) {
        return;
    }
    let n = this.past_transfer_count();
    let r = this.past_transfers().wrapping_add(n.wrapping_mul(0x25));
    this.set_past_transfer_count(n.wrapping_add(1));
    let por = |o: usize, v: u32| write_u32(r + o, v);
    por(past_transfer::TO_CLUB_ID, u32::MAX);
    por(past_transfer::FROM_CLUB_ID, if club != 0 { read_usize(club) as u32 } else { u32::MAX });
    copy_today_to(r + past_transfer::DATE);
    por(0, read_usize(p.addr()) as u32);
    por(past_transfer::FIRST_NAME_ID, read_usize(p.first_name() + names::ID) as u32);
    por(past_transfer::SECOND_NAME_ID, read_usize(p.second_name() + names::ID) as u32);
    por(past_transfer::COMMON_NAME_ID, read_usize(p.common_name() + names::ID) as u32);
    write_u8(r + past_transfer::MOVE_TYPE, if so_record != 0 { 5 } else { 3 });
    por(past_transfer::FEE, 0);
    if so_record != 0 {
        return;
    }
    covered!("cpy_13 released");
    if !p.player().is_null() {
        let history: unsafe extern "thiscall" fn(usize, usize, u32, u32, i32, u32, u32) = core::mem::transmute(FN_PLAYERSTATS_ARCHIVE_PLAYER_STATS);
        history(read_usize(G_PLAYER_STATS), p.addr(), 0, 0, -1, reason, 0);
    }
    if club != 0 {
        let c = get_contract_unstored(p);
        let mut comp = compensation;
        if comp == -1 {
            comp = if c != 0 && read_u8(c + contract::CONTRACT_TYPE) & 0x3f == 2 {
                (((exe::staff_contract_days_to_end_date(c) as u32) as i16) as i32).wrapping_mul(read_usize(c + contract::WAGE) as i32) / 7
            } else {
                0
            };
        }
        let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        if comp != 0 {
            covered!("cpy_13 compensation paid");
        }
        exe::finance_pay_wages(fin, comp); // cpy13: the compensation to the club
        exe::shortlist_manager_update_staff_status(this.shortlist_manager(), p, club, 4, 2); // cpy13: the status in the scouting lists
        if !p.club_job().is_null() {
            covered!("cpy_13 leaves the current club");
            exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 1, 1); // cpy13: the line-ups
            exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 0, 1);
            exe::database_remove_staff_from_club(p.club_job(), p, 0, 1, 0);
        }
        copy_today_to(p.addr() + staff::DATE_JOINED_CLUB);
    }
    let c = get_contract_unstored(p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    if c != 0 && friendly_club_by_id(read_usize(c + contract::CLUB)) != Club(0) {
        let c = get_contract_unstored(p);
        write_usize(G_CONTRACT_LOOKUP_RESULT, c);
        let owner = if c == 0 { 0 } else { (friendly_club_by_id(read_usize(c + contract::CLUB))).addr() };
        exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), p, owner);
    }
    exe::contract_manager_remove_contract(read_usize(G_CONTRACT_MANAGER), p);
    p.set_value((0) as usize);
    p.set_squad_selected_for(euro_registration::NOT_REGISTERED);
    exe::transfer_manager_remove_next_sale_percentage(this, p);
    exe::transfer_manager_remove_first_team_appearance_money(this, p);
    exe::transfer_manager_remove_international_team_appearance_money(this, p);
    exe::transfer_manager_update_work_permit_on_move(this, p, 0);
    exe::awol_clear_awol(read_usize(G_AWOL), p);
}

// simplification: pays, removes from lists, line-ups, squad and contract (cannot run twice): original only, checked
// by the plan: on loan, the past transfers count stays; otherwise it goes up by 1 with the new record (the person, the
// club, −1 and type 5 or 3) and, outside registration only, without a main contract, with +0x52 and +0x6d zeroed.

// simplification: answers news and changes the day’s interest (cannot run twice): original only, checked by the
// plan: the holiday mark becomes `férias` and the count changes by ±1 only when the mark changes.

/// Sends the 0xfac news of permission to discuss a contract to the human buyer and, per exchange player, to the human
/// seller. Ret 4; SEH frame for the local news items: `TRANSFER_MANAGER::post_contract_talks_news(o)`, from the
/// accepted offer (`accept_transfer_bid`). The seller: the club of the person's contract
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`) except type 5. Human buyer
/// (`news_club_has_human_manager`): news 0xfac with the person (the id and the three keys), the seller (or −1), the
/// buyer, `slot_index()`, `serial()`, 0 and 0. Human seller with an exchange (`exchange_players()`): one 0xfac per
/// exchange player, with him, the buyer, the seller, `slot_index()`, `serial()`, 0 and 1, to the seller.
/// Original: `post_contract_talks_news` (0x8d7cd0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_contract_talks_news(_this: usize, o: usize) {
    let o = Offer(o);
    // the original puts the newspaper in ecx; 0x7875e0 is stdcall (ret 4) and does not read it
    let p = staff_records_staff_by_id(o.target_staff_id());
    let c = Contract(get_contract_unstored(p));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let seller = if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (friendly_club_by_id(c.club())).addr() };
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let keys = |nt: usize, q: Staff| {
        exe::newsitem_set_slot(nt, 0, read_usize(q.addr()) as u32);
        exe::newsitem_set_slot(nt, 1, read_usize(q.first_name() + names::ID) as u32);
        exe::newsitem_set_slot(nt, 2, read_usize(q.second_name() + names::ID) as u32);
        exe::newsitem_set_slot(nt, 3, read_usize(q.common_name() + names::ID) as u32);
    };
    if exe::news_club_has_human_manager(read_usize(G_NEWS), buyer) != 0 {
        covered!("cpy_13 news to the buyer");
        let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
        let nt = local.as_mut_ptr() as usize;
        exe::new_newsitem(nt, 0xfac, 0);
        keys(nt, p);
        exe::newsitem_set_slot(nt, 4, if seller != 0 { read_usize(seller) as u32 } else { u32::MAX });
        exe::newsitem_set_slot(nt, 5, o.buyer_club_id() as u32);
        exe::newsitem_set_slot(nt, 7, o.slot_index() as u32);
        exe::newsitem_set_slot(nt, 8, o.serial() as u32);
        exe::newsitem_set_slot(nt, 9, 0);
        exe::newsitem_set_slot(nt, 0xa, 0);
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, buyer);
    }
    if seller == 0 || exe::news_club_has_human_manager(read_usize(G_NEWS), seller) == 0 || o.exchange_players().is_null() {
        return;
    }
    let swap = o.exchange_players();
    swap.set_cursor(swap.head());
    let mut e = exe::llist_get_next(o.exchange_players());
    let mut local = [0u32; 0x38]; // the second local news item
    let nt = local.as_mut_ptr() as usize;
    while e != 0 {
        let q = staff_records_staff_by_id(read_usize(e));
        covered!("cpy_13 news to the seller");
        exe::new_newsitem(nt, 0xfac, 0);
        keys(nt, q);
        exe::newsitem_set_slot(nt, 4, o.buyer_club_id() as u32);
        exe::newsitem_set_slot(nt, 5, read_usize(seller) as u32);
        exe::newsitem_set_slot(nt, 7, o.slot_index() as u32);
        exe::newsitem_set_slot(nt, 8, o.serial() as u32);
        exe::newsitem_set_slot(nt, 9, 0);
        exe::newsitem_set_slot(nt, 0xa, 1);
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, seller);
        e = exe::llist_get_next(o.exchange_players());
    }
}

// simplification: the news goes to the managers’ inboxes (allocates): original only; the copy takes the branches.

/// Person -> main contract (get_contract), written to G_CONTRACT_LOOKUP_RESULT as the original does.
pub(crate) unsafe fn transfer_manager_get_contract_and_store(person: usize) -> usize {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    c
}

/// Rewinds a LLIST's cursor (+0xa = +2) and collects all node pointers.
pub(crate) unsafe fn llist_items_from_start(l: Llist) -> Vec<usize> {
    l.set_cursor(l.head());
    let mut v = Vec::new();
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        v.push(e);
        e = exe::llist_get_next(l);
    }
    v
}

/// The comparer's dry run: the copy runs without the calls that touch the rest of the game (the unrest with a random
/// draw, the news item, the scheduling, the scouting lists and the contract offers), which cannot run twice.
pub(crate) static OFFER_RESPONSE_DRY_RUN: AtomicBool = AtomicBool::new(false);

/// The offers that the dry run moved from status 0xf to 8 (`dry_run_restore_contract_offers`), returned to 0xf after
/// the copy.
pub(crate) static mut DRY_RUN_OFFERS_TO_RESTORE: Vec<usize> = Vec::new();

/// In the rehearsal, what `resubmit_held_offers` (the person's stored contract offers come back) changes in what the offer mark
/// reads.
///
/// In each stored contract offer of the person (list [[0xae1050]+0x38], +0 the id) linked to a transfer offer (+0x59
/// the slot, ≠ −1; `offer_slot` of the management [0xde1f54]) with the same series (+0x5d = its +0x24), an offer in status
/// 0xf goes back to 8 and no longer counts as closed (recorded for undo).
pub(crate) unsafe fn dry_run_restore_contract_offers(id: usize) {
    for e in llist_items_keep_cursor(Llist(read_usize(read_usize(G_CONTRACT_MANAGER) + contract_manager_fields::HELD_OFFERS))) {
        if read_usize(e) != id || read_usize(e + contract_offer::TRANSFER_OFFER_SLOT) == usize::MAX {
            continue;
        }
        let v = exe::transfer_manager_get_offer_slot(read_usize(G_TRANSFER_MANAGER), read_usize(e + contract_offer::TRANSFER_OFFER_SLOT) as i32);
        if v == 0 || read_usize(v) == 0 {
            continue;
        }
        let r = Offer(read_usize(v));
        if r.serial() == read_usize(e + contract_offer::TRANSFER_OFFER_SERIAL) && r.status() == offer_status::COLLAPSED {
            r.set_status(offer_status::AWAITING_PLAYER_DECISION);
            (*core::ptr::addr_of_mut!(DRY_RUN_OFFERS_TO_RESTORE)).push(r.addr());
        }
    }
}

/// Transfer manager -> its Shortlist_Manager (+0x856).
pub(crate) unsafe fn shortlist_manager_of(this: TransferManagerFields) -> usize {
    this.shortlist_manager()
}

/// Shortlist_Manager::clear_bid_markers_for_player(club, person); nothing during the dry run.
pub(crate) unsafe fn clear_bid_markers(this: usize, club: usize, person: usize) {
    if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        return;
    }
    exe::shortlist_manager_clear_bid_markers_for_player(shortlist_manager_of(TransferManagerFields(this)), club, person);
}

/// Shortlist_Manager::update_staff_status(person, club, event, type); nothing during the dry run.
pub(crate) unsafe fn update_shortlist_status(this: usize, person: usize, club: usize, event: u32, kind: u32) {
    if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        return;
    }
    (exe::shortlist_manager_update_staff_status(shortlist_manager_of(TransferManagerFields(this)), person, club, event, kind) as usize);
}

/// A thiscall(transfer manager, offer) call with ret 4: `0x8c1290` (unsettle), `0x8cbf70` (remove the future transfer)
/// or `0x8c6db0` (close the offer's contract offers).
///
/// In the dry run, nothing, except bit 0x10 of the person's mark which `0x8cbf70` clears (the comparer reads that byte;
/// it neither reads nor restores the marks of the exchange players).
pub(crate) unsafe fn call_with_offer(f: usize, this: TransferManagerFields, o: Offer) {
    if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        if f == 0x8cbf70 {
            *((this.person_flags().wrapping_add(o.target_staff_id().wrapping_mul(8))) as *mut u8) &= 0xef;
        }
        return;
    }
    let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(f);
    f(this.addr(), o.addr());
}

/// Offer status (+0x2c) is 2, 3, 4, 0x10, 0x14, or 0xf with +0x2e >= 3 (closed for the under-offer mark).
pub(crate) unsafe fn offer_is_closed(o: Offer) -> bool {
    match o.status() {
        2 | 3 | 0x14 | 0x10 | 4 => true,
        0xf => o.response_round() >= 3,
        _ => false,
    }
}

/// If the offer and all rival offers in its list (+0) are closed, clears bit 0 of the target's flags record (+0x86e).
pub(crate) unsafe fn clear_offer_mark_if_closed(this: TransferManagerFields, o: Offer) {
    if !offer_is_closed(o) {
        return;
    }
    let rivais = Llist(read_usize(o.addr()));
    if !rivais.is_null() {
        rivais.set_cursor(rivais.head());
        let mut e = exe::llist_get_next(read_usize(o.addr()));
        while e != 0 {
            let r = read_usize(read_usize(this.addr()).wrapping_add(read_usize(e).wrapping_mul(4)));
            if !offer_is_closed(Offer(r)) {
                return;
            }
            e = exe::llist_get_next(read_usize(o.addr()));
        }
    }
    let m = (this.person_flags().wrapping_add(o.target_staff_id().wrapping_mul(8))) as *mut u8;
    if *m & 1 != 0 {
        *m &= 0xfe;
    }
}

/// The start of the buyer's shortlist (`exe::shortlist_manager_find_club_shortlist_entry`) and the contract offers (`remove_contract_offer` and, via slot +0x20, `remove_contract_offer_for_transfer` of
/// each player in the exchange, whose mark +4 is zeroed), with +0x10 zeroed between them.
///
/// And, with an exchange, a seller and a computer-controlled seller (`exe::human_manager_is_human_club`), the status in the buyer's shortlist of
/// each exchange player who was on it (`is_on_shortlist`, `update_staff_status` event 1).
pub(crate) unsafe fn update_buyer_shortlist_entry(this: usize, o: Offer) {
    let e = exe::shortlist_manager_find_club_shortlist_entry(shortlist_manager_of(TransferManagerFields(this)), friendly_club_by_id(o.buyer_club_id()), staff_records_staff_by_id(o.target_staff_id()), (o.job_type() != job_kind::PLAYER) as u32, 0);
    if e != 0 {
        // simplification: the original pushes the entry pointer register with the setne in the low byte; 0x843e10 only reads
        // o byte
        let kind = (e as u32 & !0xff) | (read_u8(e) != 0xb) as u32;
        update_shortlist_status(this, (staff_records_staff_by_id(o.target_staff_id())).addr(), (friendly_club_by_id(o.buyer_club_id())).addr(), 1, kind);
    }
}

/// Removes the contract offers of the target and of each exchange player (clearing +0x10 and each item's +4), and
/// updates the buyer's shortlist status of exchange players when the seller is AI.
pub(crate) unsafe fn withdraw_offer_contract_offers(this: usize, o: Offer, seller: usize, buyer: usize) {
    if !OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(o.target_staff_id()), friendly_club_by_id(o.buyer_club_id()));
    }
    o.set_terms_state(terms_state::NONE);
    let swap = o.exchange_players();
    if !swap.is_null() {
        for e in llist_items_from_start(swap) {
            if !OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
                exe::contract_manager_remove_contract_offer_for_transfer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(read_usize(e)), o.slot_index());
            }
            write_u8(e + 4, 0);
        }
    }
    if !o.exchange_players().is_null() && seller != 0 && exe::human_manager_is_human_club(seller, 0, 1, 0, 0) == 0 {
        for e in llist_items_from_start(o.exchange_players()) {
            if exe::shortlist_manager_is_on_shortlist(shortlist_manager_of(TransferManagerFields(this)), staff_records_staff_by_id(read_usize(e)), buyer) != 0 {
                update_shortlist_status(this, (staff_records_staff_by_id(read_usize(e))).addr(), buyer, 1, 0);
            }
        }
    }
}

/// Clears the buyer's bid markers for the target and the seller club's markers for each exchange player.
pub(crate) unsafe fn clear_offer_and_exchange_markers(this: usize, o: Offer, seller: usize) {
    let p = staff_records_staff_by_id(o.target_staff_id());
    clear_bid_markers(this, (friendly_club_by_id(o.buyer_club_id())).addr(), p.addr()); // cpx1: unmark the bids of the buyer
    let swap = o.exchange_players();
    if !swap.is_null() {
        for e in llist_items_from_start(swap) {
            clear_bid_markers(this, seller, (staff_records_staff_by_id(read_usize(e))).addr());
        }
    }
}

/// Person -> club of their contract (or 0), with the contract stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn contract_club_stored(person: usize) -> usize {
    let c = Contract(transfer_manager_get_contract_and_store(person));
    if c.is_null() {
        0
    } else {
        (friendly_club_by_id(c.club())).addr()
    }
}

/// TRANSFER_MANAGER post_offer_rejected_news(offer, reason); nothing during the dry run.
pub(crate) unsafe fn transfer_manager_post_offer_rejected_news(this: usize, o: Offer, reason: u32) {
    if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        return;
    }
    exe::transfer_manager_post_offer_rejected_news(this, o, reason);
}

/// TRANSFER_MANAGER::schedule_offer(offer, days, 0); nothing during the dry run.
pub(crate) unsafe fn schedule_offer_unless_dry_run(this: usize, o: Offer, days: u32) {
    if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
        return;
    }
    exe::transfer_manager_schedule_offer(this, o, days, 0);
}

/// Rejects the offer: the player may become unsettled, state 2, bids unmarked, contract offers closed, the news, back
/// in 25 days for removal and the person's offer flag. Ret 0xc: `TRANSFER_MANAGER::reject_transfer_offer(slot, mark,
/// reason)`, from the selling club that refuses (`club_rejects_offer` and the bid evaluation). With `mark`,
/// `offer::PLAYER_AWARE` of the offer = 1; the player may become unsettled (`unsettle_player_after_bid`); a future
/// transfer (state `offer_status::FUTURE_TRANSFER`): leaves the list (`remove_future_transfer`). State 2 (refused,
/// `offer_status::REJECTED`); the buyer's bids for the player and those of the contract club for the exchange players
/// are removed (`clear_bid_markers_for_player`); the linked contract offers are closed
/// (`transfer_manager_close_offer_contract_offers`); the news (`post_offer_rejected_news`); the offer comes back in 25
/// days (`schedule_offer`) to be removed. With no open rival, the person's offer mark is removed (`person_flags()`).
/// The buyer's scouting list (`exe::shortlist_manager_find_club_shortlist_entry`, `update_staff_status`), the contract
/// offers (`remove_contract_offer`, `remove_contract_offer_for_transfer`) and +0x10 = 0; with an exchange and a
/// computer seller, the exchange players in the buyer's list (`is_on_shortlist`, `update_staff_status`).
/// Original: `reject_transfer_offer` (0x8bf680, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn reject_transfer_offer(this: usize, slot: *mut usize, mark: u32, reason: u32) {
    let o = Offer(*slot);
    let seller = contract_club_stored((staff_records_staff_by_id(o.target_staff_id())).addr());
    let buyer = friendly_club_by_id(o.buyer_club_id());
    if mark != 0 {
        write_u8(*slot + offer::PLAYER_AWARE, 1);
    }
    covered!("cpx_1 refusal unsettles");
    call_with_offer(0x8c1290, TransferManagerFields(this), o); // cpx1: the unsettlement from the refusal
    let current = Offer(*slot);
    if current.status() == offer_status::FUTURE_TRANSFER {
        call_with_offer(0x8cbf70, TransferManagerFields(this), current);
    }
    o.set_status(offer_status::REJECTED);
    let vendedor2 = contract_club_stored((staff_records_staff_by_id(o.target_staff_id())).addr());
    covered!("cpx_1 refusal unmarks");
    clear_offer_and_exchange_markers(this, o, vendedor2);
    call_with_offer(0x8c6db0, TransferManagerFields(this), o);
    transfer_manager_post_offer_rejected_news(this, o, reason);
    schedule_offer_unless_dry_run(this, o, 0x19);
    clear_offer_mark_if_closed(TransferManagerFields(this), o);
    update_buyer_shortlist_entry(this, o);
    withdraw_offer_contract_offers(this, o, seller, buyer.addr());
}

/// Withdraws the offer: state 3, held contract offers resubmitted, bids unmarked, back in 10 days; for reason 2, the
/// unsettling; the news and the contract offers. Ret 0xc: `TRANSFER_MANAGER::withdraw_transfer_offer(slot, mark,
/// reason)`, from the buyer who gives up (the bid review and the collapsed offers). With `mark`, `offer::PLAYER_AWARE`
/// = 1; a future transfer: leaves the list (`remove_future_transfer`); state 0xb and above: the held contract offers
/// come back (`resubmit_held_offers`). State 3 (withdrawn, `offer_status::WITHDRAWN`); the linked contract offers are
/// closed (`transfer_manager_close_offer_contract_offers`); the bids are removed (`clear_bid_markers_for_player`);
/// `terms_state` = `terms_state::REFUSED`; the offer comes back in 10 days (`schedule_offer`). With no open rival, the
/// person's offer mark is removed. Reason 2: the player may become unsettled (`unsettle_player_after_bid`). The buyer's
/// scouting list, the news (`post_offer_rejected_news`), the contract offers and +0x10 = 0; with an exchange and a
/// computer seller, the exchange players in the buyer's list.
/// Original: `withdraw_transfer_offer` (0x8bfcb0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn withdraw_transfer_offer(this: usize, slot: *mut usize, mark: u32, reason: u32) {
    let o = Offer(*slot);
    let seller = contract_club_stored((staff_records_staff_by_id(o.target_staff_id())).addr());
    let buyer = friendly_club_by_id(o.buyer_club_id());
    if mark != 0 {
        write_u8(*slot + offer::PLAYER_AWARE, 1);
    }
    let current = Offer(*slot);
    if current.status() == offer_status::FUTURE_TRANSFER {
        call_with_offer(0x8cbf70, TransferManagerFields(this), current);
    }
    if o.status() as i8 >= 0xb {
        if OFFER_RESPONSE_DRY_RUN.load(Relaxed) {
            dry_run_restore_contract_offers(o.target_staff_id());
        } else {
            exe::contract_manager_resubmit_held_offers(read_usize(G_CONTRACT_MANAGER), o.target_staff_id());
        }
    }
    o.set_status(offer_status::WITHDRAWN);
    call_with_offer(0x8c6db0, TransferManagerFields(this), o);
    let vendedor2 = contract_club_stored((staff_records_staff_by_id(o.target_staff_id())).addr());
    clear_offer_and_exchange_markers(this, o, vendedor2);
    o.set_terms_state(terms_state::REFUSED);
    schedule_offer_unless_dry_run(this, o, 0xa);
    clear_offer_mark_if_closed(TransferManagerFields(this), o);
    if reason as u16 == 2 { // cpx1: só o motivo 2 desassossega
        call_with_offer(0x8c1290, TransferManagerFields(this), o);
    } else {
        covered!("cpx_1 withdrawal without unsettling");
    }
    update_buyer_shortlist_entry(this, o);
    transfer_manager_post_offer_rejected_news(read_usize(G_TRANSFER_MANAGER), o, reason);
    withdraw_offer_contract_offers(this, o, seller, buyer.addr());
}

/// All node pointers of a LLIST (empty if null), restoring its cursor afterwards.
pub(crate) unsafe fn llist_items_keep_cursor(l: Llist) -> Vec<usize> {
    if l.is_null() {
        return Vec::new();
    }
    let cursor = l.cursor();
    let v = llist_items_from_start(l);
    l.set_cursor(cursor);
    v
}

/// The comparer of offer rejection and withdrawal.
///
/// The copy as a dry run (without the calls that touch the rest of the game) and the original from the same state (the
/// offer, its two lists, the exchange slots, the person's record at +0x86e and [0xae1080]); equal: the status (+0x2c),
/// +0x10, the +4 mark of each player in the exchange and the person's under-offer mark, which the original writes
/// independently of the calls.
pub(crate) unsafe fn compare_reject_withdraw(name: &str, this: TransferManagerFields, slot: *mut usize, original: impl FnOnce(), copy: impl FnOnce()) {
    let o = Offer(*slot);
    let mark = this.person_flags().wrapping_add(o.target_staff_id().wrapping_mul(8));
    let nos = llist_items_keep_cursor(o.exchange_players());
    let mut regions = vec![(o.addr(), 0x30usize), (mark, 8), (G_CONTRACT_LOOKUP_RESULT, 4)];
    for l in [read_usize(o.addr()), o.exchange_players().addr()] {
        if l != 0 {
            regions.push((l, 0xe));
        }
    }
    for &e in &nos {
        regions.push((e, 5));
    }
    let before = crate::comparison::MemorySnapshot::read(&regions);
    OFFER_RESPONSE_DRY_RUN.store(true, Relaxed);
    crate::rng::pause_trace(copy);
    OFFER_RESPONSE_DRY_RUN.store(false, Relaxed);
    let mr = crate::comparison::MemorySnapshot::read(&regions);
    for r in (*core::ptr::addr_of_mut!(DRY_RUN_OFFERS_TO_RESTORE)).drain(..) {
        write_u8(r + offer::STATUS, 0xf);
    }
    before.write_back();
    original();
    let mo = crate::comparison::MemorySnapshot::read(&regions);
    let (a, b) = (&mo.0, &mr.0);
    let mut same = a[0].1[0x2c] == b[0].1[0x2c] && a[0].1[0x10] == b[0].1[0x10] && a[1].1[0] == b[1].1[0];
    for k in regions.len() - nos.len()..regions.len() {
        same &= a[k].1[4] == b[k].1[4];
    }
    SCOREBOARD.record(same, || format!("{}(offer {:#x}) original={:x?} rust={:x?}", name, o.addr(), mo, mr));
}

/// Sends the 0xfa1 news of a rejected or withdrawn offer, with the reason, to the interested human clubs. Ret 8; SEH
/// frame for the local news item: `TRANSFER_MANAGER::post_offer_rejected_news(o, reason)`, from the refusal, the
/// withdrawal and the loan refusal. The human clubs that receive it
/// (`exe::transfer_manager_collect_offer_news_recipients`, with 0x2d if the offer is refused, otherwise 0x2e; up to
/// 30); with none, nothing. News 0xfa1: the person (the id and the three keys), the contract club (without a type 5
/// contract; none for reason 6 with `pre_contract()`), the buyer, the exchange list (`exchange_players()`), the state,
/// the reason, `offer_type()`, the total value (`exe::transfer_offer_get_total_value` with 0, 0, 0, 1) and the contract
/// club's division (`club::DIVISION`); to each recipient, in slot 12, 1 if it is the buyer or the contract club.
/// Original: `post_offer_rejected_news` (0x8d5170, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_offer_rejected_news(this: usize, o: usize, reason: u32) {
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let tipo5 = |c: Contract| c.contract_type() & 0x3f == 5;
    let c = transfer_manager_get_contract_and_store(p.addr());
    let of_contract = if c == 0 || tipo5(Contract(c)) { 0 } else { (friendly_club_by_id(read_usize(c + contract::CLUB))).addr() };
    let mut list = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, (o.status() != offer_status::REJECTED) as u32 + 0x2d, list.as_mut_ptr(), 0x1e) as i8;
    if n == 0 {
        return;
    }
    let c = transfer_manager_get_contract_and_store(p.addr());
    let mut club = if c == 0 || tipo5(Contract(c)) { 0 } else { (friendly_club_by_id(read_usize(c + contract::CLUB))).addr() };
    let c = transfer_manager_get_contract_and_store(p.addr());
    if c != 0 && tipo5(Contract(c)) {
        club = 0;
    }
    if reason as i16 == 6 && o.pre_contract() != 0 {
        club = 0;
    }
    covered!("cpx_1 refusal news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfa1, 0);
    exe::newsitem_set_slot(nt, 0, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 1, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, if club != 0 { read_usize(club) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nt, 5, o.buyer_club_id() as u32);
    exe::newsitem_set_slot(nt, 6, o.exchange_players().addr() as u32);
    exe::newsitem_set_slot(nt, 7, o.status() as i8 as u32);
    exe::newsitem_set_slot(nt, 8, reason as i16 as u32);
    exe::newsitem_set_slot(nt, 9, o.offer_type() as i8 as u32);
    exe::newsitem_set_slot(nt, 10, exe::transfer_offer_get_total_value(o, 0, 0, 0, 1) as u32);
    let division = if club != 0 { read_usize(club + club::DIVISION) } else { 0 };
    exe::newsitem_set_slot(nt, 11, if division != 0 { read_usize(division) as u32 } else { u32::MAX });
    for &d in list.iter().take(n.max(0) as usize) {
        exe::newsitem_set_slot(nt, 12, (d == buyer.addr() || d == of_contract) as u32);
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, d);
    }
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Person -> main contract, also written to G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn get_contract_store_lookup(person: Staff) -> Contract {
    let c = contract_of_staff(person.addr());
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    c
}

/// The dry run of the comparer.
///
/// The copy stops before the grievance (`0x867700`), the escape (`0x419840`) and the dislikes (`0x547e70`, `0x547af0`),
/// which touch the rest of the game, and records that it got there.
pub(crate) static UNSETTLE_PLAYER_DRY_RUN: AtomicBool = AtomicBool::new(false);
pub(crate) static UNSETTLE_PLAYER_REACHED: AtomicBool = AtomicBool::new(false);

/// A random draw against the buyer's reputation flags the player as unsettled; when flagged, a score from his
/// attributes and interest leads to the 0x80 complaint, going missing and grudges. Ret 4:
/// `TRANSFER_MANAGER::unsettle_player_after_bid(o)`, from the refusal (`reject_transfer_offer`), the withdrawal with
/// reason 2 (`withdraw_transfer_offer`) and the club that refuses (`club_rejects_offer`). Random(5750) + 4250 below the
/// buyer's reputation (`reputation()`): `player_aware` of the offer = 1. With `player_aware` = 1, a contract club, a
/// buyer and a player sheet: the interest x (`staff_interest_in_joining_club` by status `get_squad_status_for_club`)
/// and the score n = (8 × ambition² − 1600) − reputation / 40 − min(x⁴, 300 × x) − 2 × loyalty²... (attributes
/// `temperament()`, `ambition()`, `professionalism()`, `loyalty()` through the game's pow); transfer-listed
/// (`transfer_status()` & 8): − 2000 − random(6000). With x of 5.5, n < −random(700), (n < −4000 or `professionalism()`
/// + `loyalty()` < 15), reputation above 3500 and the offer's weighted value (`exe::transfer_offer_get_weighted_value`)
/// above the lesser of 1.5 × value (`calc_player_value`) and 0.8 × price (`exe::contract_manager_calc_asking_price`):
/// the 0x80 complaint (`exe::staff_contract_apply_event_flags`); a player of 5250, aged 19 to 31, n < −8000, with the
/// criterion (`staff_criterion`), without flag +1 of record `person_flags()` and present (`is_player_awol`): goes
/// missing (`exe::awol_start_absence`) and, with `morale()` − random(200) + random(400) < −150, rejects the club
/// (`staff_add_disliked_club`). x above 10, n < −5000 or the lesser below 0.75 × the weighted value: dislike of the
/// manager (`exe::staff_add_disliked_staff`).
/// Original: `unsettle_player_after_bid` (0x8c1290, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn unsettle_player_after_bid(this: usize, o: usize) {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let c = Contract((get_contract_store_lookup(p)).addr());
    let of_contract = Club(if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() });
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let r = random(0x1676);
    covered!("cpx_2 unsettling draw");
    if (buyer.reputation() as i32) > r.wrapping_add(0x109a) { // cpx2: the unsettlement random draw
        o.set_player_aware(1);
    }
    if o.player_aware() != 1 || of_contract.is_null() || buyer.is_null() || p.player().is_null() {
        return;
    }
    let c2 = Contract((contract_of_staff(p.addr())).addr());
    let lists = this.shortlist_manager();
    let e = exe::shortlist_manager_get_squad_status_for_club(lists, p, buyer, 0);
    // simplification: the original pushes the dword of the slot where it stored the byte (the rest is stack leftover); 0x846920 only reads the
    // byte
    let x = exe::shortlist_manager_staff_interest_in_joining_club(lists, p, buyer, 1, 0, e as u32, 0);
    let pw = game_pow(x, read_f64(rdata::F64_4));
    let a = x * read_f64(rdata::F64_300);
    let v = if !(pw >= a) { pw } else { a };
    let mut n = ftol(game_pow((p.temperament() as i32) as f64, read_f64(rdata::F64_2)) * read_f64(rdata::F64_8) - read_f64(rdata::F64_1600)) as i16;
    let sheet = p.player();
    n = n.wrapping_sub((sheet.current_reputation() as i32 / 40) as i16);
    n = n.wrapping_sub(ftol(v) as i16);
    n = n.wrapping_sub(ftol(game_pow((p.ambition() as i32) as f64, read_f64(rdata::F64_2))) as i16);
    n = n.wrapping_add(ftol(game_pow((p.professionalism() as i32) as f64, read_f64(rdata::F64_3))) as i16);
    n = n.wrapping_add(ftol(game_pow((p.loyalty() as i32) as f64, read_f64(rdata::F64_3))) as i16);
    if c2.is_null() {
        return;
    }
    if c2.transfer_status() & 8 != 0 {
        covered!("cpx_2 listed");
        n = n.wrapping_add((-2000i32).wrapping_sub(random(0x1770)) as i16); // cpx2: the discount of the listed player
    }
    covered!("cpx_2 interest evaluated");
    if !(x >= read_f64(rdata::F64_5_5)) { // cpx2: o interesse mínimo;
        return;
    }
    if n as i32 >= -random(0x2bc) {
        return;
    }
    if n >= -4000 && (p.professionalism() as i32) + (p.loyalty() as i32) >= 0xf {
        return;
    }
    if p.player().current_reputation() <= 0xdac {
        return;
    }
    let value: unsafe extern "thiscall" fn(usize, usize, usize, u32, i32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_PLAYER_VALUE);
    let price: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, u32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_ASKING_PRICE);
    let a1 = ftol(value(read_usize(G_CONTRACT_MANAGER), p.addr(), of_contract.addr(), 0, -1, 0) as f64 * read_f64(rdata::F64_1_5));
    let b1 = ftol(price(read_usize(G_CONTRACT_MANAGER), of_contract.addr(), buyer.addr(), p.addr(), 0, 1, 1) as f64 * read_f64(rdata::F64_0_8));
    let pond = exe::transfer_offer_get_weighted_value(o, 0, 0, 0, 1, 1);
    let smaller = if a1 < b1 { a1 } else { b1 };
    if pond < smaller {
        return;
    }
    if UNSETTLE_PLAYER_DRY_RUN.load(Relaxed) {
        UNSETTLE_PLAYER_REACHED.store(true, Relaxed);
        return;
    }
    covered!("cpx_2 unsettled");
    exe::staff_contract_apply_event_flags(c2, 0x80, 0);
    let age = (p.age() as i8) as i32;
    if p.player().current_reputation() > 0x1482 && age > 0x12 && age < 0x20 && n < -8000 {
        if exe::staff_contract_wants_to_leave(c2) != 0
            && read_u8(this.person_flags().wrapping_add(read_usize(p.addr()).wrapping_mul(8)) + 1) == 0
            && exe::awol_is_player_awol(read_usize(G_AWOL), p, 0) == 0
        {
            exe::awol_start_absence(read_usize(G_AWOL), p, buyer, 1);
            let strength = c2.morale() as i32;
            let r1 = random(0xc8);
            let r2 = random(0x190);
            if strength.wrapping_sub(r1).wrapping_add(r2) < -150 {
                exe::staff_add_disliked_club(p, of_contract, 1);
            }
        }
    }
    if x > read_f64(rdata::F64_10) || n < -5000 || (smaller as f64) < pond as f64 * read_f64(rdata::F64_0_75) {
        exe::staff_add_disliked_staff(p, of_contract.manager().addr(), 1);
    }
}

/// Sends the 0xfb0 news of a collapsed offer, with the club and the reason, to the interested human clubs. Ret 0xc; SEH
/// frame for the local news item: `TRANSFER_MANAGER::post_offer_collapsed_news(o, club, reason)`, from the accepted
/// contract offer (`complete_accepted_contract_offer`), the collapsed offer (`collapse_offer`), the work permits
/// (`check_offer_work_permits`) and `exe::transfer_manager_cancel_club_offers`. The human clubs that receive it
/// (`exe::transfer_manager_collect_offer_news_recipients` with 0x2f, up to 30); with none, nothing. News 0xfb0: the
/// contract club (without a type 5 contract), the buyer, the person (the id and the three keys), the club, the reason
/// and `offer_type()`; to each recipient, except the club itself for reason 0xb.
/// Original: `post_offer_collapsed_news` (0x8de790, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_offer_collapsed_news(this: usize, o: usize, club: usize, reason: u32) {
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let c = Contract((get_contract_store_lookup(p)).addr());
    let mut of_contract = if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (friendly_club_by_id(c.club())).addr() };
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let mut list = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, 0x2f, list.as_mut_ptr(), 0x1e) as i8;
    if n == 0 {
        return;
    }
    if of_contract != 0 && read_u8((contract_of_staff(p.addr())).addr() + contract::CONTRACT_TYPE) & 0x3f == 5 {
        of_contract = 0;
    }
    covered!("cpx_2 offer undone news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfb0, 0);
    exe::newsitem_set_slot(nt, 0, if of_contract != 0 { read_usize(of_contract) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nt, 1, read_usize(buyer.addr()) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 5, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 6, if club != 0 { read_usize(club) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nt, 7, reason as i16 as u32);
    exe::newsitem_set_slot(nt, 8, o.offer_type() as i8 as u32);
    for &d in list.iter().take(n.max(0) as usize) {
        if d != club || reason as u16 != 0xb {
            exe::news_send_to_club_manager(read_usize(G_NEWS), nt, d);
        }
    }
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Sends the 0xfa6 news of appearance money paid, to the paying club and to the contract club. Ret 0x10; SEH frame for
/// the local news item: `TRANSFER_MANAGER::post_appearance_money_news(clausula, value, kind, silent)`, from the
/// appearance bonus (`pay_appearance_money`). Silent, without a contract or without its club: nothing. Otherwise news
/// 0xfa6: the clause's person (+0: the id and the three keys), `appearance_clause::AMOUNT`, the amount, the paying club
/// (`appearance_clause::CLUB_ID`), the type and the contract club; to the paying club and to the contract club.
/// Original: `post_appearance_money_news` (0x8db8a0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_appearance_money_news(this: usize, clausula: usize, value: u32, kind: u32, silent: u32) {
    let _ = this;
    if silent != 0 {
        return;
    }
    let p = Staff((staff_records_staff_by_id(read_usize(clausula))).addr());
    let c = get_contract_store_lookup(p);
    if c.is_null() || friendly_club_by_id(c.club()) == Club(0) {
        return;
    }
    covered!("cpx_2 appearances bonus news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfa6, 0);
    exe::newsitem_set_slot(nt, 0, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 1, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, read_usize(clausula + appearance_clause::AMOUNT) as u32);
    exe::newsitem_set_slot(nt, 5, value);
    exe::newsitem_set_slot(nt, 6, read_usize(clausula + appearance_clause::CLUB_ID) as u32);
    exe::newsitem_set_slot(nt, 7, kind as i8 as u32);
    let c = get_contract_store_lookup(p);
    // the original reads the contract’s club id even without a contract (record 0): never happens here
    let club = if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() };
    exe::newsitem_set_slot(nt, 8, read_usize(club) as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), nt, friendly_club_by_id(read_usize(clausula + appearance_clause::CLUB_ID)));
    let c = get_contract_store_lookup(p);
    exe::news_send_to_club_manager(read_usize(G_NEWS), nt, if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() });
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Person -> club of their main contract unless it is type 5 (or 0), contract stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn contract_club_not_type5(person: usize) -> usize {
    let c = Contract((get_contract_store_lookup(Staff(person))).addr());
    if c.is_null() || c.contract_type() & 0x3f == 5 {
        0
    } else {
        (friendly_club_by_id(c.club())).addr()
    }
}

/// For a non-human club that uses squad numbers (SQUAD_MANAGER), allocates the numbers of new arrivals.
pub(crate) unsafe fn allocate_arrival_squad_numbers(club: usize) {
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 {
        return;
    }
    if exe::squad_manager_club_uses_squad_numbers(read_usize(G_SQUAD_MANAGER), club, 0) != 0 {
        exe::squad_manager_allocate_squad_number(read_usize(G_SQUAD_MANAGER), club, (0) as usize); // cpx3: the shirt numbers of the newcomers
    }
}

/// Carries out the transfer: board confidence, nation rules, clauses, payment, records, former clubs' cut, the player
/// and the exchange players moved, squad numbers, state 0x14 and back in 10 days. Ret 4:
/// `TRANSFER_MANAGER::finalise_transfer(o)`, from the closing of the offer (`try_complete_offer`) and from the future
/// transfer. The boards' confidence (`apply_transfer_confidence_changes`); the rules of the buyer's nation (the 28 at
/// `transfer_manager_fields::TRANSFER_RULES`, by nation `transfer_rules::NATION_ID`): method 1 (without `offer_type()`)
/// or 2 with the offer; the previous clauses (`settle_previous_transfer_clauses`); with a seller (contract not of type
/// 5), the payment (`pay_fee_and_record_clauses`); without `offer_type()` = 1, the manager's records
/// (`add_transfer_records`); the club records (`update_transfer_fee_records`). With an exchange, the first exchange
/// player leaves his club's squad (`club::SQUAD`, 50 slots). With a fee (`fee()`) and without `non_player()` on the
/// person, the former clubs' cut (`pay_former_club_fee_cuts`). The player goes to the buyer
/// (`exe::transfer_manager_move_player_to_club`) and the exchange players to the seller, with the squad numbers; state
/// 0x14 (`offer_status::COMPLETED`), the offer comes back in 10 days (`schedule_offer`); with no open rival, the offer
/// mark (`person_flags()`) is removed; the bids (`clear_bid_markers_for_player`) and the linked contract offers
/// (`transfer_manager_close_offer_contract_offers`).
/// Original: `finalise_transfer` (0x8c9390, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn finalise_transfer(this: usize, o: usize) {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let p = staff_records_staff_by_id(o.target_staff_id());
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let seller = contract_club_not_type5(p.addr());
    covered!("cpx_3 boards confidence");
    exe::manager_manager_apply_transfer_confidence_changes(read_usize(G_MANAGER_MANAGER), o); // cpx3: the confidence of the boards
    let nation = read_usize((friendly_club_by_id(o.buyer_club_id())).addr() + club::NATION);
    for k in 0..0x1c {
        let rules = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(rules + transfer_rules::NATION_ID) == nation {
            if rules != 0 {
                let metodo = read_usize(read_usize(rules) + if o.offer_type() == 0 { 4 } else { 8 });
                let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(metodo);
                f(rules, o.addr());
            }
            break;
        }
    }
    let with_offer = |f: usize, t: usize| {
        let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(f);
        f(t, o.addr());
    };
    with_offer(0x8c91e0, this.addr());
    if seller != 0 {
        covered!("cpx_3 pays the transfer");
        with_offer(0x8ca8a0, this.addr()); // cpx3: the transfer payment
    }
    if o.offer_type() != 1 {
        with_offer(0x86cd70, read_usize(G_STAFF_RECORDS));
    }
    with_offer(0x448760, read_usize(G_CLUB_RECORDS));
    let swap = o.exchange_players();
    if !swap.is_null() {
        let next: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(FN_LLIST_GET_NEXT);
        swap.set_cursor(swap.head());
        let q = Staff((staff_records_staff_by_id(read_usize(next(o.exchange_players().addr())))).addr());
        let club = q.club_job();
        // fix (DEFEITOS_DO_ORIGINAL 0x8c94c5, community vascobenny protection): an exchange player without a club
        // (contract ended before the deal) made the original read the squad of club 0; skip it
        if club.is_null() {
            fixed!("0x8c94c5", "exchange player {:#x} without a club: no squad slot to clear", q.addr());
        }
        for j in 0..if club.is_null() { 0 } else { 0x32usize } {
            let slot = club.addr() + club::SQUAD + j * 4;
            if read_usize(slot) == q.addr() {
                write_usize(slot, 0);
                break;
            }
        }
    }
    if o.fee() != 0 && p.non_player().addr() == 0 {
        covered!("cpx_3 share of previous clubs");
        with_offer(0x8e4f20, this.addr()); // cpx3: the share of the previous clubs
    }
    exe::transfer_manager_move_player_to_club(this, p, buyer, o);
    allocate_arrival_squad_numbers(buyer.addr());
    if !o.exchange_players().is_null() {
        for e in llist_items_from_start(o.exchange_players()) {
            exe::transfer_manager_move_player_to_club(this, staff_records_staff_by_id(read_usize(e)), seller, o);
        }
        allocate_arrival_squad_numbers(seller);
    }
    o.set_status(offer_status::COMPLETED);
    exe::transfer_manager_schedule_offer(this, o, 0xa, 0);
    'marca: {
        if !offer_is_closed(o) {
            break 'marca;
        }
        let rivais = Llist(read_usize(o.addr()));
        if !rivais.is_null() {
            let next: unsafe extern "thiscall" fn(usize) -> usize = core::mem::transmute(FN_LLIST_GET_NEXT);
            rivais.set_cursor(rivais.head());
            let mut e = next(read_usize(o.addr()));
            while e != 0 {
                if !offer_is_closed(Offer(read_usize(read_usize(this.addr()).wrapping_add(read_usize(e).wrapping_mul(4))))) {
                    break 'marca;
                }
                e = next(read_usize(o.addr()));
            }
        }
        let m = (this.person_flags().wrapping_add(o.target_staff_id().wrapping_mul(8))) as *mut u8;
        if *m & 1 != 0 {
            *m &= 0xfe;
        }
    }
    let p = staff_records_staff_by_id(o.target_staff_id());
    let c = Contract((get_contract_store_lookup(p)).addr());
    let new = if c.is_null() { 0 } else { (friendly_club_by_id(c.club())).addr() };
    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), friendly_club_by_id(o.buyer_club_id()), p);
    if !o.exchange_players().is_null() {
        for e in llist_items_from_start(o.exchange_players()) {
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), new, staff_records_staff_by_id(read_usize(e)));
        }
    }
    with_offer(0x8c6db0, this.addr());
}

// simplification: moves players between clubs, pays and schedules (cannot run twice): original only, with the state plan
// final (0x14, which no later call changes); the copy takes the branches.

/// Writes the person's id and three keys (+0x33 of +4, +8, +0xc) into news slots k..k+3.
pub(crate) unsafe fn put_person_in_news(nt: usize, k: u8, p: Staff) {
    exe::newsitem_set_slot(nt, k as i8, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, k.wrapping_add(1) as i8, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, k.wrapping_add(2) as i8, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, k.wrapping_add(3) as i8, read_usize(p.common_name() + names::ID) as u32);
}

/// Id of the person's non-type-5 contract club, or -1 (value for news slot 5).
pub(crate) unsafe fn contract_club_id_or_minus1(p: usize) -> u32 {
    if contract_club_not_type5(p) == 0 {
        return u32::MAX;
    }
    read_usize(contract_club_not_type5(p)) as u32
}

/// Writes the first three exchange players of the offer into the news from slot k (4 slots each); returns (count, next
/// slot).
pub(crate) unsafe fn put_exchange_players_in_news(nt: usize, o: Offer, mut k: u8) -> (i8, u8) {
    let mut n = 0i8;
    let swap = o.exchange_players();
    if !swap.is_null() {
        for e in llist_items_from_start(swap) {
            if n < 3 {
                put_person_in_news(nt, k, Staff((staff_records_staff_by_id(read_usize(e))).addr()));
                k = k.wrapping_add(4);
            }
            n = n.wrapping_add(1);
        }
    }
    (n, k)
}

/// Sends the news to all managers if the buyer has a human manager, otherwise to each of the first n recipients.
pub(crate) unsafe fn deliver_transfer_news(nt: usize, o: Offer, list: &[usize], n: i8) {
    if exe::news_club_has_human_manager(read_usize(G_NEWS), friendly_club_by_id(o.buyer_club_id())) != 0 {
        exe::news_send_to_all_managers(read_usize(G_NEWS), nt);
        return;
    }
    for &d in list.iter().take(n.max(0) as usize) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, d);
    }
}

/// Sends the 0xfa8 news of a completed transfer, with the fee, the exchange players, a random draw and the player's
/// strong points. Ret 4; SEH frame for the local news item: `TRANSFER_MANAGER::post_transfer_completed_news(o)`, from
/// the closing of the offer (`try_complete_offer`). The human clubs that receive it
/// (`exe::transfer_manager_collect_offer_news_recipients` with 0x5f, up to 30); with none, nothing. News 0xfa8: the
/// person, the buyer, the contract club, the fee (`fee()`), 0, the total value (`exe::transfer_offer_get_total_value`
/// with 1, 1, 0, 1), `pre_contract()`, `job_type()`, the clauses (`exe::transfer_offer_get_clause_total`); with
/// `pre_contract()`, a club contract and `completion_timing()` & 0xf = 3, the end of the contract if it is still to
/// come (slots 10 and 11). The exchange players (up to 3, from slot 15) and how many (14); a random(3) in the next
/// slot; with a player sheet, 1, the strong points (`staff_get_player_strength_flags`, random) and the position mask
/// (`exe::formation_get_position_mask`, as i16), otherwise 0.
/// Original: `post_transfer_completed_news` (0x8dbef0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_transfer_completed_news(this: usize, o: usize) {
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let mut list = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, 0x5f, list.as_mut_ptr(), 0x1e) as i8;
    if n == 0 {
        return;
    }
    covered!("cpx_3 transfer completed news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfa8, 0);
    put_person_in_news(nt, 0, p);
    exe::newsitem_set_slot(nt, 4, o.buyer_club_id() as u32);
    exe::newsitem_set_slot(nt, 5, contract_club_id_or_minus1(p.addr()));
    exe::newsitem_set_slot(nt, 6, o.fee() as u32);
    exe::newsitem_set_slot(nt, 7, 0);
    exe::newsitem_set_slot(nt, 8, exe::transfer_offer_get_total_value(o, 1, 1, 0, 1) as u32);
    exe::newsitem_set_slot(nt, 9, o.pre_contract() as i8 as u32);
    exe::newsitem_set_slot(nt, 0xc, o.job_type() as i8 as u32);
    exe::newsitem_set_slot(nt, 0xd, exe::transfer_offer_get_clause_total(o));
    if o.pre_contract() != 0 && contract_club_not_type5(p.addr()) != 0 && o.completion_timing() & 0xf == 3 {
        let c = Contract((contract_of_staff(p.addr())).addr());
        let year = read_i16(G_CURRENT_DATE_YEAR) as u16;
        let vem = !c.is_null()
            && (year < c.contract_expires_year() as u16 || (year == c.contract_expires_year() as u16 && read_i16(G_CURRENT_DATE) < c.contract_expires()));
        if vem {
            exe::newsitem_set_slot(nt, 10, c.contract_expires() as i32 as u32);
            exe::newsitem_set_slot(nt, 11, c.contract_expires_year() as u16 as u32);
        } else {
            exe::newsitem_set_slot(nt, 10, 0);
            exe::newsitem_set_slot(nt, 11, 0);
        }
    }
    let (m, k) = put_exchange_players_in_news(nt, o, 0xf);
    exe::newsitem_set_slot(nt, 0xe, m as i32 as u32);
    exe::newsitem_set_slot(nt, k as i8, exe::utils_random(3) as u32);
    let sheet = p.player();
    if !sheet.is_null() {
        exe::newsitem_set_slot(nt, k.wrapping_add(1) as i8, 1);
        let club = contract_club_not_type5(p.addr());
        exe::newsitem_set_slot(nt, k.wrapping_add(2) as i8, exe::staff_get_player_strength_flags(p, club));
        exe::newsitem_set_slot(nt, k.wrapping_add(3) as i8, (exe::formation_get_position_mask(p.player()) as i16) as i32 as u32);
    } else {
        exe::newsitem_set_slot(nt, k.wrapping_add(1) as i8, 0);
    }
    deliver_transfer_news(nt, o, &list, n);
}

// simplification: the news item rolls and goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Sends the 0xfb3 news of the clubs' agreement, with the fee, the exchange players and the completion date. Ret 8; SEH
/// frame for the local news item: `TRANSFER_MANAGER::post_transfer_agreed_news(o, data)`, from the clubs' approval
/// (`confirm_offer_by_club`). The human clubs that receive it (`exe::transfer_manager_collect_offer_news_recipients`
/// with 0xf, up to 30); with none, nothing. News 0xfb3: the person, the buyer, the contract club, the fee (`fee()`),
/// `pre_contract()`, the total value (`exe::transfer_offer_get_total_value` with 0, 1, 0, 1), the low nibble of
/// `completion_timing()`, signed, the completion date (signed day, year), the exchange players (up to 3, from slot 13)
/// and how many (12).
/// Original: `post_transfer_agreed_news` (0x8e05d0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_transfer_agreed_news(this: usize, o: usize, data: usize) {
    let o = Offer(o);
    let p = staff_records_staff_by_id(o.target_staff_id());
    let mut list = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, 0xf, list.as_mut_ptr(), 0x1e) as i8;
    if n == 0 {
        return;
    }
    covered!("cpx_3 transfer agreed news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfb3, 0);
    put_person_in_news(nt, 0, p);
    exe::newsitem_set_slot(nt, 4, o.buyer_club_id() as u32);
    exe::newsitem_set_slot(nt, 5, contract_club_id_or_minus1(p.addr()));
    exe::newsitem_set_slot(nt, 6, o.fee() as u32);
    exe::newsitem_set_slot(nt, 7, o.pre_contract() as i8 as u32);
    exe::newsitem_set_slot(nt, 8, exe::transfer_offer_get_total_value(o, 0, 1, 0, 1) as u32);
    exe::newsitem_set_slot(nt, 9, (((o.completion_timing() << 4) as i8) >> 4) as i32 as u32);
    exe::newsitem_set_slot(nt, 0xa, read_i16(data) as i32 as u32);
    exe::newsitem_set_slot(nt, 0xb, read_i16(data + cm_date::YEAR) as u16 as u32);
    let (m, _) = put_exchange_players_in_news(nt, o, 0xd);
    exe::newsitem_set_slot(nt, 0xc, m as i32 as u32);
    deliver_transfer_news(nt, o, &list, n);
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Copies date `origem` into `destino` (Date::operator= `exe::date_operator_3d`).
pub(crate) unsafe fn transfer_manager_assign_date(target: usize, source: usize) {
    let mut result = [0u8; 8];
    exe::date_operator_3d(target, (result.as_mut_ptr()) as usize, source);
}

/// Date `a` (signed day +0, year +2) is before date `b`.
pub(crate) unsafe fn transfer_manager_date_before(a: usize, b: usize) -> bool {
    let (ya, yb) = (read_i16(a + cm_date::YEAR) as u16, read_i16(b + cm_date::YEAR) as u16);
    ya < yb || (ya == yb && read_i16(a) < read_i16(b))
}

/// The loan conditions from the configuration, in the original routine's order; returns the B team (or 0) when they
/// pass.
///
/// The B team linked to the club (`exe::club_get_linked_b_team`; it only counts if it is not the senior team), the club's squad below 50
/// (`database_count_club_squad`), the person without a current loan (`contract_record`), the start date up to today, the end date from today on,
/// and a contract (`exe::contract_manager_get_contract`).
pub(crate) unsafe fn config_loan_allowed(p: usize, club: usize, start: usize, end: usize) -> Option<usize> {
    let mut main = 0u32;
    let mut b = exe::club_get_linked_b_team(club, &mut main, 1);
    if b != 0 && main != 0 {
        b = 0;
    }
    if exe::database_count_club_squad(club, 0, 0) as i8 >= 0x32 || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
        return None;
    }
    if transfer_manager_date_before(G_CURRENT_DATE, start) || transfer_manager_date_before(end, G_CURRENT_DATE) {
        return None;
    }
    if exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p) == 0 {
        return None;
    }
    Some(b)
}

/// Adds a loan from the configuration file: the checks, the contract extended to its end, the loan contract, the squad,
/// the squad numbers and the work permit. Ret 0x10; SEH frame for the local contract:
/// `TRANSFER_MANAGER::add_config_loan(p, club, start, end)`, from the configuration file loans at the start of the
/// game. Through the conditions (config_loan_allowed), the loan goes to the linked B team or to the club: with the end
/// after the person's date `staff::DATE_EXPIRES_CLUB`, the date and the contract end (`contract::CONTRACT_EXPIRES`)
/// move to the end; the local contract (`construct_staff_contract`, `init_from_current_contract` with the end, 0, 1, 1;
/// start in `contract::DATE_STARTED`) is signed (`sign_loan_contract`); the suspensions are kept
/// (`hold_bans_for_loan`); squad 1 (`staff_set_squad_flags`); `squad_selected_for()` `euro_registration::REGISTERED`
/// becomes `euro_registration::REGISTERED_ON_LOAN`; the squad numbers (`club_uses_squad_numbers`,
/// `allocate_squad_number`); in the B team, the person goes to the reserves (`move_to_reserves`). Needing a work permit
/// at the club (`player_needs_work_permit`), the received end moves 7 days and the permit is given (`add_work_permit`
/// with the club's nation and the start year).
/// Original: `add_config_loan` (0x8bf400, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn add_config_loan(this: usize, p: usize, club: usize, start: usize, end: usize) {
    let p = Staff(p);
    let club = Club(club);
    let mut local = [0u8; 0x50]; // o STAFF_CONTRACT local (0x50 bytes)
    let l = Contract(local.as_mut_ptr() as usize);
    exe::new_staff_contract(l);
    let b = match config_loan_allowed(p.addr(), club.addr(), start, end) {
        Some(b) => b,
        None => return,
    };
    // fix (DEFEITOS_DO_ORIGINAL 0x8bf441..0x8bf50b): the original does not check that the person is a player nor that
    // the destination (or its B side) is not already his club: a manager went on loan as a player, or a player sat twice
    // in the same squad ("Database.cpp 17353")
    let destination = if b != 0 { b } else { club.addr() };
    if p.player().is_null() || p.club_job().addr() == destination || p.club_job().addr() == club.addr() {
        fixed!("0x8bf400", "config loan of {:#x} to {:#x} refused (not a player, or already his club)", p.addr(), destination);
        return;
    }
    if transfer_manager_date_before(p.addr() + staff::DATE_EXPIRES_CLUB, end) {
        covered!("cpx_4 contract extended");
        let contract: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_CONTRACT_MANAGER_GET_CONTRACT);
        transfer_manager_assign_date(p.addr() + staff::DATE_EXPIRES_CLUB, end); // cpx4: the date of the person until the end
        transfer_manager_assign_date(contract(read_usize(G_CONTRACT_MANAGER), p.addr()) + contract::CONTRACT_EXPIRES, end); // cpx4: the contract end until the loan end
    }
    let target = if b != 0 { b } else { club.addr() };
    exe::staff_contract_init_from_current_contract(l, p, target, (end) as u32, 0, 1, 1);
    transfer_manager_assign_date(l.addr() + contract::DATE_STARTED, start);
    covered!("cpx_4 loan from the settings");
    exe::contract_manager_sign_loan_contract(read_usize(G_CONTRACT_MANAGER), l); // cpx4: the loan contract
    exe::discipline_hold_bans_for_loan(read_usize(G_DISCIPLINE), p);
    exe::staff_set_squad_flags(p, 1);
    if p.squad_selected_for() == euro_registration::REGISTERED {
        p.set_squad_selected_for(euro_registration::REGISTERED_ON_LOAN);
    }
    if exe::squad_manager_club_uses_squad_numbers(read_usize(G_SQUAD_MANAGER), target, 0) != 0 {
        exe::squad_manager_allocate_squad_number(read_usize(G_SQUAD_MANAGER), target, (0) as usize);
    }
    if b != 0 && b != club.addr() {
        exe::contract_manager_move_to_reserves(read_usize(G_CONTRACT_MANAGER), p, b);
    }
    if exe::transfer_manager_player_needs_work_permit(this, p, club, 0) != 0 {
        covered!("cpx_4 work permit");
        let mut t = [0u8; 8];
        let r = exe::date_add_days(end, (t.as_mut_ptr()) as usize, 7);
        transfer_manager_assign_date(end, r);
        // the original pushes cx over the ecx that 0x417c10 zeroes: the clean year
        exe::transfer_manager_add_work_permit(this, p, club.nation().addr(), read_i16(start + cm_date::YEAR) as u16 as u32, 1, 1); // cpx4: the work permit
    }
}

// simplification: signs the loan, touches the squad and the permissions (cannot run twice): original only, with the
// plan by the same conditions (if it passes, the person leaves on loan; otherwise her loan stays as it was).

/// Person -> main contract computed inline as `post_contract_end_news` does (staff state index into the contract vector), stored in
/// G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn contract_inline_lookup(p: Staff) -> usize {
    let c = if p.is_null() || read_usize(p.addr()) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        0
    } else {
        let k = read_usize(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE))) as i32;
        if k < 0 {
            0
        } else {
            read_usize(read_usize(G_CONTRACT_MANAGER)).wrapping_add((k as usize).wrapping_mul(0x50))
        }
    };
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    c
}

/// Fills the local LLIST with clubs interested in the person (Shortlist_Manager `collect_interested_clubs`) and returns their ids.
pub(crate) unsafe fn interested_club_ids(p: Staff, l: Llist) -> Vec<usize> {
    exe::shortlist_manager_collect_interested_clubs(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), p, l, 1, 1, 0);
    l.set_cursor(l.head());
    let mut v = Vec::new();
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        v.push(read_usize(e + 4));
        e = exe::llist_get_next(l);
    }
    v
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Sends the 0xfab news of a club asking to delay a transfer by a week, to the interested human clubs. Ret 8; SEH frame
/// for the local news item: `TRANSFER_MANAGER::post_transfer_delay_request_news(o, reason)`, from the club that asks to
/// delay the transfer by a week. The human clubs that receive it (`exe::transfer_manager_collect_offer_news_recipients`
/// with 1, or 2 outside state 0x11 (`offer_status::REFUSED_BY_SELLING_SIDE`); up to 30); with none, nothing. News
/// 0xfab: the contract club (not type 5) or −1, the buyer, the person (the id and the three keys), the state, 0, 0,
/// slot `slot_index()` and the reason; to each recipient.
/// Original: `post_transfer_delay_request_news` (0x8dda90, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_transfer_delay_request_news(this: usize, o: usize, reason: u32) {
    let o = Offer(o);
    let p = Staff((staff_records_staff_by_id(o.target_staff_id())).addr());
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let of_contract = if c.is_null() || c.contract_type() & 0x3f == 5 { 0 } else { (friendly_club_by_id(c.club())).addr() };
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let mut list = [0usize; 0x1e];
    let n = exe::transfer_manager_collect_offer_news_recipients(this, o, (o.status() != offer_status::REFUSED_BY_SELLING_SIDE) as u32 + 1, list.as_mut_ptr(), 0x1e) as i8;
    if n == 0 {
        return;
    }
    covered!("cpx_4 postponement news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let nt = local.as_mut_ptr() as usize;
    exe::new_newsitem(nt, 0xfab, 0);
    exe::newsitem_set_slot(nt, 0, if of_contract != 0 { read_usize(of_contract) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(nt, 1, read_usize(buyer.addr()) as u32);
    exe::newsitem_set_slot(nt, 2, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(nt, 3, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 4, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 5, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(nt, 6, o.status() as i8 as u32);
    exe::newsitem_set_slot(nt, 7, 0);
    exe::newsitem_set_slot(nt, 8, 0);
    exe::newsitem_set_slot(nt, 9, o.slot_index() as u32);
    exe::newsitem_set_slot(nt, 10, reason as i16 as u32);
    for &d in list.iter().take(n.max(0) as usize) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), nt, d);
    }
}

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// TRANSFER_MANAGER::remove_exchange_player(person, offer, 0, 0): removes the person from other offers' exchange lists.
pub(crate) unsafe fn remove_from_other_exchanges(this: usize, person: usize, offer: Offer) {
    exe::transfer_manager_remove_exchange_player(this, person, offer, 0, 0);
}

/// TRANSFER_MANAGER::schedule_offer(offer, days, slices).
pub(crate) unsafe fn schedule_offer_with_slices(this: usize, offer: Offer, days: u32, slices: u32) {
    exe::transfer_manager_schedule_offer(this, offer, days, slices);
}

/// Offer status after `clube` approves: buyer moves 0xb->0xd and 0xc->0xe, the other side 0xb->0xc and 0xd->0xe; others
/// unchanged.
pub(crate) unsafe fn state_after_approval(offer: Offer, club: usize) -> u8 {
    let s = offer.status();
    if club != 0 && read_usize(club) == offer.buyer_club_id() {
        match s {
            0xb => 0xd,
            0xc => 0xe,
            _ => s,
        }
    } else {
        match s {
            0xb => 0xc,
            0xd => 0xe,
            _ => s,
        }
    }
}

/// Records one club's approval (states 0xb to 0xe); once both agree, schedules completion for today or, with the
/// deadline still ahead, books a future transfer. Ret 8; SEH frame for the local list:
/// `TRANSFER_MANAGER::confirm_offer_by_club(offer, club)`, from the offer passed to the clubs
/// (`advance_offer_to_club_approval`), the news and the screen: the club's approval changes the state
/// (`state_after_approval`); with both in agreement (0xe): without a deadline (`completion_timing()` & 0xf), the offer
/// is scheduled for today (`schedule_offer` with 0, 1); with a deadline, a completion date
/// (`transfer_manager_get_offer_completion_date`) still to come makes it a future transfer: a local LLIST it does not
/// use (`exe::new_llist`/`exe::drop_llist`), the player (`target_staff_id()`) and the exchange players (list
/// `exchange_players()`) leave the other offers (`remove_exchange_player`, and `collapse_offers_for_player` for the
/// exchange players), the offers held for the player are removed (`remove_held_offers`), the news
/// (`post_transfer_agreed_news`) and the future transfer (`add_future_transfer`) with the date; a date already reached:
/// scheduled for today.
/// Original: `confirm_offer_by_club` (0x8c3310, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn confirm_offer_by_club(this: usize, offer: usize, club: usize) {
    let offer = Offer(offer);
    let mut data = [0u32; 2];
    exe::date_date_54a110((&mut data) as *mut [u32; 2] as usize);
    let s = state_after_approval(offer, club);
    offer.set_status(s);
    if s != 0xe {
        return;
    }
    'future: {
        if offer.completion_timing() & 0xf == 0 {
            break 'future;
        }
        exe::transfer_manager_get_offer_completion_date(this, offer, (&mut data) as *mut [u32; 2] as usize);
        let today = core::ptr::read_unaligned(G_CURRENT_DATE as *const [u16; 4]);
        let d = [data[0] as u16, (data[0] >> 16) as u16];
        let before = today[1] < d[1] || (today[1] == d[1] && (today[0] as i16) < (d[0] as i16));
        if !before { // cpw2: the completion date still to come
            break 'future;
        }
        covered!("cpw_2 future transfer");
        let future: unsafe extern "thiscall" fn(usize, usize, *mut [u32; 2]) = core::mem::transmute(FN_TRANSFER_MANAGER_ADD_FUTURE_TRANSFER);
        let mut list = [0u8; 0xe];
        let l = list.as_mut_ptr() as usize;
        exe::new_llist(l);
        remove_from_other_exchanges(this, (staff_records_staff_by_id(offer.target_staff_id())).addr(), offer);
        if !offer.exchange_players().is_null() {
            transfer_manager_llist_rewind(offer.exchange_players());
            let mut x = list_next_item(offer.exchange_players().addr());
            while x != 0 {
                remove_from_other_exchanges(this, (staff_records_staff_by_id(read_usize(x))).addr(), offer);
                exe::transfer_manager_collapse_offers_for_player(this, staff_records_staff_by_id(read_usize(x)));
                x = list_next_item(offer.exchange_players().addr());
            }
        }
        exe::drop_llist(l);
        exe::contract_manager_remove_held_offers(read_usize(G_CONTRACT_MANAGER), offer.target_staff_id() as u32);
        exe::transfer_manager_post_transfer_agreed_news(this, offer, &mut data);
        future(this, offer.addr(), &mut data);
        return;
    }
    covered!("cpw_2 schedule completion");
    schedule_offer_with_slices(this, offer, 0, 1); // cpw2: the completion scheduled for today
}

/// Tries to complete an offer: rechecks buyer and seller; a refusal collapses or rejects the offer; with both agreeing,
/// completes the transfer or defers it to the end of the contract. Ret 8: `TRANSFER_MANAGER::try_complete_offer(offer,
/// in_deadline)`, from the scheduled offer (`process_due_offer`) and from the end of the window
/// (`hold_offers_at_window_close`). The seller is the club of the player's contract (`target_staff_id()`;
/// `exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`; type 5 does not count); the buyer
/// (`buyer_club_id()`) reconfirms (`check_offer_restrictions`, which gives the reason): outside the deadline with
/// reason 9, it does not count; a computer buyer with answer 1: the refusal (`club_rejects_offer`); answer 1 or 2: the
/// offer collapses (`collapse_offer` with the reason, 1). The same with the seller. Both in agreement: the player and
/// the exchange players leave the other offers (`detach_offer_players`), the offers held for the player are removed
/// (`remove_held_offers`), the news (`post_transfer_completed_news`); with confirmation (`pre_contract()`), a seller
/// and the contract-end deadline (`completion_timing()` & 0xf = 3), the future transfer at the end of the contract
/// (`add_future_transfer` with `contract::CONTRACT_EXPIRES` of the contract); otherwise the transfer is completed
/// (`finalise_transfer`).
/// Original: `try_complete_offer` (0x8c34e0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn try_complete_offer(this: usize, offer: usize, in_deadline: u32) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    let seller = if c != 0 && read_u8(c + contract::CONTRACT_TYPE) & 0x3f != 5 { friendly_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) };
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    // simplification: 0x8cfc90 writes only the low word of the reason; the original pushes the dword (the high word is leftover from
    // stack). The copy starts from zero, a value the game also produces.
    let mut reason: u32 = 0;
    let r = (exe::transfer_manager_check_offer_restrictions(this, offer, buyer, &mut reason, 0) as u32) as u8;
    if in_deadline == 0 || reason as u16 != 9 {
        if exe::human_manager_is_human_club(buyer, 0, (1) as u32, (0) as u32, 0) == 0 && r == 1 {
            return exe::transfer_manager_club_rejects_offer(this, offer, buyer, 0);
        }
        if r == 2 || r == 1 {
            return exe::transfer_manager_collapse_offer(this, offer, buyer, reason, 1);
        }
    }
    if !seller.is_null() {
        let r = (exe::transfer_manager_check_offer_restrictions(this, offer, seller, &mut reason, 0) as u32) as u8;
        if exe::human_manager_is_human_club(seller, 0, (1) as u32, (0) as u32, 0) == 0 && r == 1 {
            return exe::transfer_manager_club_rejects_offer(this, offer, seller, 0);
        }
        if r == 2 || r == 1 {
            return exe::transfer_manager_collapse_offer(this, offer, seller, reason, 1);
        }
    }
    exe::transfer_manager_detach_offer_players(this, offer);
    exe::contract_manager_remove_held_offers(read_usize(G_CONTRACT_MANAGER), offer.target_staff_id() as u32);
    exe::transfer_manager_post_transfer_completed_news(this, offer);
    if offer.pre_contract() != 0 && !seller.is_null() && offer.completion_timing() & 0xf == 3 {
        let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
        if c != 0 {
            covered!("cpw_2 future at contract end");
            return exe::transfer_manager_add_future_transfer(this, offer, (c + contract::CONTRACT_EXPIRES) as *mut [u32; 2]);
        }
    }
    covered!("cpw_2 complete now");
    exe::transfer_manager_finalise_transfer(this, offer); // cpw2: the transfer completes
}

// simplification: completes transfers, undoes offers and gives news (allocates, does not run twice): original only; the copy
// takes the branches and is proved by the career and the mutations.

/// By the person's flags (+0x86e): pays and removes the next-sale percentage (bit 8), first-team appearance money (bit
/// 2) and international appearance money (bit 4).
pub(crate) unsafe fn settle_old_clauses(this: TransferManagerFields, person: usize, remove: usize, offer: Offer) {
    let mark = |p: usize| read_u8(this.person_flags().wrapping_add(read_usize(p).wrapping_mul(8)));
    if mark(person) & 8 != 0 {
        covered!("cpw_2 percentage of the previous sale");
        exe::transfer_manager_pay_next_sale_percentage(this, person, offer);
        exe::transfer_manager_remove_next_sale_percentage(this, remove);
    }
    if mark(person) & 2 != 0 {
        covered!("cpw_2 previous appearance bonus");
        exe::transfer_manager_pay_appearance_money(this, person, -1, 2, (offer.addr()) as u32);
        exe::transfer_manager_remove_first_team_appearance_money(this, person);
    }
    if mark(person) & 4 != 0 {
        exe::transfer_manager_pay_appearance_money(this, person, -1, 5, (offer.addr()) as u32);
        exe::transfer_manager_remove_international_team_appearance_money(this, person);
    }
}

/// Pays and clears the old clauses (next-sale percentage, club and international appearance money) of the player and
/// the exchange players.
///
/// Ret 4: `TRANSFER_MANAGER::settle_previous_transfer_clauses(offer)`, from the completed transfer (`finalise_transfer`): the old
/// clauses of the player (+0xc) and of the exchange persons (list +4, cursor restarted; the original removes the
/// next-sale percentage of the offer's player, not that of the exchange person).
/// Original: `settle_previous_transfer_clauses` (0x8c91e0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn settle_previous_transfer_clauses(this: usize, offer: usize) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    settle_old_clauses(TransferManagerFields(this), p.addr(), p.addr(), offer);
    let l = offer.exchange_players();
    if l.is_null() {
        return;
    }
    transfer_manager_llist_rewind(l);
    let mut x = list_next_item(offer.exchange_players().addr());
    while x != 0 {
        settle_old_clauses(TransferManagerFields(this), (staff_records_staff_by_id(read_usize(x))).addr(), p.addr(), offer);
        x = list_next_item(offer.exchange_players().addr());
    }
}

/// Person -> main contract (get_contract), stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn transfer_manager_main_contract_stored(p: usize) -> Contract {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    Contract(c)
}

/// Rewinds a LLIST cursor (+0xa = head +2).
pub(crate) unsafe fn transfer_manager_llist_rewind(l: Llist) {
    l.set_cursor(l.head());
}

/// Writes the person's id and three keys (+0x33 of +4, +8, +0xc) into news slots k..k+3.
pub(crate) unsafe fn write_person_news_slots(n: usize, k: i8, p: Staff) {
    exe::newsitem_set_slot(n, k, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(n, k + 1, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, k + 2, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, k + 3, read_usize(p.common_name() + names::ID) as u32);
}

/// Advances the offer to club approval: once every player agrees, cancels the rival offers (rescheduled in 20 days),
/// waits for the work permit (18 to 24 days) or passes the offer to the buyer's and the seller's decision. Ret 4:
/// `TRANSFER_MANAGER::advance_offer_to_club_approval(offer)`: buyer = club `buyer_club_id()`; seller = the club of the
/// player's contract (`target_staff_id()`), none for a type 5 contract (`exe::contract_manager_get_contract` twice,
/// `G_CONTRACT_LOOKUP_RESULT`). Outside status 0xa (`offer_status::AWAITING_WORK_PERMIT`): only with `terms_state()` =
/// `terms_state::ACCEPTED` and all the exchange players (`exchange_players()`) with +4 = 2. The other offers for the
/// same player (list +0, indices into vector `[this]`; except `slot_index()`) fall: status 0xf
/// (`offer_status::COLLAPSED`), `offer::RESPONSE_ROUND` = 3, rescheduled in 0x14 days (`schedule_offer`), and the bid
/// marks (`clear_bid_markers_for_player` on the list manager `shortlist_manager()`) of the buyer and of the owner of
/// each exchange player are removed. Without flag `completion_timing()` & 0xf, with a work permit to request
/// (`transfer_manager_offer_needs_work_permit`) and `response_round()` = 0: the waiting news
/// (`exe::transfer_manager_post_work_permit_delay_news`), status 0xa (`offer_status::AWAITING_WORK_PERMIT`) and
/// rescheduled in 18 + random(7) days. Otherwise status 0xb (`offer_status::AWAITING_CLUB_CONFIRMATIONS`), the transfer
/// news (`post_transfer_finalised_news`) if one of the clubs is human, and the decision of the computer buyer
/// (`exe::human_manager_is_human_club`): with a restriction (`check_offer_restrictions`) it refuses
/// (`club_rejects_offer`, `response_round()` < 3) or withdraws (`withdraw_transfer_offer`, which can change the offer);
/// otherwise confirms (`confirm_offer_by_club`). Then the seller: with `offer::PRE_CONTRACT` or without a seller it
/// confirms directly; a computer seller refuses with a restriction or confirms.
/// Original: `advance_offer_to_club_approval` (0x8c2f50, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn advance_offer_to_club_approval(this: usize, offer: usize) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    // thiscall (ecx = this, the transfer manager; fixed on 31/10/2026: previously stdcall, this went with whatever ecx held and sometimes 0)
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let player = staff_records_staff_by_id(offer.target_staff_id());
    let mut seller = offer_contract_club(Contract((transfer_manager_main_contract_stored(player.addr())).addr()), true);
    let c = Contract((transfer_manager_main_contract_stored(player.addr())).addr());
    if !c.is_null() && c.contract_type() & 0x3f == 5 {
        seller = 0;
    }
    if offer.status() != offer_status::AWAITING_WORK_PERMIT {
        if offer.terms_state() != terms_state::ACCEPTED {
            return;
        }
        let swap = offer.exchange_players();
        if !swap.is_null() {
            transfer_manager_llist_rewind(swap);
            loop {
                let x = list_next_item(swap.addr());
                if x == 0 {
                    break;
                }
                if read_u8(x + 4) != 2 {
                    return;
                }
            }
        }
        let rivais = read_usize(offer.addr());
        if rivais != 0 {
            transfer_manager_llist_rewind(Llist(rivais));
            let mut x = list_next_item(rivais);
            while x != 0 {
                let other = Offer(read_usize(read_usize(this.addr()) + read_usize(x) * 4));
                if !other.is_null() && read_usize(x) != offer.slot_index() {
                    covered!("cpv_1 rival offers cancelled");
                    other.set_status(offer_status::COLLAPSED);
                    write_u8(read_usize(read_usize(this.addr()) + read_usize(x) * 4) + offer::RESPONSE_ROUND, 3);
                    exe::transfer_manager_schedule_offer(this, read_usize(read_usize(this.addr()) + read_usize(x) * 4), 0x14, 0); // cpv1: the rivals in 20 days
                    let o = read_usize(read_usize(this.addr()) + read_usize(x) * 4);
                    let p = staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID));
                    let owner = offer_contract_club(Contract((transfer_manager_main_contract_stored(p.addr())).addr()), false);
                    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID)), p);
                    let l = read_usize(o + offer::EXCHANGE_PLAYERS);
                    if l != 0 {
                        transfer_manager_llist_rewind(Llist(l));
                        loop {
                            let y = list_next_item(l);
                            if y == 0 {
                                break;
                            }
                            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), owner, staff_records_staff_by_id(read_usize(y)));
                        }
                    }
                }
                x = list_next_item(rivais);
            }
        }
        if offer.completion_timing() & 0xf == 0 && exe::transfer_manager_offer_needs_work_permit(this, offer) != 0 && offer.response_round() == 0 {
            exe::transfer_manager_post_work_permit_delay_news(this, offer);
            offer.set_status(offer_status::AWAITING_WORK_PERMIT);
            let r = exe::utils_random(7);
            covered!("cpv_1 work permit");
            // the original adds 0x12 only to the low byte of the random eax (0..6: above, zero)
            let days = (r as u32 & !0xff) | (r as u8).wrapping_add(0x12) as u32; // cpv1: the wait for the permit
            exe::transfer_manager_schedule_offer(this, offer, days, 0);
            return;
        }
    }
    offer.set_status(offer_status::AWAITING_CLUB_CONFIRMATIONS);
    if exe::news_club_has_human_manager(read_usize(G_NEWS), buyer) != 0 || (seller != 0 && exe::news_club_has_human_manager(read_usize(G_NEWS), seller) != 0) {
        exe::transfer_manager_post_transfer_finalised_news(this, offer);
    }
    let mut slot = offer.addr();
    // simplification: the original passes a short* to a meaningless local dword and pushes the whole dword; the callees read the
    // word. The copy starts at zero.
    let mut reason: u32 = 0;
    if exe::human_manager_is_human_club(buyer, 0, 1, 0, 0) == 0 {
        if (exe::transfer_manager_check_offer_restrictions(this, offer, buyer, &mut reason, 1) as u32) as u8 == 1 {
            if offer.response_round() < 3 {
                exe::transfer_manager_club_rejects_offer(this, offer, buyer, reason);
            } else {
                exe::transfer_manager_withdraw_transfer_offer(this, &mut slot, 0, reason);
            }
        } else {
            exe::transfer_manager_confirm_offer_by_club(this, offer, buyer);
        }
    }
    // reread from the slot, like the original ([esp+0x20], which 0x8bfcb0 may change)
    let o = slot;
    if read_u8(o + offer::PRE_CONTRACT) != 0 || seller == 0 {
        return exe::transfer_manager_confirm_offer_by_club(this, o, seller);
    }
    if exe::human_manager_is_human_club(seller, 0, 1, 0, 0) != 0 {
        return;
    }
    if (exe::transfer_manager_check_offer_restrictions(this, slot, seller, &mut reason, 1) as u32) as u8 == 1 {
        return exe::transfer_manager_club_rejects_offer(this, slot, seller, 0);
    }
    covered!("cpv_1 confirmed by the seller");
    exe::transfer_manager_confirm_offer_by_club(this, slot, seller); // cpv1: o vendedor confirma
}

/// Sends the 0xfa3 news of an accepted offer to the human clubs involved. Ret 4; SEH frame without a destructor:
/// `TRANSFER_MANAGER::post_offer_accepted_news(offer)`: the player's owner (`target_staff_id()`; contract
/// `exe::contract_manager_get_contract`, none for type 5), the recipients
/// (`exe::transfer_manager_collect_offer_news_recipients` with 0x2d, up to 30), news 0xfa3 (local): 0..3 the player, 4
/// = the owner's id (or −1), 5 = `buyer_club_id()` (buyer), 6 = `exchange_players()`, 7 = `slot_index()`, 8 =
/// `serial()`, 9 = `offer_type()`; delivered to each recipient (`send_to_club_manager`).
/// Original: `post_offer_accepted_news` (0x8d76d0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_offer_accepted_news(this: usize, offer: usize) {
    let offer = Offer(offer);
    covered!("cpv_1 offer accepted news");
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let owner = offer_contract_club(Contract((transfer_manager_main_contract_stored(p.addr())).addr()), true);
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0x2d, clubs.as_mut_ptr(), 0x1e) as i8;
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfa3, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, if owner != 0 { read_usize(owner) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(n, 5, offer.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 6, offer.exchange_players().addr() as u32);
    exe::newsitem_set_slot(n, 7, offer.slot_index() as u32);
    exe::newsitem_set_slot(n, 8, offer.serial() as u32);
    exe::newsitem_set_slot(n, 9, offer.offer_type() as i8 as i32 as u32);
    for &c in clubs.iter().take(if q > 0 { q as usize } else { 0 }) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, c);
    }
}

/// Sends the 0xfb5 news of a loan offer to the human clubs involved; without a contract, the error box. Ret 8; SEH
/// frame without a destructor: `TRANSFER_MANAGER::post_loan_offer_news(offer, terms)`: the recipients
/// (`exe::transfer_manager_collect_offer_news_recipients` with 0x2e, up to 30); with none, nothing. News 0xfb5 (local):
/// 0..3 the player (`target_staff_id()`), 4 = `buyer_club_id()`, 5 = the id of the contract club (none for type 5: the
/// original reads address 0), 6 = `slot_index()`, 7 = `serial()`, 8 = terms `wage()`, 9 = `status()`, 10 = terms
/// `contract_expires()` (signed word), 11 = terms `contract_expires_year()` (word); without a contract, the "Error" box
/// (0x5e4c) and nothing; otherwise 12 = contract `wage()` and the delivery to each one.
/// Original: `post_loan_offer_news` (0x8e1780, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_loan_offer_news(this: usize, offer: usize, terms: usize) {
    let offer = Offer(offer);
    let terms = Contract(terms);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0x2e, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    covered!("cpv_1 loan news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb5, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, offer.buyer_club_id() as u32);
    // simplification: without a club (type 5 contract) the original reads address 0 and crashes; the copy does the same.
    let club = offer_contract_club(Contract((transfer_manager_main_contract_stored(p.addr())).addr()), true);
    exe::newsitem_set_slot(n, 5, read_usize(club) as u32);
    exe::newsitem_set_slot(n, 6, offer.slot_index() as u32);
    exe::newsitem_set_slot(n, 7, offer.serial() as u32);
    exe::newsitem_set_slot(n, 8, (terms.wage() as usize) as u32);
    exe::newsitem_set_slot(n, 9, offer.status() as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 10, terms.contract_expires() as i32 as u32);
    exe::newsitem_set_slot(n, 11, (terms.contract_expires_year() as u16) as u32);
    let c = Contract((transfer_manager_main_contract_stored(p.addr())).addr());
    if c.is_null() {
        return show_error_at(0xa8d514, 0x5e4c);
    }
    exe::newsitem_set_slot(n, 12, (c.wage() as usize) as u32);
    for &d in clubs.iter().take(if q > 0 { q as usize } else { 0 }) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, d);
    }
}

// simplification: reschedules, cancels rivals, draws and decides for the clubs (the calls touch the offers and allocate): does not run
// twice. Original only; the copy carries the branches and is proven by the career and by the mutations.

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Stores the offer terms in a new negotiation (the array grows by 50; the next id) and schedules the offer in 2 days,
/// or in 14 with news for a human buyer. Ret 0xc; SEH frame only for the `new`s:
/// `TRANSFER_MANAGER::add_transfer_negotiation(offer, terms, mark)`: with `mark`, `player_aware` = 1 in both and the
/// player marked under offer (`mark_player_under_offer`, with list +0). Without a slot (`negotiation_index()` = −1):
/// the negotiation vector (`negotiations()`, capacity `negotiation_capacity()`, count `negotiation_count()`) grows by
/// 50 when full (`exe::crt_realloc` zeroing the new ones; `exe::crt_calloc` without a vector), the first empty slot
/// goes to `negotiation_index` and the offer to status 1 (`offer_status::ON_HOLD`) (with no empty slot: the "Error" box
/// 0x60f and nothing). The slot's old negotiation is destroyed (`exe::drop_transfer_offer`,
/// `exe::crt_operator_delete`), or the count goes up; a new one (0x41 bytes, `exe::crt_operator_new` and
/// `exe::new_transfer_offer`) receives the terms field by field (the date `offer::DUE_DATE` through
/// `exe::date_operator_3d`; of `offer::COMPLETION_TIMING` and `offer::OFFER_KIND` only the low 4 bits), `slot_index()`
/// of the offer and the next id (`next_serial()`); list `exchange_players()` of the terms is copied into a new one (0xe
/// bytes, `exe::new_llist`, `exe::llist_copy_from`). A human buyer (terms `buyer_club_id()`): the negotiation news
/// (`exe::transfer_manager_post_loan_negotiation_news` for a loan `offer_type()` = 1, otherwise
/// `exe::transfer_manager_post_offer_negotiation_news`) and the offer scheduled in 14 days; otherwise in 2
/// (`schedule_offer`).
/// Original: `add_transfer_negotiation` (0x8be9d0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn add_transfer_negotiation(this: usize, offer: usize, terms: usize, mark: u32) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let terms = Offer(terms);
    if mark != 0 {
        offer.set_player_aware(1);
        terms.set_player_aware(1);
        exe::shortlist_manager_mark_player_under_offer(this.shortlist_manager(), staff_records_staff_by_id(offer.target_staff_id()), friendly_club_by_id(offer.buyer_club_id()), read_usize(offer.addr()));
    }
    let mut k = offer.negotiation_index();
    if k == usize::MAX {
        if (this.negotiation_count() as usize) == this.negotiation_capacity() {
            let v = this.negotiations();
            let cap = this.negotiation_capacity().wrapping_add(0x32);
            this.set_negotiation_capacity(cap);
            if v != 0 {
                let nv = exe::crt_realloc(v, (cap * 4) as u32);
                this.set_negotiations(nv);
                core::ptr::write_bytes((nv + this.negotiation_capacity() * 4 - 0xc8) as *mut u32, 0, 0x32);
            } else {
                this.set_negotiations(exe::crt_calloc((cap) as u32, (4) as u32));
            }
        }
        let cap = this.negotiation_capacity() as i32;
        let v = this.negotiations();
        match (0..cap.max(0) as usize).find(|&j| read_usize(v + 4 * j) == 0) {
            Some(j) => k = j,
            None => return show_error_at(0xa8d514, 0x60f),
        }
        covered!("cpv_4 new slot");
        offer.set_negotiation_index(k);
        offer.set_status(offer_status::ON_HOLD); // cpv4: the offer under negotiation
    }
    let old = read_usize(this.negotiations() + k * 4);
    if old != 0 {
        exe::drop_transfer_offer(old);
        exe::crt_operator_delete(old);
    } else {
        this.set_negotiation_count(((this.negotiation_count() as usize).wrapping_add(1)) as i32);
    }
    let mut new = exe::crt_operator_new((0x41) as u32);
    new = if new != 0 { exe::new_transfer_offer(new) } else { 0 };
    write_usize(this.negotiations() + k * 4, new);
    let neg = read_usize(this.negotiations() + k * 4);
    write_usize(neg, read_usize(terms.addr()));
    write_usize(neg + offer::EXCHANGE_PLAYERS, terms.exchange_players().addr());
    write_usize(neg + offer::BUYER_CLUB_ID, terms.buyer_club_id());
    write_usize(neg + offer::TARGET_STAFF_ID, terms.target_staff_id());
    write_u8(neg + offer::TERMS_STATE, terms.terms_state());
    let b11 = terms.job_type();
    let mut temporary = [0u32; 2];
    write_u8(neg + offer::JOB_TYPE, b11);
    exe::date_operator_3d(neg + offer::DUE_DATE, temporary.as_mut_ptr() as usize, terms.addr() + offer::DUE_DATE);
    write_u8(neg + offer::DUE_SLICE, terms.due_slice());
    write_usize(neg + offer::FEE, terms.fee()); // cpv4: the price of the terms
    write_u8(neg + offer::OFFER_TYPE, terms.offer_type());
    write_usize(neg + offer::SLOT_INDEX, terms.slot_index());
    write_usize(neg + offer::SERIAL, terms.serial());
    write_usize(neg + offer::NEGOTIATION_INDEX, terms.negotiation_index());
    for o in 0x2c..0x30 {
        write_u8(neg + o, read_u8(terms.addr() + o));
    }
    write_u8(neg + offer::COMPLETION_TIMING, (read_u8(neg + offer::COMPLETION_TIMING) & 0xf0) | (terms.completion_timing() & 0xf));
    write_usize(neg + offer::OFFER_KIND, (read_usize(neg + offer::OFFER_KIND) & !0xf) | (terms.offer_kind() & 0xf));
    write_usize(neg + offer::APPEARANCE_FEE, terms.appearance_fee());
    write_u8(neg + offer::APPEARANCE_GAMES, terms.appearance_games());
    write_usize(neg + offer::INTERNATIONAL_FEE, terms.international_fee());
    write_u8(neg + offer::INTERNATIONAL_GAMES, terms.international_games());
    write_u8(neg + offer::SELL_ON_PERCENT, terms.sell_on_percent());
    write_u8(neg + offer::INSTALMENTS, terms.instalments());
    let neg = || read_usize(this.negotiations() + k * 4);
    write_usize(neg() + offer::SLOT_INDEX, offer.slot_index());
    write_usize(neg() + offer::SERIAL, this.next_serial());
    this.set_next_serial(this.next_serial().wrapping_add(1));
    if !terms.exchange_players().is_null() {
        let mut l = exe::crt_operator_new((0xe) as u32);
        l = if l != 0 { exe::new_llist(l) } else { 0 };
        write_usize(neg() + 4, l);
        exe::llist_copy_from(read_usize(neg() + 4), terms.exchange_players());
    }
    if exe::news_club_has_human_manager(read_usize(G_NEWS), friendly_club_by_id(terms.buyer_club_id())) != 0 {
        if offer.offer_type() == 1 {
            exe::transfer_manager_post_loan_negotiation_news(this, neg(), offer);
        } else {
            exe::transfer_manager_post_offer_negotiation_news(this, neg(), offer);
        }
        exe::transfer_manager_schedule_offer(this, offer, 0xe, 0);
    } else {
        covered!("cpv_4 negotiation scheduled");
        exe::transfer_manager_schedule_offer(this, offer, 2, 0); // cpv4: the offer in 2 days
    }
}

/// Sends the 0xfae news of the player refusing the move, with the reason and both clubs' managers. Ret 8; SEH frame
/// without a destructor: `TRANSFER_MANAGER::post_player_rejects_move_news(offer, reason)`: the player's owner
/// (`target_staff_id()`; contract `exe::contract_manager_get_contract`, none for type 5), the recipients
/// (`exe::transfer_manager_collect_offer_news_recipients` with 0x2f, up to 30), news 0xfae (local): 0..3 the player, 4
/// = the owner's id (or −1), 5 = `buyer_club_id()`, 6 = `offer_type()`, 7 = the reason, 8 = the owner's manager, 9 =
/// the buyer's manager (`buyer_club_id()` > −1); to each recipient.
/// Original: `post_player_rejects_move_news` (0x8d8310, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn post_player_rejects_move_news(this: usize, offer: usize, reason: u32) {
    let offer = Offer(offer);
    covered!("cpv_4 refuses to move");
    let p = Staff((staff_records_staff_by_id(offer.target_staff_id())).addr());
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let owner = Club(if !c.is_null() && c.contract_type() & 0x3f != 5 { (friendly_club_by_id(c.club())).addr() } else { 0 });
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0x2f, clubs.as_mut_ptr(), 0x1e) as i8;
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfae, 0);
    exe::newsitem_set_slot(n, 0, read_usize(p.addr()) as u32);
    exe::newsitem_set_slot(n, 1, read_usize(p.first_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 2, read_usize(p.second_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 3, read_usize(p.common_name() + names::ID) as u32);
    exe::newsitem_set_slot(n, 4, if !owner.is_null() { read_usize(owner.addr()) as u32 } else { u32::MAX });
    exe::newsitem_set_slot(n, 5, offer.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 6, offer.offer_type() as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 7, reason);
    if !owner.is_null() {
        let t = owner.manager().addr();
        if t != 0 {
            exe::newsitem_set_slot(n, 8, read_usize(t) as u32);
        }
    }
    let buyer = offer.buyer_club_id() as i32;
    if buyer > -1 {
        let t = read_usize((friendly_club_by_id(buyer as usize)).addr() + club::MANAGER);
        if t != 0 {
            exe::newsitem_set_slot(n, 9, read_usize(t) as u32);
        }
    }
    for &d in clubs.iter().take(if q > 0 { q as usize } else { 0 }) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, d);
    }
}

// simplification: allocates and frees negotiations and lists, schedules the offer and sends news: does not run twice. Original only;
// the copy carries the branches and is proven by the career and by the mutations.

// simplification: rolls random numbers and the news goes to the inboxes (allocates): original only; the copy takes the branch.

// simplification: the news item goes to the managers’ inboxes (allocates): original only; the copy takes the branch.

/// Initialises the work permits: marks 0x3fff/0x1fff by international caps; for a player needing a permit
/// (`player_needs_work_permit`), by the earliest year in the club's nation (career `build_career_history`): under 5
/// years, the permit (`add_work_permit`); otherwise the second nationality (`staff::SECOND_NATION`); sorts the permits.
/// Ret 0; SEH frame only for the local date: `TRANSFER_MANAGER::init_work_permits()`, from creating the game
/// (0x8bba30). For each person: with more than 13 caps for the national side (`staff::INT_APPS`), 0x3fff in word +3 of
/// the 8-byte record (`person_flags()` + i × 8); with more than 5, 0x1fff. A player (`staff::JOB_FOR_CLUB` = 0xb) at a
/// club (`staff::CLUB_JOB`) that needs a work permit (`player_needs_work_permit` without ignoring the given one): the
/// earliest year in the club's nation from the career (`build_career_history`, a group of 6 entries of 0x2b bytes per
/// season; stops at the first club of another nation), starting from the year of `staff::DATE_JOINED_CLUB_YEAR`. Fewer
/// than 5 years up to today's year (`G_CURRENT_DATE_YEAR`): the permit (`add_work_permit`, without sorting; before that
/// the original moves date `staff::DATE_JOINED_CLUB` forward 52 weeks at a time up to date `G_GAME_START_DATE`, without
/// using the result); otherwise the second nationality (`staff::SECOND_NATION`) becomes the club's nation. At the end
/// sorts the permits (qsort `exe::crt_qsort` with 0x8e55c0).
/// Original: `TRANSFER_MANAGER::init_work_permits` (0x8c6e60, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn init_work_permits(this: usize) {
    let this = TransferManagerFields(this);
    let mut d = [0u8; 8];
    exe::date_date_54a110(d.as_mut_ptr() as usize);
    let mut i = 0usize;
    let mut p = read_usize(G_STAFF_TABLE);
    while (i as i32) < read_usize(G_STAFF_COUNT) as i32 {
        let games = read_u8(p + staff::INT_APPS);
        let mark = (this.person_flags().wrapping_add(i.wrapping_mul(8)) + 3) as *mut u16;
        if games > 0xd {
            core::ptr::write_unaligned(mark, 0x3fff);
        } else if games > 5 {
            core::ptr::write_unaligned(mark, 0x1fff);
        }
        let club = read_usize(p + staff::CLUB_JOB);
        if club != 0 && read_u8(p + staff::JOB_FOR_CLUB) == 0xb && exe::transfer_manager_player_needs_work_permit(this, p, club, 0) != 0 {
            let mut year = read_u16(p + staff::DATE_JOINED_CLUB_YEAR);
            let mut count = 0i32;
            let t = exe::playerstats_build_career_history(read_usize(G_PLAYER_STATS), p, &mut count);
            let (mut k, mut e) = (0i32, t + 2);
            while k < count {
                let id = read_usize(e) as i32;
                if id >= 0 && id < read_usize(G_CLUB_COUNT) as i32 {
                    let c = Club(read_usize(G_CLUB_TABLE).wrapping_add((id as usize).wrapping_mul(club::SIZE)));
                    if c.nation().addr() != read_usize(read_usize(p + staff::CLUB_JOB) + club::NATION) {
                        break; // club from another nation
                    }
                    let a = read_u16(e - 2);
                    if a < year { // cps2: the oldest year
                        covered!("cps_2 oldest year");
                        year = a;
                    }
                }
                k += 6;
                e += 0x102;
            }
            if t != 0 {
                exe::crt_free(t);
            }
            if (read_u16(G_CURRENT_DATE_YEAR) as i32) - (year as i32) < 5 { // cps2: less than five years in the nation
                // date +0x3e advanced 52 weeks at a time up to date [0xdd6ec8] (the original does not use the result)
                let (mut t1, mut t2, mut t3) = ([0u8; 8], [0u8; 8], [0u8; 8]);
                let dp = d.as_mut_ptr() as usize;
                exe::date_operator_3d(dp, t1.as_mut_ptr() as usize, p + staff::DATE_JOINED_CLUB);
                loop {
                    let (ah, dh) = (read_u16(G_GAME_START_DATE_YEAR), read_u16(dp + cm_date::YEAR));
                    if !(ah > dh || (ah == dh && (read_u16(G_GAME_START_DATE) as i16) > (read_u16(dp) as i16))) {
                        break;
                    }
                    let r = exe::date_add_weeks(dp, (t2.as_mut_ptr() as usize) as *mut [u8; 8], (0x34) as u32);
                    exe::date_operator_3d(dp, t3.as_mut_ptr() as usize, r);
                }
                covered!("cps_2 permit by career");
                // simplification: the original pushes the year register with the high 16 bits of a pointer; 0x8c7070
                // writes only the low word
                exe::transfer_manager_add_work_permit(this, p, read_usize(read_usize(p + staff::CLUB_JOB) + club::NATION), year as u32, 1, 0);
            } else {
                covered!("cps_2 second nationality");
                write_usize(p + staff::SECOND_NATION, read_usize(read_usize(p + staff::CLUB_JOB) + club::NATION)); // cps2: a segunda nacionalidade
            }
        }
        i += 1;
        p += 0x6e;
    }
    exe::crt_qsort(this.work_permits(), this.work_permit_count() as u32, 0xe, 0x8e55c0);
}

/// Returns the clause count: type 4, international caps since the deal (`int_apps()` minus
/// `person_transfer_record::INTERNATIONAL_APPS_AT_DEAL` of the person record); otherwise club appearances
/// (`contract::CLUB_APPEARANCES` of the contract). Ret 8: `TRANSFER_MANAGER::get_clause_count(person, kind)`: in type
/// 4, the caps for the national side (`int_apps()`) minus those at the time of the deal
/// (`person_transfer_record::INTERNATIONAL_APPS_AT_DEAL` of the 8-byte record `person_flags()` + id × 8); otherwise the
/// club appearances (`contract::CLUB_APPEARANCES`) of the contract (`exe::contract_manager_get_contract`, requested
/// twice as in the original), or 0 without a contract.
/// Original: `TRANSFER_MANAGER::get_clause_count` (0x8c3e50, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_clause_count(this: usize, person: usize, kind: u32) -> u16 {
    let this = TransferManagerFields(this);
    let person = Staff(person);
    if kind as u8 == 4 {
        let r = this.person_flags().wrapping_add(read_usize(person.addr()).wrapping_mul(8));
        return (person.int_apps() as u16).wrapping_sub(read_u8(r + person_transfer_record::INTERNATIONAL_APPS_AT_DEAL) as u16);
    }
    if exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person) == 0 {
        return 0;
    }
    read_u16(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person) + contract::CLUB_APPEARANCES)
}

/// With the person's bit 2, searches the appearance money array `appearance_money()`; when not found, clears the bit.
/// Ret 4: `TRANSFER_MANAGER::find_first_team_appearance_money(person)`: with bit 2 of the 8-byte record
/// (`person_flags()` + id × 8), searches for the person's appearance bonus in vector `appearance_money()` (count
/// `appearance_money_count()`; binary search `exe::crt_bsearch` with 0x8b4e00, 13-byte records) and returns it; not
/// found, clears the bit (adds 0xfe to the byte) and returns 0.
/// Original: `TRANSFER_MANAGER::find_first_team_appearance_money` (0x8d0ea0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_first_team_appearance_money(this: usize, person: usize) -> usize {
    let this = TransferManagerFields(this);
    let id = read_usize(person);
    if read_u8(this.person_flags().wrapping_add(id.wrapping_mul(8))) & 2 == 0 {
        return 0;
    }
    let key = id as i32;
    let r = exe::crt_bsearch((&key) as *const i32 as usize, this.appearance_money(), (this.appearance_money_count()) as usize as u32, 0xd, 0x8b4e00);
    if r != 0 {
        return r;
    }
    let m = this.person_flags().wrapping_add(read_usize(person).wrapping_mul(8)) as *mut u8;
    *m = (*m).wrapping_add(0xfe);
    0
}

// simplification: grows the permissions array (0x8c7070) and writes to every person: original only; the copy takes the branches
// (runs once, when the game is created).

/// Processes the free transfer queue: for each queued player (`transfer_manager_fields::FREE_TRANSFER_QUEUE`), at a
/// human club the board may block it (`exe::manager_manager_check_board_blocks_release`); a random draw adds the
/// manager to the disliked staff (`exe::staff_add_disliked_staff`); the records (`add_free_release_records`), the
/// cancelled offers (`exe::transfer_manager_cancel_offers_for_released_player`) and the release with the compensation
/// (`free_transfer_staff`); clears the queue. Ret 0; SEH frame for the two local LLISTs
/// `exe::new_llist`/`exe::drop_llist`: `TRANSFER_MANAGER::process_free_transfer_queue()`, from the daily transfer
/// update (`transfer_manager_daily_update`). Goes through a copy of the queue header
/// (`transfer_manager_fields::FREE_TRANSFER_QUEUE`, 14 bytes, with the cursor at the start); for each item (+0 person
/// id, `free_transfer_entry::REASON` reason, `free_transfer_entry::COMPENSATION` compensation) with a contract
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`) and a club: at a human club
/// (`news_club_has_human_manager`) without a reason, the board may block it
/// (`exe::manager_manager_check_board_blocks_release`; blocking,
/// `exe::manager_manager_post_board_release_reaction_news` and the next one); otherwise the club joins the rejected
/// clubs (`staff_add_disliked_club`) and the manager (`manager()`) the disliked staff
/// (`exe::staff_add_disliked_staff`), and the board records it
/// (`exe::manager_manager_apply_release_confidence_penalty`). Without a reason, a random draw by `professionalism()`
/// against another of 20 (or liking the club, `exe::staff_favours_club`) puts the manager in the disliked staff. Then
/// the release records (`add_free_release_records`), the cancelled offers
/// (`exe::transfer_manager_cancel_offers_for_released_player`) and the release (`free_transfer_staff` with reason and
/// compensation). At the end the copy becomes the empty list, the queue is cleared (`exe::llist_clear`) and the two
/// locals are destroyed.
/// Original: `TRANSFER_MANAGER::process_free_transfer_queue` (0x8c18c0, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn process_free_transfer_queue(this: usize) {
    let this = TransferManagerFields(this);
    let (mut l1, mut l2) = ([0u8; 14], [0u8; 14]);
    let (a, b) = (l1.as_mut_ptr() as usize, l2.as_mut_ptr() as usize);
    exe::new_llist(a);
    exe::new_llist(b);
    let queue = this.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE;
    // the header copy: the first 10 bytes and the cursor (+0xa) at the start (+2)
    core::ptr::copy_nonoverlapping(queue as *const u8, a as *mut u8, 0xa);
    write_usize(a + llist::CURSOR, read_usize(a + llist::HEAD));
    let mut e = exe::llist_get_next(a);
    while e != 0 {
        let p = Staff(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(e).wrapping_mul(staff::SIZE)));
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        let club = Club(if !c.is_null() { read_usize(G_CLUB_TABLE).wrapping_add(c.club().wrapping_mul(club::SIZE)) } else { 0 });
        if !club.is_null() {
            let mut follow = true;
            if exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0 && read_u8(e + free_transfer_entry::REASON) == 0 {
                let r = exe::manager_manager_check_board_blocks_release(read_usize(G_MANAGER_MANAGER), p, club);
                if r as u16 != 0 {
                    exe::manager_manager_post_board_release_reaction_news(read_usize(G_MANAGER_MANAGER), p, club, r);
                    follow = false;
                } else {
                    if read_u8(e + free_transfer_entry::REASON) == 0 {
                        exe::staff_add_disliked_club(p, club, 0);
                        if club.manager().addr() != 0 {
                            exe::staff_add_disliked_staff(p, club.manager().addr(), 1);
                        }
                    }
                    exe::manager_manager_apply_release_confidence_penalty(read_usize(G_MANAGER_MANAGER), p, club);
                }
            }
            if follow {
                if read_u8(e + free_transfer_entry::REASON) == 0 {
                    let r = exe::utils_random((p.professionalism() as u8) as i8 as i32);
                    if r < exe::utils_random(0x14) || exe::staff_favours_club(p, club) != 0 { // cps3: the grudge random draw
                        covered!("cps_3 manager grudge");
                        exe::staff_add_disliked_staff(p, club.manager().addr(), 1);
                    }
                }
                covered!("cps_3 released");
                exe::staff_records_add_free_release_records(read_usize(G_STAFF_RECORDS), p); // cps3: the release records
                exe::transfer_manager_cancel_offers_for_released_player(this, p);
                let comp = read_usize(e + free_transfer_entry::COMPENSATION); // cps3: the compensation to the club
                if comp != 0 {
                    covered!("cps_3 compensation");
                }
                exe::transfer_manager_free_transfer_staff(this, p, club, (read_u8(e + free_transfer_entry::REASON) as i8 as i32) as u32, (comp) as i32, 0);
            }
        }
        e = exe::llist_get_next(a);
    }
    // the copy becomes the empty list (the 14 bytes), the queue is cleared and the two locals leave
    core::ptr::copy_nonoverlapping(b as *const u8, a as *mut u8, 14);
    exe::llist_clear(queue);
    exe::drop_llist(b);
    exe::drop_llist(a);
}

/// Finds the first day, from today up to a year later, with the club's nation window open
/// (`exe::transfer_rules_find_open_window`; without a rule, today); when none, the "Error" box. Ret 8; SEH frame only
/// for the local dates: `TRANSFER_MANAGER::find_next_window_open_date(club, out)`: the rule of the club's nation
/// (`nation()`) among the 28 at `transfer_manager_fields::TRANSFER_RULES` (`transfer_rules::NATION_ID`); from today
/// (`G_CURRENT_DATE`) up to a year later (`exe::date_add_days` with 365), the first day with the window open
/// (`exe::transfer_rules_find_open_window`; without a rule, today) goes into `out`; not found, the "Error" box 0x32c6.
/// The desired signing (0x85fc50) overwrites the date with today right afterwards.
/// Original: `TRANSFER_MANAGER::find_next_window_open_date` (0x8cf470, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn find_next_window_open_date(this: usize, club: usize, out: usize) {
    let this = TransferManagerFields(this);
    let club = Club(club);
    let (mut d, mut lim, mut t1, mut t2) = ([0u8; 8], [0u8; 8], [0u8; 8], [0u8; 8]);
    let (dp, lp, p1, p2) = (d.as_mut_ptr() as usize, lim.as_mut_ptr() as usize, t1.as_mut_ptr() as usize, t2.as_mut_ptr() as usize);
    exe::date_date_54a110(dp);
    exe::date_add_days(G_CURRENT_DATE, lp, 0x16d);
    let nation = club.nation().addr();
    let mut rule = 0usize;
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == nation {
            rule = r;
            break;
        }
    }
    exe::date_operator_3d(dp, p1, G_CURRENT_DATE);
    loop {
        let (la, da) = (read_u16(lp + cm_date::YEAR), read_u16(dp + cm_date::YEAR));
        if !(la > da || (la == da && (read_u16(lp) as i16) > (read_u16(dp) as i16))) {
            return show_error_at(0xa8d514, 0x32c6);
        }
        if rule == 0 || exe::transfer_rules_find_open_window(rule, dp, 0) != 0 {
            exe::date_operator_3d(out, p2, dp);
            return;
        }
        let r = exe::date_add_days(dp, p1, 1);
        exe::date_operator_3d(dp, p2, r);
    }
}

/// Returns the `loan_negotiations()` list item with the person and the club, or 0. Ret 8:
/// `TRANSFER_MANAGER::find_negotiated_loan_contract(person, club)`: in list `loan_negotiations()` (cursor +0xa goes
/// back to the start), the item with the person (+0) and the club (`loan_negotiation::CLUB_ID`) by their ids; without a
/// list or not found, 0.
/// Original: `TRANSFER_MANAGER::find_negotiated_loan_contract` (0x8c72d0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn find_negotiated_loan_contract(this: usize, person: usize, club: usize) -> usize {
    let this = TransferManagerFields(this);
    let l = Llist(this.loan_negotiations());
    if l.is_null() {
        return 0;
    }
    l.set_cursor(l.head());
    let mut e = exe::llist_get_next(this.loan_negotiations());
    while e != 0 {
        if read_usize(person) == read_usize(e) && read_usize(club) == read_usize(e + loan_negotiation::CLUB_ID) {
            return e;
        }
        e = exe::llist_get_next(this.loan_negotiations());
    }
    0
}

// simplification: rolls (0x90cfc0) and releases the players (0x8c1af0, 0x8df9b0), clearing the queue: original only; the copy
// carries the branches.

/// Offer value (+0x1b) x f, truncated with ftol.
pub(crate) unsafe fn offer_value_times(o: Offer, f: f64) -> usize {
    ftol(o.fee() as i32 as f64 * f) as usize
}

/// Person -> club of their contract (stored at 0xae1080), or 0.
pub(crate) unsafe fn current_contract_club(person: Staff) -> Club {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() {
        Club(0)
    } else {
        Club(read_usize(G_CLUB_TABLE).wrapping_add(c.club().wrapping_mul(club::SIZE)))
    }
}

/// Builds the clause offer option: with a much bigger bidding club and a high-potential player up to 30, a new offer
/// (`exe::new_transfer_offer`, `exe::transfer_offer_init_transfer_offer`) with a 20% sell-on (appeal 80), international
/// (70) or first-team (60) appearance money, and the fee × 0.8; none, frees the offer and 0. Thiscall with `this`
/// unused, ret 0x14; SEH frame for the `new`: `TRANSFER_MANAGER::build_clause_offer_option(club, player, out, apelo,
/// value)`, from the computer club's answer to a bid (`ai_respond_to_bid`). With the bidding club more than 3 above the
/// current club (`exe::contract_manager_get_contract`) in reputation (`reputation()`), a player sheet (`player()`) with
/// potential (`potential_ability()`) at least 25 above ability (`current_ability()`) and up to 30 years old (`age()`):
/// a new offer (`exe::crt_operator_new` of 0x41 bytes, `exe::new_transfer_offer`) in `*out`, initialised with the value
/// (`exe::transfer_offer_init_transfer_offer`), and appeal 50. Bidding club below 15 with the sheet's reputation
/// (`current_reputation()` / 500) more than 2 above: 20% of the next sale (`offer::SELL_ON_PERCENT`), the value × 0.8
/// and appeal 80. Otherwise, a player without caps (`int_apps()`) from a nation (`nation()`) above 5000
/// (`reputation()`): the national side appearance bonus (`offer::INTERNATIONAL_FEE`, value × 0.3, per 10 matches
/// `offer::INTERNATIONAL_GAMES`), the value × 0.8 and appeal 70. Otherwise, a sheet reputation more than 3 below the
/// club's: the team appearance bonus (`offer::APPEARANCE_FEE`, value × 0.3, per 20 matches `offer::APPEARANCE_GAMES`),
/// the value × 0.8 and appeal 60. None: the offer is destroyed (`exe::drop_transfer_offer`, `exe::crt_operator_delete`;
/// `*out` keeps the pointer, as in the original) and 0.
/// Original: `TRANSFER_MANAGER::build_clause_offer_option` (0x8c8fd0, transfer_manager.cpp, thiscall (this sem uso), ret 0x14).
pub(crate) unsafe extern "thiscall" fn build_clause_offer_option(_this: usize, club: usize, player: usize, out: *mut usize, apelo: *mut u8, value: u32) -> u32 {
    let player = Staff(player);
    let club = Club(club);
    let current = Club((current_contract_club(player)).addr());
    if ((club.reputation() as u16) as i16 as i32) - ((current.reputation() as u16) as i16 as i32) <= 3 {
        return 0;
    }
    let sheet = player.player();
    if sheet.is_null() || ((sheet.potential_ability() as u16) as i16 as i32) - ((sheet.current_ability() as u16) as i16 as i32) < 0x19 || (player.age() as u8) as i8 > 0x1e {
        return 0;
    }
    let m = exe::crt_operator_new(0x41);
    let o = if m != 0 { exe::new_transfer_offer(m) } else { 0 };
    *out = o;
    exe::transfer_offer_init_transfer_offer(o, player, club, (value) as i32);
    *apelo = 0x32;
    let rep = (club.reputation() as u16) as i16;
    // the record’s reputation (+0xb) / 500, with the sign (the original’s magic multiplication)
    let fama = || ((player.player().current_reputation() as u16) as i16 as i32) / 500;
    if rep < 0xf && fama() - (rep as i32) > 2 {
        covered!("cps_4 percentage of the sale");
        let o = *out;
        write_usize(o + offer::FEE, offer_value_times(Offer(o), 0.8)); // cps4: the percentage value
        write_u8(*out + offer::SELL_ON_PERCENT, 0x14);
        *apelo = 0x50;
        return 1;
    }
    let nation = player.nation();
    if !nation.is_null() && (nation.reputation() as u16) as i16 > 0x1388 && player.int_apps() == 0 {
        covered!("cps_4 national team bonus");
        let o = *out;
        write_usize(o + offer::INTERNATIONAL_FEE, offer_value_times(Offer(o), 0.3));
        write_u8(*out + offer::INTERNATIONAL_GAMES, 0xa);
        let o = *out;
        write_usize(o + offer::FEE, offer_value_times(Offer(o), 0.8)); // cps4: the bonus value in the national team
        *apelo = 0x46;
        return 1;
    }
    if fama() - (rep as i32) < -3 {
        covered!("cps_4 team bonus");
        let o = *out;
        write_usize(o + offer::APPEARANCE_FEE, offer_value_times(Offer(o), 0.3));
        write_u8(*out + offer::APPEARANCE_GAMES, 0x14);
        let o = *out;
        write_usize(o + offer::FEE, offer_value_times(Offer(o), 0.8)); // cps4: the bonus value in the team
        *apelo = 0x3c;
        return 1;
    }
    let o = *out;
    if o != 0 {
        exe::drop_transfer_offer(o);
        exe::crt_operator_delete(o);
    }
    0
}

/// Returns 0 when the rejection reason does not fit: hot prospect (0x2000) aged 24 or more, same division (0x1000),
/// rival (0x800) without a fixture or link; otherwise 1. Stdcall, ret 8:
/// `transfer_manager_is_rejection_reason_valid(reason, offer)`: 0 when the reason does not fit the offer (person
/// `target_staff_id()`, bidding club `buyer_club_id()`): 0x2000 (prospect) with 24 years or more (`age()`); 0x1000 with
/// the current club (`exe::contract_manager_get_contract`) and the bidding club in different divisions (`division()`);
/// 0x800 (rival) with both clubs, not both human (`exe::human_manager_is_human_club`), without a league fixture
/// (`comp_util_get_league_clash_type`) and neither being a partner (+0xb3/+0xb7/+0xbb) of the other. Otherwise 1.
/// Original: `transfer_manager_is_rejection_reason_valid` (0x8c5560, transfer_manager.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn transfer_manager_is_rejection_reason_valid(reason: u32, offer: usize) -> u32 {
    let offer = Offer(offer);
    let person = Staff(read_usize(G_STAFF_TABLE).wrapping_add(offer.target_staff_id().wrapping_mul(staff::SIZE)));
    let current = Club((current_contract_club(person)).addr());
    let play = Club(read_usize(G_CLUB_TABLE).wrapping_add(offer.buyer_club_id().wrapping_mul(club::SIZE)));
    let r = match reason as u16 {
        0x2000 => ((person.age() as u8) as i8) < 0x18,
        0x1000 => current.is_null() || current.division() == play.division(),
        0x800 => {
            if play.is_null() || current.is_null() {
                return 1;
            }
            if exe::human_manager_is_human_club(current, 0, 1, 0, 0) != 0 && exe::human_manager_is_human_club(play, 0, 1, 0, 0) != 0 {
                return 1;
            }
            exe::comp_util_get_league_clash_type(play, current) != 0
                || [0xb3, 0xb7, 0xbb].iter().any(|&k| read_usize(play.addr() + k) == current.addr())
                || [0xb3, 0xb7, 0xbb].iter().any(|&k| read_usize(current.addr() + k) == play.addr())
        }
        _ => true,
    };
    r as u32
}

/// Returns the rejection reason by the squad status of the current club contract: 1 → 0x200, 2 and 3 → 0x400, 5 →
/// 0x2000; otherwise 0. Stdcall, ret 4: `transfer_manager_get_squad_status_reason(offer)`: the refusal reason from the
/// squad status (`squad_status()` >> 4) of the contract of the person (`target_staff_id()`) with the current club
/// (`exe::contract_manager_get_contract_for_club`): 1 → 0x200, 2 and 3 → 0x400, 5 → 0x2000; otherwise 0.
/// Original: `transfer_manager_get_squad_status_reason` (0x8c54c0, transfer_manager.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn transfer_manager_get_squad_status_reason(offer: usize) -> u16 {
    let offer = Offer(offer);
    let person = read_usize(G_STAFF_TABLE).wrapping_add(offer.target_staff_id().wrapping_mul(staff::SIZE));
    let current = current_contract_club(Staff(person));
    let c = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, current));
    if c.is_null() {
        return 0;
    }
    match c.squad_status() >> 4 {
        1 => 0x200,
        2 | 3 => 0x400,
        5 => 0x2000,
        _ => 0,
    }
}

// simplification: allocates and frees the offer (0x944cf1, 0x944c94): original only; the copy takes the branches.

/// Fills the 42-byte restriction table with 0xff.
pub(crate) unsafe fn clear_restriction_table(t: *mut u8) {
    core::ptr::write_bytes(t, 0xff, 42);
}

/// Fills the 42-byte squad restrictions table with 0xff and, by the fixture's rules scope (`get_fixture_rules_scope`),
/// lets the nation or continent rule fill it (virtual `transfer_rules_vtable::FILL_SQUAD_RESTRICTIONS`); when asked,
/// keeps only the first limit (+5/+3, +2/+0 or +0x16/+0x17). Ret 0xc:
/// `TRANSFER_MANAGER::fill_squad_restrictions(fixture, t, so_main)`: fills the 42 bytes of `t` with 0xff. With a
/// fixture: the rules' scope (`get_fixture_rules_scope`); 0xff stops there. Outside type 4, the first of the 28 rules
/// at `transfer_manager_fields::TRANSFER_RULES` of the continent (`transfer_rules::CONTINENT_ID`, type 2) or of the
/// nation (`transfer_rules::NATION_ID`) with the same type (`transfer_rules::SCOPE`) fills the table (virtual
/// `transfer_rules_vtable::FILL_SQUAD_RESTRICTIONS` with the fixture and `t`). With `so_main`, only the first limit
/// that exists remains: +5 or +3 (written into +5), +2 or +0 (written into +2), or +0x16 with +0x17; the rest goes back
/// to 0xff.
/// Original: `TRANSFER_MANAGER::fill_squad_restrictions` (0x8cf6b0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn fill_squad_restrictions(this: usize, fixture: usize, t: *mut u8, so_main: u32) {
    let this = TransferManagerFields(this);
    clear_restriction_table(t);
    if fixture == 0 {
        return;
    }
    let (mut kind, mut nation, mut continente) = (0u8, 0usize, 0usize);
    exe::transfer_manager_get_fixture_rules_scope(this, fixture, &mut kind, &mut nation, &mut continente);
    if kind == 0xff {
        return;
    }
    if kind != 4 {
        for k in 0..0x1c {
            let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
            let home = if kind == 2 {
                read_usize(r + transfer_rules::CONTINENT_ID) == continente && read_u8(r + transfer_rules::SCOPE) == 2
            } else {
                read_usize(r + transfer_rules::NATION_ID) == nation && read_u8(r + transfer_rules::SCOPE) == kind
            };
            if home {
                let encher: unsafe extern "thiscall" fn(usize, usize, *mut u8) -> u32 = core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::FILL_SQUAD_RESTRICTIONS));
                encher(r, fixture, t);
                break;
            }
        }
    }
    if so_main == 0 {
        return;
    }
    if on(Opt::NoForeignLimits) {
        clear_restriction_table(t);
        return;
    }
    let v = if *t.add(5) != 0xff { *t.add(5) } else { *t.add(3) };
    if v != 0xff {
        covered!("cpr_1 non-EU limit");
        clear_restriction_table(t);
        *t.add(5) = v; // the non-EU player limit
        return;
    }
    let v = if *t.add(2) != 0xff { *t.add(2) } else { *t };
    if v != 0xff {
        clear_restriction_table(t);
        *t.add(2) = v;
        return;
    }
    let (idade, n) = (*t.add(0x16), *t.add(0x17));
    clear_restriction_table(t);
    if idade != 0xff {
        *t.add(0x16) = idade;
        *t.add(0x17) = n;
    }
}

/// Counts, over the matchday squad slots (given players or the tactics `exe::tactics_get_selected_player`), the non-EU,
/// foreign or over-age players of the fixture limit (`get_selection_limit`); when over, 1 and the message. Thiscall
/// through `this` in ecx, which the original passes straight to `get_selection_limit`; ret 0x18:
/// `transfer_manager_check_matchday_squad_limit(club, fixture, msg, players, _not_used, out)`: the fixture's limit
/// (`get_selection_limit` into 6 local bytes: +0 type, +1 age, +5 count); without a type, 0. The human side
/// (`home_club()`/`home_side_mark()` or `away_club()`/`away_side_mark()`) goes to `exe::tactics_get_selected_player`.
/// Over the (`squad_rules()` & 0xf) + 11 slots, the slot's person (`players[k]` or the tactic `G_TACTICS`
/// `exe::tactics_get_selected_player`) counts if foreign in the club's nation (`database_is_staff_foreign` with 1; type
/// 1, also outside the EU, `database_is_staff_eu_national`) or over the age (`.age()`, type 3): +2 (starters)
/// or +3 (the others) and +4 (all). The count goes into `out`; exceeding the limit, 1 and, with `msg`, the warning
/// (`FN_LANGLIB_SPRINTF`) by the type, the count and the limit.
/// Original: `transfer_manager_check_matchday_squad_limit` (0x8cf880, transfer_manager.cpp, thiscall (this em ecx), ret 0x18).
pub(crate) unsafe extern "thiscall" fn transfer_manager_check_matchday_squad_limit(this: usize, club: usize, fixture: usize, msg: usize, players: usize, _not_used: u32, out: usize) -> u32 {
    let fixture = Fixture(fixture);
    let club = Club(club);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let mut l = [0u8; 6];
    exe::transfer_manager_get_selection_limit(this, fixture, l.as_mut_ptr());
    let kind = l[0];
    if kind == 0 {
        return 0;
    }
    let human = ((club == fixture.home_club() && fixture.home_side_mark() == 0) || (club == fixture.away_club() && (fixture.away_side_mark() as u8) == 0)) as u32;
    if kind == 1 {
        covered!("cpr_1 count non-EU players");
    }
    let mut k: i8 = 0;
    while k < (((fixture.squad_rules() as u8) & 0xf).wrapping_add(0xb)) as i8 {
        let p = Staff(if players == 0 {
            // simplification: the original pushes the match pair with the low byte replaced by the slot (0x8968f0 reads the byte)
            exe::tactics_get_selected_player(read_usize(G_TACTICS), club, ((fixture.addr() & !0xff) | k as u8 as usize) as u32, (human) as i32)
        } else {
            read_usize(players + (k as isize * 4) as usize)
        });
        if !p.is_null() {
            let count = match kind {
                2 => exe::database_is_staff_foreign(p, club.nation().addr(), 1) != 0,
                1 => exe::database_is_staff_foreign(p, club.nation().addr(), 1) != 0 && exe::database_is_staff_eu_national(p, club.nation().addr()) == 0,
                3 => p.age() as i8 > l[1] as i8,
                _ => false,
            };
            if count {
                if k < 11 {
                    l[2] = l[2].wrapping_add(1);
                } else {
                    l[3] = l[3].wrapping_add(1);
                }
                l[4] = l[4].wrapping_add(1);
            }
        }
        k += 1;
    }
    if out != 0 {
        core::ptr::copy_nonoverlapping(l.as_ptr(), out as *mut u8, 6);
    }
    let (c, n) = (l[4] as i8, l[5] as i8);
    if !(1..=3).contains(&kind) || c <= n {
        return 0;
    }
    if msg == 0 {
        return 1;
    }
    if kind == 3 {
        if c > 1 {
            text(msg, 0xa8ee08, c as i32, l[1] as i8 as i32);
        } else {
            text(msg, 0xa8edbc, l[1] as i8 as i32);
        }
        let mut end = msg; // the end of the text (the original’s `repne scasb`)
        while read_u8(end) != 0 {
            end += 1;
        }
        if n > 1 {
            text(end, 0xa8ed8c, n as i32);
        } else if n == 1 {
            text(end, 0xa8ed70);
        } else {
            text(end, 0xa8ed48);
        }
        return 1;
    }
    // the type 1 texts (non-EU) and type 2 texts (foreigners)
    let f: [usize; 5] = if kind == 1 { [0xa8f208, 0xa8f19c, 0xa8f134, 0xa8f0cc, 0xa8f07c] } else { [0xa8effc, 0xa8ef90, 0xa8ef28, 0xa8eebc, 0xa8ee68] };
    if c > 1 {
        if n > 1 {
            text(msg, f[0], c as i32, n as i32);
        } else if n == 1 {
            text(msg, f[1], c as i32);
        } else {
            text(msg, f[2], c as i32);
        }
    } else if n == 1 {
        text(msg, f[3], c as i32);
    } else if n == 0 {
        text(msg, f[4]);
    }
    1
}

/// Returns 1 when the club's nation uses work permits (`actual_region()` = `world_region::UK_AND_IRELAND`), the player
/// is not EU and holds no granted permit (type 2 contract, 0x20 flag, search in the `work_permits()` array). Ret 0xc:
/// `TRANSFER_MANAGER::player_needs_work_permit(player, club, ignorar_a_dada)`: 0 without a club or without its nation
/// (`nation()`); null player: the "Error" box 0x1c23 and 0. Nation without flag `world_region::UK_AND_IRELAND`
/// (`actual_region()`) or an EU player (`database_is_staff_eu_national` with nation 0): 0. With `ignorar_a_dada`: 1.
/// Otherwise 0 only if the contract (`exe::contract_manager_get_contract`) is of type 2 (`contract_type()` & 0x3f), the
/// id fits in `G_STAFF_COUNT`, it has flag 0x20 (`person_flags()` + id × 8) and the permit is in vector
/// `work_permits()` (count `work_permit_count()`; binary search `exe::crt_bsearch` with 0x8e55c0); otherwise 1.
/// Original: `TRANSFER_MANAGER::player_needs_work_permit` (0x8c7560, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn player_needs_work_permit(this: usize, player: usize, club: usize, ignorar_a_dada: u32) -> u32 {
    let this = TransferManagerFields(this);
    let club = Club(club);
    if club.is_null() || club.nation().addr() == 0 {
        return 0;
    }
    if player == 0 {
        show_error_at(0xa8d514, 0x1c23);
        return 0;
    }
    if club.nation().actual_region() != world_region::UK_AND_IRELAND {
        return 0;
    }
    if exe::database_is_staff_eu_national(player, 0) != 0 {
        return 0;
    }
    if ignorar_a_dada != 0 {
        return 1;
    }
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
    if !c.is_null() && c.contract_type() & 0x3f == 2 {
        let id = read_usize(player) as i32;
        if id < read_usize(G_STAFF_COUNT) as i32 && read_u8(this.person_flags().wrapping_add((id as usize).wrapping_mul(8))) & 0x20 != 0 {
            if exe::crt_bsearch((&id) as *const i32 as usize, this.work_permits(), (this.work_permit_count()) as usize as u32, 0xe, 0x8e55c0) != 0 {
                covered!("cpr_1 permit found");
                return 0; // has the permission
            }
        }
    }
    1
}

/// Rewinds a LLIST and collects all node pointers (cursor left at the end).
pub(crate) unsafe fn llist_collect(l: Llist) -> Vec<usize> {
    l.set_cursor(l.head());
    let mut v = Vec::new();
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        v.push(e);
        e = exe::llist_get_next(l);
    }
    v
}

/// Body of TRANSFER_MANAGER::can_club_bid_for_player (`can_club_bid_for_player`) over a built local list: returns (reason, allowed).
pub(crate) unsafe fn can_club_bid_body(this: TransferManagerFields, player: Staff, club: Club, ignorar_abertas: u32, l: Llist) -> (u16, u32) {
    if must_stay_in_nation(player, club) {
        return (0x27, 0); // cannot leave the nation
    }
    let r = player_can_be_bid_for(this, player, ignorar_abertas, l);
    if r.1 == 0 { r } else { club_rules_allow_bid(player, club) }
}

/// The nation that keeps its players (the first rule of `can_club_bid_body`).
pub(crate) unsafe fn must_stay_in_nation(player: Staff, club: Club) -> bool {
    let nat = player.nation();
    if !nat.is_null() && read_usize(nat.addr()) == read_usize(KEY_NATION_SAUDI_ARABIA) {
        let cc = player.club_job();
        return (cc.is_null() || cc.nation() == nat) && !club.is_null() && club.nation() != nat;
    }
    false
}

/// The part of `can_club_bid_body` that is the same whatever club asks: agreements, exchanges, the free transfer queue, offers.
pub(crate) unsafe fn player_can_be_bid_for(this: TransferManagerFields, player: Staff, ignorar_abertas: u32, l: Llist) -> (u16, u32) {
    let mark = this.person_flags().wrapping_add(read_usize(player.addr()).wrapping_mul(8));
    if read_u8(mark) & 0x40 != 0 {
        if exe::contract_manager_find_agreed_contract_offer(read_usize(G_CONTRACT_MANAGER), read_usize(player.addr()) as i32) != 0 {
            covered!("cpr_2 contract agreed");
            return (0x21, 0); // contract agreed
        }
        let m = this.person_flags().wrapping_add(read_usize(player.addr()).wrapping_mul(8)) as *mut u8;
        *m &= 0xbf;
    }
    if ignorar_abertas == 0 && (exe::transfer_manager_get_exchange_offers_for_player(this, player, 0) != 0 || exe::transfer_manager_get_exchange_negotiations_for_player(this, player, 0) != 0) {
        return (7, 0);
    }
    // the free transfer queue (+0x92c)
    let queue = Llist(this.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    queue.set_cursor(queue.head());
    let mut e = exe::llist_get_next(queue);
    while e != 0 {
        if read_usize(player.addr()) == read_usize(e) {
            return (1, 0);
        }
        e = exe::llist_get_next(queue);
    }
    if exe::transfer_manager_is_player_under_offer(this, player, 0) != 0 {
        exe::transfer_manager_get_offers_for_player(this, player, l, 0);
        l.set_cursor(l.head());
        let mut e = exe::llist_get_next(l);
        while e != 0 {
            let k = read_usize(e) as i32;
            let slot = if k < this.offer_capacity() as i32 { read_usize(this.addr()).wrapping_add((k as usize).wrapping_mul(4)) } else { read_usize(this.addr()) };
            let o = Offer(read_usize(slot));
            let st = o.status();
            if (0xa..=0xe).contains(&st) {
                covered!("cpr_2 offer under negotiation");
                o.set_player_aware(1);
                return (0x12, 0); // already in negotiation
            }
            if st == 0x13 {
                covered!("cpr_2 future transfer");
                return (0x20, 0); // future transfer agreed
            }
            e = exe::llist_get_next(l);
        }
    }
    (0, 1)
}

/// The rules of the club that asks (the last part of `can_club_bid_body`).
pub(crate) unsafe fn club_rules_allow_bid(player: Staff, club: Club) -> (u16, u32) {
    if club.is_null() || player.is_null() || player.player().is_null() {
        return (0, 1);
    }
    if exe::database_is_basque_club(club) != 0 {
        let nation = read_usize(G_NATION_TABLE).wrapping_add(read_usize(KEY_NATION_PAYS_BASQUE).wrapping_mul(nation::SIZE));
        if exe::database_is_staff_foreign(player, nation, 1) != 0 {
            return (0x19, 0);
        }
        return (0, 1);
    }
    let n = club.nation().addr();
    if n != 0 && read_usize(n) == read_usize(KEY_NATION_TURKEY) {
        let c57 = club.division().addr();
        if c57 == 0 || read_usize(c57) != read_usize(KEY_CLUB_COMP_TURKISH_PREMIER_DIVISION) {
            if exe::database_is_staff_foreign(player, n, 1) != 0 {
                return (0x28, 0);
            }
            return (0, 1);
        }
    }
    let id = read_usize(club.addr());
    if id == read_usize(G_KEY_CLUB_REAL_SOCIEDAD_C_F) || id == read_usize(G_KEY_CLUB_REAL_SOCIEDAD_C_F_B) {
        let n1 = player.nation();
        if n1.is_null() || read_usize(n1.addr()) == read_usize(KEY_NATION_SPAIN) {
            let n2 = player.second_nation();
            if n2.is_null() || read_usize(n2.addr()) != read_usize(KEY_NATION_PAYS_BASQUE) {
                return (0x1a, 0);
            }
        }
    }
    (0, 1)
}

/// Tells whether the club can bid for the player. Cannot (0 and the reason): nation that keeps its players (0x27),
/// agreed contract (0x21), open exchanges (7), free queue (1), offer in negotiation (0x12, flag +0x2d) or future
/// transfer (0x20), the rules of the Basque club (0x19), of nation `KEY_NATION_TURKEY` (0x28) and of clubs
/// `G_KEY_CLUB_REAL_SOCIEDAD_C_F`/`G_KEY_CLUB_REAL_SOCIEDAD_C_F_B` (0x1a); otherwise 1. Ret 0x10; SEH frame for the
/// local LLIST `exe::new_llist`/`exe::drop_llist`: `TRANSFER_MANAGER::can_club_bid_for_player(player, club, reason,
/// ignorar_abertas)`: cannot (0 and the reason) if the player is from nation `KEY_NATION_SAUDI_ARABIA` without a club
/// or with a club of that nation and the club is from outside (0x27); with the agreed contract flag (0x40) and the
/// agreement (`agreed_contract_offer`) (0x21; without an agreement, the flag is removed); without `ignorar_abertas`,
/// with exchanges offering him (`get_exchange_offers_for_player`) or exchange negotiations
/// (`get_exchange_negotiations_for_player`) (7); in the free transfer queue
/// (`transfer_manager_fields::FREE_TRANSFER_QUEUE`) (1); under offer (`is_player_under_offer`), through the offers for
/// him (`get_offers_for_player`): one in negotiation (states 0xa to 0xe; flag +0x2d) (0x12) or a future transfer (0x13)
/// (0x20). By the club: Basque (`database_is_basque_club`) with a player foreign in nation `KEY_NATION_PAYS_BASQUE`
/// (0x19); of nation `KEY_NATION_TURKEY` outside `KEY_CLUB_COMP_TURKISH_PREMIER_DIVISION` (+0x57) with a foreign player
/// (0x28); clubs `G_KEY_CLUB_REAL_SOCIEDAD_C_F`/`G_KEY_CLUB_REAL_SOCIEDAD_C_F_B` with a player without nation
/// `KEY_NATION_PAYS_BASQUE` (0x1a). Otherwise it can (1, reason 0).
/// Original: `TRANSFER_MANAGER::can_club_bid_for_player` (0x8ce990, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn can_club_bid_for_player(this: usize, player: usize, club: usize, reason: *mut u16, ignorar_abertas: u32) -> u32 {
    let mut list = [0u8; 0x10];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    let (m, r) = can_club_bid_body(TransferManagerFields(this), Staff(player), Club(club), ignorar_abertas, Llist(l));
    if !reason.is_null() {
        *reason = m;
    }
    exe::drop_llist(l);
    r
}

/// Flags that the exchange player was sent terms; when none is flagged, the offer moves to state 8 (from 7) or 6. Ret
/// 8: `TRANSFER_MANAGER::note_terms_offered_to_exchange_player(k, person)`: `k` negative or beyond the count
/// (`offer_capacity()`): the "Error" box (0xdc3 or 0xdc8). In offer `k` (empty: nothing), through the list of exchange
/// players (`exchange_players()`), marks (`exchange_player::TERMS_STATE` of the item) that of `person`; no item marked:
/// the state (`status()`) becomes 8 (if it was 7, `offer_status::PRE_CONTRACT`) or 6.
/// Original: `TRANSFER_MANAGER::note_terms_offered_to_exchange_player` (0x8c2060, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn note_terms_offered_to_exchange_player(this: usize, k: i32, person: u32) {
    let this = TransferManagerFields(this);
    if k < 0 {
        show_error_at(0xa8d514, 0xdc3);
        return;
    }
    if k >= this.offer_capacity() as i32 {
        show_error_at(0xa8d514, 0xdc8);
        return;
    }
    let o = Offer(read_usize(read_usize(this.addr()).wrapping_add((k as usize).wrapping_mul(4))));
    if o.is_null() {
        return;
    }
    let l = o.exchange_players();
    l.set_cursor(l.head());
    let mut nenhum = true;
    let mut e = exe::llist_get_next(o.exchange_players());
    while e != 0 {
        if read_usize(e) as u32 == person {
            write_u8(e + exchange_player::TERMS_STATE, 1); // termos mandados
        }
        if read_u8(e + exchange_player::TERMS_STATE) != 0 {
            nenhum = false;
        }
        e = exe::llist_get_next(o.exchange_players());
    }
    if nenhum {
        o.set_status(if o.status() == offer_status::PRE_CONTRACT { 8 } else { 6 });
    }
}

/// Counts the free transfer queue persons of the club or of its partner club (`exe::club_get_linked_b_team`). Ret 4:
/// `TRANSFER_MANAGER::count_club_free_transfer_queue(club)`: null club: the "Error" box 0xc04 and 0. Otherwise counts
/// the persons of the free transfer queue (`transfer_manager_fields::FREE_TRANSFER_QUEUE`; the cursor goes back to the
/// start) with the contract club (`staff::CLUB_JOB`) equal to the club or to its partner (`exe::club_get_linked_b_team`
/// with 0 and 1), non-null.
/// Original: `TRANSFER_MANAGER::count_club_free_transfer_queue` (0x8c1780, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn count_club_free_transfer_queue(this: usize, club: usize) -> u8 {
    let this = TransferManagerFields(this);
    if club == 0 {
        show_error_at(0xa8d514, 0xc04);
        return 0;
    }
    let partner: unsafe extern "C" fn(usize, usize, u32) -> usize = core::mem::transmute(FN_CLUB_GET_LINKED_B_TEAM);
    let p = partner(club, 0, 1);
    this.set_free_transfer_queue_cursor(this.free_transfer_queue_head());
    let mut n = 0u8;
    let mut e = exe::llist_get_next(this.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    while e != 0 {
        let c = read_usize(read_usize(G_STAFF_TABLE).wrapping_add(read_usize(e).wrapping_mul(staff::SIZE)) + staff::CLUB_JOB);
        if c == club || (c == p && p != 0) {
            n = n.wrapping_add(1);
        }
        e = exe::llist_get_next(this.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    }
    n
}

/// Pointer to the flags byte of person id in the 8-byte records at [this+0x86e].
pub(crate) unsafe fn staff_flags_byte(this: TransferManagerFields, id: usize) -> *mut u8 {
    this.person_flags().wrapping_add(id.wrapping_mul(8)) as *mut u8
}

/// In a list of offer indices (rewound), index of the first offer with status 0x13 (future transfer), or None.
pub(crate) unsafe fn find_future_offer_in_list(this: TransferManagerFields, l: Llist) -> Option<usize> {
    l.set_cursor(l.head());
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        if read_u8(read_usize(read_usize(this.addr()).wrapping_add(read_usize(e).wrapping_mul(4))) + offer::STATUS) == 0x13 {
            return Some(read_usize(e));
        }
        e = exe::llist_get_next(l);
    }
    None
}

/// Body of TRANSFER_MANAGER::get_future_transfer (`get_future_transfer`) over a built local list: finds the future-transfer offer,
/// writes its record to `saida`, clears flag 0x10 if none.
pub(crate) unsafe fn get_future_transfer_body(this: TransferManagerFields, player: usize, out: *mut usize, l: usize) -> u32 {
    if *staff_flags_byte(this, read_usize(player)) & 0x10 == 0 {
        return 0;
    }
    let mut k = None;
    if exe::transfer_manager_get_offers_for_player(this, player, l, 0) != 0 {
        k = find_future_offer_in_list(this, Llist(l)).filter(|&i| i != usize::MAX);
    }
    if k.is_none() {
        exe::llist_clear(l);
        if exe::transfer_manager_get_exchange_offers_for_player(this, player, l) != 0 {
            k = find_future_offer_in_list(this, Llist(l)).filter(|&i| i != usize::MAX);
        }
    }
    let Some(k) = k else {
        // simplification: the flag is reread by the original after the calls; the vector [this+0x86e] does not change between them
        *staff_flags_byte(this, read_usize(player)) &= 0xef; // no future transfer: the flag goes away
        return 0;
    };
    covered!("cpr_3 future found");
    if !out.is_null() {
        let n = this.future_transfer_count() as i32;
        for i in 0..n.max(0) as usize {
            let r = this.future_transfers().wrapping_add(i * 0xc);
            if read_usize(r + future_transfer::OFFER_SLOT) == k {
                *out = r;
                break;
            }
        }
    }
    1 // the future transfer exists
}

/// With the 0x10 flag, searches the offers for the player (`get_offers_for_player`) and the exchanges offering him
/// (`get_exchange_offers_for_player`) for a state 0x13 one; found, the `future_transfers()` array entry and 1;
/// otherwise clears the flag and 0. Ret 8; SEH frame for the local LLIST `exe::new_llist`/`exe::drop_llist`:
/// `TRANSFER_MANAGER::get_future_transfer(player, out)`: without flag 0x10 (`person_flags()` + id × 8), 0. Through the
/// offers for the player (`get_offers_for_player`) and, not found, through the exchanges offering him
/// (`get_exchange_offers_for_player`, with the list emptied by `exe::llist_clear`), the first in state 0x13 with an
/// index ≠ −1; with `out`, the 12-byte record of vector `future_transfers()` (count +0x928) with the offer at +8; 1.
/// None: clears flag 0x10 and 0.
/// Original: `TRANSFER_MANAGER::get_future_transfer` (0x8cca10, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_future_transfer(this: usize, player: usize, out: *mut usize) -> u32 {
    let mut list = [0u8; 0x10];
    let l = list.as_mut_ptr() as usize;
    exe::new_llist(l);
    let r = get_future_transfer_body(TransferManagerFields(this), player, out, l);
    exe::drop_llist(l);
    r
}

/// Clears the 0x10 flag of the player and the exchange players and removes the offer's entry from the
/// `future_transfers()` array (the next ones move down, `future_transfer_assign`). Ret 4:
/// `TRANSFER_MANAGER::remove_future_transfer(offer)`: clears flag 0x10 of the player (`target_staff_id()`) and of the
/// exchange players (list `exchange_players()`, the cursor goes back to the start); in vector `future_transfers()`
/// (count `future_transfer_count()`), the first record with the offer (`slot_index()` of the offer, +8 of the record)
/// is removed: the following ones move down one (`future_transfer_assign`) and the count drops by 1.
/// Original: `TRANSFER_MANAGER::remove_future_transfer` (0x8cbf70, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_future_transfer(this: usize, offer: usize) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    *staff_flags_byte(this, offer.target_staff_id()) &= 0xef;
    let l = offer.exchange_players();
    if !l.is_null() {
        l.set_cursor(l.head());
        let mut e = exe::llist_get_next(offer.exchange_players());
        while e != 0 {
            *staff_flags_byte(this, read_usize(e)) &= 0xef;
            e = exe::llist_get_next(offer.exchange_players());
        }
    }
    let n = this.future_transfer_count() as i32;
    let target = offer.slot_index();
    for i in 0..n.max(0) {
        if read_usize(this.future_transfers().wrapping_add(i as usize * 0xc) + 8) == target {
            covered!("cpr_3 remove future");
            let mut j = i;
            while j < this.future_transfer_count() as i32 - 1 {
                let r = this.future_transfers().wrapping_add(j as usize * 0xc);
                exe::future_transfer_assign(r, r + 0xc);
                j += 1;
            }
            this.set_future_transfer_count(this.future_transfer_count().wrapping_sub(1));
            return;
        }
    }
}

/// Adds (date, offer) to the `future_transfers()` array and sorts it; the offer moves to state 0x13; suspends the
/// shortlists for the player and the exchange players (`suspend_clubs_shortlisting_player`) and sets their 0x10 flag; a
/// flagged contract keeps the offer. Ret 8: `TRANSFER_MANAGER::add_future_transfer(offer, data)`: appends to vector
/// `future_transfers()` (capacity +0x924, count `future_transfer_count()`; full, grows by 10 at a time, out of memory:
/// box 0x27c3 and nothing) the 12-byte record with `data` (`exe::date_operator_3d`) and the offer (`slot_index()` at
/// +8) and sorts it (qsort `exe::crt_qsort` with `compare_call_up_records_by_date`). The offer gets `player_aware` = 1
/// and state 0x13 (`offer_status::FUTURE_TRANSFER`). Suspends the clubs targeting the player
/// (`suspend_clubs_shortlisting_player` of `shortlist_manager()`, with 0) and sets his flag 0x10; with a contract
/// (`exe::contract_manager_get_contract`) flagged at `leaving_on_bosman()`, the offer goes to `transfer_arranged_for`
/// of the contract. The same (suspend and flag) for each exchange player (list `exchange_players()`).
/// Original: `TRANSFER_MANAGER::add_future_transfer` (0x8cb9a0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn add_future_transfer(this: usize, offer: usize, data: usize) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    covered!("cpr_3 add future");
    if !grow_record_vector(this, 0x920, 4, 10, 0xc, 0x27c3, 0xa8ec74) {
        return;
    }
    let mut temp = [0u16; 4];
    exe::date_operator_3d(this.future_transfers().wrapping_add(this.future_transfer_count().wrapping_mul(0xc)), (&mut temp) as *mut [u16; 4] as usize, data);
    write_usize(this.future_transfers().wrapping_add(this.future_transfer_count().wrapping_mul(0xc)) + 8, offer.slot_index());
    let n = this.future_transfer_count().wrapping_add(1);
    this.set_future_transfer_count(n);
    exe::crt_qsort(this.future_transfers(), n as u32, 0xc, 0x778e90);
    offer.set_player_aware(1);
    offer.set_status(offer_status::FUTURE_TRANSFER); // future transfer
    exe::shortlist_manager_suspend_clubs_shortlisting_player(this.shortlist_manager(), staff_records_staff_by_id(offer.target_staff_id()), 0);
    *staff_flags_byte(this, offer.target_staff_id()) |= 0x10; // the future transfer mark
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id())));
    if !c.is_null() && c.leaving_on_bosman() != 0 {
        c.set_transfer_arranged_for(offer.slot_index());
    }
    let l = offer.exchange_players();
    if !l.is_null() {
        l.set_cursor(l.head());
        let mut e = exe::llist_get_next(offer.exchange_players());
        while e != 0 {
            exe::shortlist_manager_suspend_clubs_shortlisting_player(this.shortlist_manager(), staff_records_staff_by_id(read_usize(e)), 0);
            *staff_flags_byte(this, read_usize(e)) |= 0x10;
            e = exe::llist_get_next(offer.exchange_players());
        }
    }
}

/// Counts (and lists the indices of) the open offers for players contracted to the club, except states 2, 3, 4, 0x10,
/// 0x14, collapsed ones and loans. Ret 8: `TRANSFER_MANAGER::get_open_offers_for_club_players(club, list)`: over the
/// offers (vector `[this]`, count `offer_capacity()`), excluding the empty ones, those in state 2, 3, 4, 0x10 and 0x14
/// and those in state 0xf with `response_round()` ≥ 3: is the contract of the player (`target_staff_id()`;
/// `exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`), when it is not a loan
/// (`contract_type()` & 0x3f ≠ 5), with `club`? Counts and, with `list`, appends the index (4 bytes,
/// `exe::llist_add_tail`). Returns the count.
/// Original: `TRANSFER_MANAGER::get_open_offers_for_club_players` (0x8c6100, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_open_offers_for_club_players(this: usize, club: usize, list: usize) -> u32 {
    let this = TransferManagerFields(this);
    let mut n = 0u32;
    let mut i: i32 = 0;
    let (mut desfeita, mut emprestado) = (false, false); // the counters, once per call
    while i < this.offer_capacity() as i32 {
        let o = Offer(read_usize(read_usize(this.addr()).wrapping_add((i as usize).wrapping_mul(4))));
        if !o.is_null() {
            let count = match o.status() {
                2 | 3 | 4 | 0x10 | 0x14 => false,
                0xf => {
                    desfeita |= o.response_round() >= 3;
                    o.response_round() < 3 // undone (+0x2e = 3) does not count
                }
                _ => true,
            };
            if count {
                let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(o.target_staff_id())));
                write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
                emprestado |= !c.is_null() && c.contract_type() & 0x3f == 5 && friendly_club_by_id(c.club()) == Club(club);
                let owner = if !c.is_null() && c.contract_type() & 0x3f != 5 { friendly_club_by_id(c.club()) } else { Club(0) }; // the loan does not count
                if owner == Club(club) {
                    if list != 0 {
                        (exe::llist_add_tail(list, (&i) as *const i32 as usize, 4) as u32);
                    }
                    n += 1;
                }
            }
        }
        i += 1;
    }
    if desfeita {
        covered!("cpr_4 offer undone");
    }
    if emprestado {
        covered!("cpr_4 loaned player");
    }
    n
}

/// Collapses the offers for a player: each offer for the player loses its future transfer (`remove_future_transfer`),
/// is collapsed (0xf, `response_round` = 3), clears the buyer's and seller's bid markers
/// (`clear_bid_markers_for_player`) and is scheduled (`schedule_offer`, 10 days). Ret 4; SEH frame for the local LLIST
/// `exe::new_llist`/`exe::drop_llist`: `TRANSFER_MANAGER::collapse_offers_for_player(person)`: with offers for the
/// person (byte +1 of the 8-byte record in `person_flags()`), through the offers for her (`get_offers_for_player` into
/// the local list): one that is a future transfer (0x13) loses the future transfer (`remove_future_transfer`); all go
/// to state 0xf (`offer_status::COLLAPSED`) with `response_round` = 3; the seller is the club of the offer player's
/// contract (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`); the buyer's
/// (`buyer_club_id()`) bids for the player and the seller's for the exchange players (list `exchange_players()`) are
/// removed (`clear_bid_markers_for_player` of `shortlist_manager()`) and the offer is scheduled (`schedule_offer` with
/// 10 days).
/// Original: `TRANSFER_MANAGER::collapse_offers_for_player` (0x8c47d0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn collapse_offers_for_player(this: usize, person: usize) {
    let this = TransferManagerFields(this);
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    if read_u8(this.person_flags().wrapping_add(read_usize(person).wrapping_mul(8)) + 1) != 0 {
        exe::transfer_manager_get_offers_for_player(this, person, l, 0);
        l.set_cursor(l.head());
        let mut e = exe::llist_get_next(l);
        while e != 0 {
            covered!("cpr_4 undo offer");
            let o = Offer(read_usize(read_usize(this.addr()).wrapping_add(read_usize(e).wrapping_mul(4))));
            if o.status() == offer_status::FUTURE_TRANSFER {
                exe::transfer_manager_remove_future_transfer(this, o);
            }
            o.set_status(offer_status::COLLAPSED); // desfeita
            o.set_response_round(3);
            let player = staff_records_staff_by_id(o.target_staff_id());
            let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
            write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
            let seller = if !c.is_null() { friendly_club_by_id(c.club()) } else { Club(0) };
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), friendly_club_by_id(o.buyer_club_id()), player);
            let t = o.exchange_players();
            if !t.is_null() {
                t.set_cursor(t.head());
                let mut x = exe::llist_get_next(o.exchange_players());
                while x != 0 {
                    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), seller, staff_records_staff_by_id(read_usize(x)));
                    x = exe::llist_get_next(o.exchange_players());
                }
            }
            exe::transfer_manager_schedule_offer(this, o, 0xa, 0); // the offer comes back in 10 days
            e = exe::llist_get_next(l);
        }
    }
    exe::drop_llist(l);
}

/// Appends the 13-byte next-sale percentage to the `next_sale_percentages()` array (growing by 50) and sorts it
/// (0x8e54d0). Ret 4: `TRANSFER_MANAGER::add_next_sale_percentage(record)`: appends the next-sale percentage (13 bytes
/// copied from `record`) to vector `next_sale_percentages()` (capacity +0x884, count `next_sale_percentage_count()`);
/// full, grows by 50 at a time (out of memory: box 0x2553 and nothing). Sorts it (qsort `exe::crt_qsort` with 0x8e54d0,
/// the order of search `pay_next_sale_percentage`).
/// Original: `TRANSFER_MANAGER::add_next_sale_percentage` (0x8caaf0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_next_sale_percentage(this: usize, record: usize) {
    let this = TransferManagerFields(this);
    covered!("cpr_4 percentage of the next sale");
    if !grow_record_vector(this, 0x880, 4, 50, 0xd, 0x2553, 0xa8eb50) {
        return;
    }
    let n = this.next_sale_percentage_count();
    core::ptr::copy_nonoverlapping(record as *const u8, this.next_sale_percentages().wrapping_add(n.wrapping_mul(0xd)) as *mut u8, 0xd);
    this.set_next_sale_percentage_count(n.wrapping_add(1)); // mais um percentual
    exe::crt_qsort(this.next_sale_percentages(), this.next_sale_percentage_count() as u32, 0xd, 0x8e54d0);
}

/// O dia de hoje: Data de 8 bytes em 0xae2c90 (+0 dia do ano i16, +2 ano u16, +4 bissexto).
pub(crate) const TODAY: usize = G_CURRENT_DATE;

/// The statics of the date operations (`exe::date_add_days`, 0x54c8e0, `exe::date_add_weeks`, `exe::date_days_since`: value and guard), for the comparers.
pub(crate) const TRANSFER_MANAGER_DATE_STATICS: [(usize, usize); 8] = [(G_ADD_DAYS_RESULT_DATE, 8), (0xae2469, 1), (G_SUB_DAYS_RESULT_DATE, 8), (0xae249e, 1), (G_ADD_WEEKS_RESULT_DATE, 8), (0xae2430, 1), (G_DAYS_SINCE_SCRATCH_DATE, 8), (0xae2418, 1)];

/// Date `a` before `b` (unsigned year +2, then signed day +0), on 8-byte date values.
pub(crate) unsafe fn date_pair_before(a: *const [u32; 2], b: *const [u32; 2]) -> bool {
    let read = |p: *const [u32; 2]| (core::ptr::read_unaligned(p as *const i16), core::ptr::read_unaligned((p as usize + 2) as *const u16));
    let ((da, aa), (db, ab)) = (read(a), read(b));
    aa < ab || (aa == ab && da < db)
}

/// Offer -> club of the target's (+0xc) contract unless type 5, contract stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn offer_seller_club(offer: Offer) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id())));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if !c.is_null() && c.contract_type() & 0x3f != 5 {
        (friendly_club_by_id(c.club())).addr()
    } else {
        0
    }
}

/// Calls TRANSFER_RULES::can_make_offer (vtable +0xc)(offer, club, date, reason): 1 allows, 0 with reason.
pub(crate) unsafe fn rules_can_make_offer(rule: usize, offer: Offer, club: Club, data: *const [u32; 2], reason: *mut u32) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, usize, usize, *const [u32; 2], *mut u32) -> u32 = core::mem::transmute(read_usize(read_usize(rule) + transfer_rules_vtable::CAN_MAKE_OFFER));
    f(rule, offer.addr(), club.addr(), data, reason)
}

/// Reasons that do not hold the date back: 0x14, 0x15, 0x1f, 0x11.
pub(crate) fn reason_ignores_date(m: u32) -> bool {
    matches!(m as u16, 0x14 | 0x15 | 0x1f | 0x11)
}

/// Returns the offer's completion date by its timing type (`completion_timing()`): today, the first allowed day
/// (`find_next_allowed_transfer_date`), the seller's season end plus 7 days, the day after the contract ends (never
/// before today) or the start of the fixed window; returns the reason. Ret 8:
/// `transfer_manager_get_offer_completion_date(offer, out)`: the date on which the offer can go through, by the
/// deadline type (`completion_timing()` & 0xf): 0 today; 5 the start of the fixed window
/// (`transfer_manager_get_next_window_dates`); 1 and 4 the first day the rules allow
/// (`find_next_allowed_transfer_date`, which gives the reason); 2 the season end of the selling club's nation plus 7
/// days (`key_nation_club_in_season`; outside the season, today; without a seller, the "Error" box 0x31da); 3 the day
/// after the contract end (`contract::CONTRACT_EXPIRES`), never before today (without a contract, today). Other types
/// write nothing. Returns the reason (only ax: 0 outside types 1 and 4). The seller
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`) is always computed.
/// Original: `transfer_manager_get_offer_completion_date` (0x8cee70, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn transfer_manager_get_offer_completion_date(this: usize, offer: usize, out: *mut [u32; 2]) -> u16 {
    let offer = Offer(offer);
    let more: unsafe extern "thiscall" fn(*const [u32; 2], *mut [u32; 2], u32) -> *const [u32; 2] = core::mem::transmute(FN_DATE_ADD_DAYS);
    let today = TODAY as *const [u32; 2];
    let (mut t, mut t2) = ([0u32; 2], [0u32; 2]);
    let seller = offer_seller_club(offer);
    match offer.completion_timing() & 0xf {
        0 => {
            covered!("cpq_5 immediate completion");
            exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize); // tipo 0: hoje
        }
        5 => {
            exe::transfer_manager_get_next_window_dates(out, 0);
        }
        1 | 4 => {
            return exe::transfer_manager_find_next_allowed_transfer_date(this, offer, out);
        }
        2 => {
            if seller == 0 {
                show_error_at(0xa8d514, 0x31da);
            } else {
                if exe::key_nation_club_in_season(seller, 0, (out) as *mut [u32; 2] as usize) != 0 {
                    let r = more(out, &mut t, 7);
                    exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (r) as *const [u32; 2] as usize);
                } else {
                    exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
                }
            }
        }
        3 => {
            let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id())));
            if !c.is_null() {
                let r = more((c.addr() + contract::CONTRACT_EXPIRES) as *const [u32; 2], &mut t2, 1);
                exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (r) as *const [u32; 2] as usize);
                if date_pair_before(out, today) {
                    exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
                }
            } else {
                exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
            }
        }
        _ => {}
    }
    0
}

/// Steps day by day, from today (or the contract end, in type 4) up to a year, until the rules of the buyer's and
/// seller's nations allow it (method +0xc); with no day, returns the first reason. Ret 8:
/// `TRANSFER_MANAGER::find_next_allowed_transfer_date(offer, out)`: writes today into the output and starts at the
/// later of today and, for deadline type 4 (`completion_timing()` & 0xf), the contract end
/// (`contract::CONTRACT_EXPIRES`). Type 5: the start of the fixed window (`transfer_manager_get_next_window_dates`) and
/// method +0xc of the rule of the buyer's (`buyer_club_id()`) nation gives the reason (9 does not count). A person
/// without a player sheet (`player()`): today. Otherwise steps day by day (up to today + 365, not reaching it) through
/// the rules of the buyer's nation and, with `exchange_players()` of the offer and a seller
/// (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`), of the seller's: the first day both
/// allow (or whose reason releases: 0x14, 0x15, 0x1f, 0x11) goes into the output and returns 0; with no day, returns
/// the first reason (9 does not count) and the output stays today. Only ax is returned.
/// Original: `TRANSFER_MANAGER::find_next_allowed_transfer_date` (0x8cf0e0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn find_next_allowed_transfer_date(this: usize, offer: usize, out: *mut [u32; 2]) -> u16 {
    let offer = Offer(offer);
    let more: unsafe extern "thiscall" fn(*const [u32; 2], *mut [u32; 2], u32) -> *const [u32; 2] = core::mem::transmute(FN_DATE_ADD_DAYS);
    let today = TODAY as *const [u32; 2];
    let (mut dia, mut limit, mut inicio, mut t, mut t2) = ([0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2]);
    exe::date_date_54a110((&mut dia) as *mut [u32; 2] as usize);
    more(today, &mut limit, 0x16d);
    exe::date_date_54a110((&mut inicio) as *mut [u32; 2] as usize);
    let mut reason = 0u32;
    // simplification: the rule’s reason is a single variable, without a value before the first call (the original does not zero it; the
    // rule writes it whenever it returns 0)
    let mut m = 0u32;
    exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
    let person = Staff((staff_records_staff_by_id(offer.target_staff_id())).addr());
    if offer.completion_timing() & 0xf == 4 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        if !c.is_null() {
            exe::date_operator_3d((&mut inicio) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, ((c.addr() + contract::CONTRACT_EXPIRES) as *const [u32; 2]) as *const [u32; 2] as usize);
            t = *today;
            if date_pair_before(&inicio, today) {
                exe::date_operator_3d((&mut inicio) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
            }
        } else {
            exe::date_operator_3d((&mut inicio) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
        }
    } else {
        exe::date_operator_3d((&mut inicio) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
    }
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let seller = Club(offer_seller_club(offer));
    if offer.completion_timing() & 0xf == 5 {
        exe::transfer_manager_get_next_window_dates(out, 0);
        let rule = nation_transfer_rules_or_zero(TransferManagerFields(this), buyer.nation());
        if rule != 0 && rules_can_make_offer(rule, offer, buyer, out, &mut m) == 0 && m as u16 != 9 {
            reason = m;
        }
        return reason as u16;
    }
    if person.player().is_null() {
        exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
        return 0;
    }
    let rule_c = nation_transfer_rules_or_zero(TransferManagerFields(this), buyer.nation());
    let rule_v = if !seller.is_null() && !offer.exchange_players().is_null() { nation_transfer_rules_or_zero(TransferManagerFields(this), seller.nation()) } else { 0 };
    covered!("cpq_5 allowed day");
    exe::date_operator_3d((&mut dia) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&inicio) as *const [u32; 2] as usize); // the first day tested is the start
    while date_pair_before(&dia, &limit) {
        let mut ve_seller = true;
        if rule_c != 0 && rules_can_make_offer(rule_c, offer, buyer, &dia, &mut m) == 0 {
            if m as u16 != 9 && reason as u16 == 0 {
                reason = m;
            }
            ve_seller = reason_ignores_date(reason);
        }
        if ve_seller {
            if rule_v == 0 || rules_can_make_offer(rule_v, offer, seller, &dia, &mut m) != 0 {
                exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (&dia) as *const [u32; 2] as usize);
                return 0;
            }
            if m as u16 != 9 && reason as u16 == 0 {
                reason = m;
            }
            if reason_ignores_date(reason) {
                exe::date_operator_3d((out) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (&dia) as *const [u32; 2] as usize);
                return 0;
            }
        }
        let r = more(&dia, &mut t, 1);
        exe::date_operator_3d((&mut dia) as *mut [u32; 2] as usize, (&mut t2) as *mut [u32; 2] as usize, (r) as *const [u32; 2] as usize);
    }
    reason as u16
}

/// Returns the start (today, when inside) and the end of the current or next window: 1 to 31 July and 15 December to 15
/// January.
///
/// Stdcall, ret 8: `transfer_manager_get_next_window_dates(start, end)`: the fixed windows of today's year are 1 to 31
/// July and 15 December to 15 January (`exe::date_date_549f70`; compared only by the day of the year, signed). Inside a window, the
/// start is today and the end that of the window (15 January of the following year, if it is the December one); before
/// July, 1 to 31 July; between August and 14 December, 15 December to 15 January of the following year. The end only
/// with a non-null `end`. Does not use ecx (the callers pass the manager).
/// Original: `transfer_manager_get_next_window_dates` (0x8d0bb0, transfer_manager.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn transfer_manager_get_next_window_dates(start: *mut [u32; 2], end: *mut [u32; 2]) {
    let dma: unsafe extern "thiscall" fn(*mut [u32; 2], u32, u32, u32, u32) -> *mut [u32; 2] = core::mem::transmute(FN_DATE_DATE_549F70);
    let today = TODAY as *const [u32; 2];
    // simplification: the original pushes the year in a register with garbage above (and the year + 1 over the argument’s word); the
    // 0x549f70 only uses the low 16 bits
    let year = || read_u16(TODAY + 2) as u32;
    let (mut a, mut b, mut c, mut d, mut e, mut t) = ([0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2]);
    dma(&mut a, 1, 6, year(), 0xffff_ffff); // July 1
    dma(&mut b, 0x1f, 6, year(), 0xffff_ffff); // 31 July
    dma(&mut c, 0xf, 0xb, year(), 0xffff_ffff); // December 15
    dma(&mut d, 0xf, 0, year(), 0xffff_ffff); // 15 January
    let day = |x: &[u32; 2]| x[0] as u16 as i16;
    let h = read_i16(TODAY);
    if h >= day(&a) && h <= day(&b) {
        exe::date_operator_3d((start) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
        if !end.is_null() {
            exe::date_operator_3d((end) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&b) as *const [u32; 2] as usize);
        }
    } else if h >= day(&c) {
        exe::date_operator_3d((start) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
        if !end.is_null() {
            dma(&mut e, 0xf, 0, (year() as u16).wrapping_add(1) as u32, 0xffff_ffff);
            exe::date_operator_3d((end) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&e) as *const [u32; 2] as usize);
        }
    } else if h <= day(&d) {
        exe::date_operator_3d((start) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (today) as *const [u32; 2] as usize);
        if !end.is_null() {
            exe::date_operator_3d((end) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&d) as *const [u32; 2] as usize);
        }
    } else if h < day(&a) {
        covered!("cpq_5 July window");
        exe::date_operator_3d((start) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&a) as *const [u32; 2] as usize);
        if !end.is_null() {
            exe::date_operator_3d((end) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&b) as *const [u32; 2] as usize);
        }
    } else {
        exe::date_operator_3d((start) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&c) as *const [u32; 2] as usize);
        if !end.is_null() {
            dma(&mut e, 0xf, 0, (year() as u16).wrapping_add(1) as u32, 0xffff_ffff);
            exe::date_operator_3d((end) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, (&e) as *const [u32; 2] as usize);
        }
    }
}

/// Memory regions for the date comparers: the outputs (8 bytes each), G_CONTRACT_LOOKUP_RESULT and the dates' statics.
pub(crate) fn date_comparer_regions(outs: &[usize]) -> Vec<(usize, usize)> {
    let mut r: Vec<(usize, usize)> = outs.iter().filter(|&&s| s != 0).map(|&s| (s, 8)).collect();
    r.push((G_CONTRACT_LOOKUP_RESULT, 4));
    r.extend_from_slice(&TRANSFER_MANAGER_DATE_STATICS);
    r
}

/// Person -> club of their contract unless type 5, contract stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn seller_club_of_person(person: usize) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if !c.is_null() && c.contract_type() & 0x3f != 5 {
        (friendly_club_by_id(c.club())).addr()
    } else {
        0
    }
}

/// Writes `v` as little-endian u32 at offset k of a 13-byte record buffer.
pub(crate) unsafe fn put_u32_le(r: &mut [u8; 13], k: usize, v: usize) {
    r[k..k + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

/// The statics of the date operations (value and guard), for the comparers.
pub(crate) const DATE_OP_STATICS: [(usize, usize); 8] = [(G_ADD_DAYS_RESULT_DATE, 8), (0xae2469, 1), (G_SUB_DAYS_RESULT_DATE, 8), (0xae249e, 1), (G_ADD_WEEKS_RESULT_DATE, 8), (0xae2430, 1), (G_DAYS_SINCE_SCRATCH_DATE, 8), (0xae2418, 1)];

/// Calculates the compensation fee: staff on a type 2 contract, what is left of the contract (1000 to 1000000); new
/// rules: the average with the player's value; between clubs of nation `KEY_NATION_SWEDEN` or, under 24, between
/// British nations: half the value (`calc_player_value`). Stdcall, ret 0xc; SEH frame only for the local date:
/// `transfer_manager_calc_compensation_fee(person, buyer, without_rules_new)`: without person or buyer, the "Error" box
/// 0x372e and 0. Staff (without a player sheet `player()`, with `non_player()`) on a type 2 contract: what is left of
/// the contract (days until the end `contract::CONTRACT_EXPIRES` × the wage `wage()` / 7) between 1000 and 1000000. New
/// rules (`G_FIFA_TRANSFER_RULES_IN_FORCE` = 1, without the argument) with a type 2 contract: the average of what is
/// left and the player's value at the seller (`calc_player_value`). Otherwise (a contract not of type 5, both nations):
/// between clubs of nation `KEY_NATION_SWEDEN`, half the value; outside that, only under 24 years at the date (the
/// contract end, for type 2; otherwise today) and between British nations or Ireland (`nation_is_uk_or_ireland`), half
/// the value. The other cases, 0.
/// Original: `transfer_manager_calc_compensation_fee` (0x8d0780, transfer_manager.cpp, stdcall, ret 0xc).
pub(crate) unsafe extern "stdcall" fn transfer_manager_calc_compensation_fee(person: usize, buyer: usize, without_rules_new: u32) -> i32 {
    let person = Staff(person);
    let buyer = Club(buyer);
    let value: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32) -> i32 = core::mem::transmute(FN_CONTRACT_MANAGER_CALC_PLAYER_VALUE);
    let manager = || read_usize(G_CONTRACT_MANAGER);
    // what is left of the contract: the days until the end × the weekly wage, divided by 7 (truncated division, like the original)
    let rest = |c: Contract| exe::date_days_since(c.addr() + contract::CONTRACT_EXPIRES, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32).wrapping_mul((c.wage() as usize) as i32) / 7;
    let mut data = [0u32; 2];
    let mut t = [0u32; 2];
    exe::date_date_54a110((&mut data) as *mut [u32; 2] as usize);
    if person.is_null() || buyer.is_null() {
        show_error_at(0xa8d514, 0x372e);
        return 0;
    }
    if person.player().is_null() && !person.non_player().is_null() {
        let c = exe::contract_manager_get_contract(manager(), person);
        if c == 0 || read_u8(c + contract::CONTRACT_TYPE) & 0x3f != 2 {
            return 0;
        }
        return rest(Contract(c)).clamp(1000, 1_000_000);
    }
    if read_u8(G_FIFA_TRANSFER_RULES_IN_FORCE) == 1 && without_rules_new == 0 {
        let c = exe::contract_manager_get_contract(manager(), person);
        if c == 0 || read_u8(c + contract::CONTRACT_TYPE) & 0x3f != 2 {
            return 0;
        }
        let r = rest(Contract(c));
        let v = value(manager(), person.addr(), (friendly_club_by_id(read_usize(c + contract::CLUB))).addr(), 1, 0xffff_ffff, 0);
        return v.wrapping_add(r) / 2;
    }
    let c = exe::contract_manager_get_contract(manager(), person);
    if c == 0 {
        return 0;
    }
    let kind = read_u8(c + contract::CONTRACT_TYPE) & 0x3f;
    if kind == 5 {
        return 0;
    }
    let seller = friendly_club_by_id(read_usize(c + contract::CLUB));
    if buyer.nation().addr() == 0 || seller.nation().addr() == 0 {
        return 0;
    }
    if kind == 2 {
        exe::date_operator_3d((&mut data) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, c + contract::CONTRACT_EXPIRES);
    } else {
        exe::date_operator_3d((&mut data) as *mut [u32; 2] as usize, (&mut t) as *mut [u32; 2] as usize, G_CURRENT_DATE);
    }
    let n = read_usize(KEY_NATION_SWEDEN);
    if read_usize(seller.nation().addr()) == n && read_usize(buyer.nation().addr()) == n {
        return value(manager(), person.addr(), seller.addr(), 1, 0xffff_ffff, 0) / 2;
    }
    if exe::database_get_staff_age(person, (&data) as *const [u32; 2] as *const u16) as u8 as i8 >= 0x18 {
        return 0;
    }
    if exe::nation_is_uk_or_ireland(buyer.nation().addr()) == 0 || exe::nation_is_uk_or_ireland(seller.nation().addr()) == 0 {
        return 0;
    }
    covered!("cpq_6 British compensation");
    value(manager(), person.addr(), seller.addr(), 1, 0xffff_ffff, 0) / 2 // under 24 between British clubs
}

/// Adds the fee to the totals, the buyer pays and the seller receives the first instalment, stores the remaining
/// instalments (list `transfer_manager_fields::INSTALMENTS`) and the sell-on and appearance clauses, with the person's
/// flags. Ret 4: `TRANSFER_MANAGER::pay_fee_and_record_clauses(offer)`: adds the fee (`fee()`) to the transfer totals
/// (`add_transfer_totals`); the buyer (`buyer_club_id()`) pays and the seller (club of the contract of person
/// `target_staff_id()`, `exe::contract_manager_get_contract`) receives the first instalment (the fee / instalments
/// `instalments()`, or all of it), in 64 bits (`pay_players_bought`, `add_players_sold`). With instalments, stores the
/// remaining ones (13 bytes: the instalment, the ids of buyer and seller, instalments − 1) in list
/// `transfer_manager_fields::INSTALMENTS` (`exe::llist_add_tail`) and adds to `finance::INSTALMENT_BALANCE` of the
/// finances the instalment × −5/21 (buyer) and × 5/21 (seller). Stores the clauses: the next-sale percentage
/// (`sell_on_percent()`, `add_next_sale_percentage`, flag 8), the team appearance bonus (`appearance_fee()` with byte
/// `appearance_games()`, `add_first_team_appearance_money`, flag 2) and the national side appearance bonus
/// (`international_fee()` with `international_games()`, `add_international_team_appearance_money`, flag 4); the flags
/// go in the person's 8-byte record in `person_flags()`.
/// Original: `TRANSFER_MANAGER::pay_fee_and_record_clauses` (0x8ca8a0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn pay_fee_and_record_clauses(this: usize, offer: usize) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let table = || read_usize(G_FINANCE_TABLE);
    let mark = |bit: u8| {
        let m = (this.person_flags() + offer.target_staff_id() * 8) as *mut u8;
        *m |= bit;
    };
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let seller = seller_club_of_person((staff_records_staff_by_id(offer.target_staff_id())).addr());
    let fin_c = exe::financetable_get_club_finance(table(), buyer);
    // simplification: without a seller, the original would read the finances from a place without a value (and would crash later, at [vendedor]); the
    // the copy pays no one
    let fin_v = if seller != 0 { exe::financetable_get_club_finance(table(), seller) } else { 0 };
    let value = offer.fee() as i32;
    let n = offer.instalments() as i8;
    let first = if n > 0 { (value / n as i32) as i64 } else { value as i64 };
    exe::club_records_add_transfer_totals(read_usize(G_CLUB_RECORDS), value, buyer, seller);
    covered!("cpq_6 pay transfer");
    exe::finance_pay_players_bought(fin_c, first);
    if fin_v != 0 {
        exe::finance_add_players_sold(fin_v, first); // o vendedor recebe
    }
    let mut r = [0u8; 13];
    let n = offer.instalments() as i8;
    if n > 0 {
        let parcela = offer.fee() as i32 / n as i32;
        put_u32_le(&mut r, 0, parcela as usize);
        put_u32_le(&mut r, 4, read_usize(buyer.addr()));
        put_u32_le(&mut r, 8, read_usize(seller));
        r[12] = (n as u8).wrapping_sub(1);
        let fc = Finance(exe::financetable_get_club_finance(table(), buyer));
        let fv = Finance(exe::financetable_get_club_finance(table(), seller));
        if !fc.is_null() {
            let s = (fc.addr() + finance::INSTALMENT_BALANCE) as *mut i32;
            *s = (*s).wrapping_add(ftol(parcela as f64 * read_f64(rdata::F64_NEG_0_2380952381)));
        }
        if !fv.is_null() {
            let s = (fv.addr() + finance::INSTALMENT_BALANCE) as *mut i32;
            *s = (*s).wrapping_add(ftol(parcela as f64 * read_f64(rdata::F64_0_2380952381)));
        }
        exe::llist_add_tail(this.addr() + transfer_manager_fields::INSTALMENTS, (r.as_ptr()) as *const u8 as usize, 0xd);
    }
    let p = offer.sell_on_percent();
    if (p as i8) > 0 {
        r[0] = p;
        put_u32_le(&mut r, 1, read_usize(buyer.addr()));
        put_u32_le(&mut r, 5, read_usize(seller));
        put_u32_le(&mut r, 9, offer.target_staff_id());
        exe::transfer_manager_add_next_sale_percentage(this, r.as_ptr());
        mark(8);
    }
    let v = offer.appearance_fee() as i32;
    if v > 0 {
        put_u32_le(&mut r, 0, offer.target_staff_id());
        put_u32_le(&mut r, 4, v as usize);
        put_u32_le(&mut r, 9, read_usize(seller));
        r[8] = offer.appearance_games();
        exe::transfer_manager_add_first_team_appearance_money(this, r.as_ptr());
        mark(2);
    }
    let v = offer.international_fee() as i32;
    if v > 0 {
        put_u32_le(&mut r, 0, offer.target_staff_id());
        put_u32_le(&mut r, 4, v as usize);
        put_u32_le(&mut r, 9, read_usize(seller));
        r[8] = offer.international_games();
        exe::transfer_manager_add_international_team_appearance_money(this, r.as_ptr());
        mark(4);
    }
}

/// Returns 1 when the fee covers an active release clause (reason 0x1b) or the seller in financial trouble gets far
/// more than the value (reason 0x1c); without a seller, 1. Stdcall, ret 0xc; SEH frame only for the local values:
/// `transfer_manager_selling_club_must_accept(offer, estrito, reason)`: without a seller (the club of the contract of
/// person `target_staff_id()` that is not of type 5, `exe::contract_manager_get_contract`), 1. With an active release
/// clause (`has_active_release_clause`), without an exchange (`exchange_players()`) or instalments (`instalments()`)
/// and the fee (`fee()`) not below the clause amount (`release_fee()` of the contract; both through
/// `exe::cash_get_display_amount` with 4): reason 0x1b and 1. With the seller in crisis (`finance::CRISIS_STATE` of the
/// finances = 1), the asking price (`exe::contract_manager_calc_asking_price`) not below 20 × the reputation
/// (`reputation()`; at least 20000), the offer's weighted value (`exe::transfer_offer_get_weighted_value`) above 50000
/// and double it above the price: reason 0x1c and 1 (with `estrito`, only if the price is below 1.3 × the weighted
/// value). Otherwise 0.
/// Original: `transfer_manager_selling_club_must_accept` (0x8cd240, transfer_manager.cpp, stdcall, ret 0xc).
pub(crate) unsafe extern "stdcall" fn transfer_manager_selling_club_must_accept(offer: usize, estrito: u32, reason: *mut u16) -> u32 {
    let offer = Offer(offer);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let person = staff_records_staff_by_id(offer.target_staff_id());
    let seller = Club(seller_club_of_person(person.addr()));
    if seller.is_null() {
        return 1;
    }
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    covered!("cpq_6 club must accept");
    if exe::staff_contract_has_active_release_clause(c) != 0 && offer.exchange_players().is_null() && offer.instalments() == 0 {
        let (multa, value) = (c.release_fee() as u32, offer.fee() as u32);
        let m = exe::cash_get_display_amount(&multa, 4);
        let v = exe::cash_get_display_amount(&value, 4);
        if v >= m {
            if !reason.is_null() {
                *reason = 0x1b;
            }
            return 1;
        }
    }
    if read_u8(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), seller) + finance::CRISIS_STATE) != 1 {
        return 0;
    }
    let request = exe::contract_manager_calc_asking_price(read_usize(G_CONTRACT_MANAGER), seller, buyer, person, 0, 1, 1);
    let w = exe::transfer_offer_get_weighted_value(offer, 0, 0, 1, 0, 1);
    let floor = (seller.reputation() as i32 * 20).max(20000);
    if request < floor || w.wrapping_mul(2) <= request || w <= 50000 {
        return 0;
    }
    if estrito != 0 {
        let w2 = exe::transfer_offer_get_weighted_value(offer, 0, 0, 1, 0, 1);
        if !((request as f64) < w2 as f64 * read_f64(rdata::F64_1_3)) {
            return 0;
        }
    }
    if !reason.is_null() {
        *reason = 0x1c;
    }
    1
}

/// Comparador: paga, acrescenta nas listas (aloca) e marca: roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// The work permit of `pessoa` (14 bytes, sorted by id: [this+0x93a], count +0x93e), looked up as the original does.
///
/// A person with an id outside [0xae2364] or without the flag (bit 0x20 of the 8-byte record in [this+0x86e]): 0;
/// otherwise the binary search (`exe::crt_bsearch` with 0x8e55c0).
pub(crate) unsafe fn find_work_permit_record(this: TransferManagerFields, person: usize) -> usize {
    if person != 0 && read_usize(person) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    let id = read_usize(person) as u32;
    if read_u8(this.person_flags() + id as usize * 8) & 0x20 == 0 {
        return 0;
    }
    exe::crt_bsearch((&id) as *const u32 as usize, this.work_permits(), (this.work_permit_count()) as usize as u32, 0xe, 0x8e55c0)
}

/// Updates the work permit on a move: when the new club needs a permit, updates the existing one (nation, year) or
/// grants a new one (`add_work_permit`); otherwise removes any permit and re-sorts the array. Ret 8; SEH frame only for
/// the local date: `TRANSFER_MANAGER::update_work_permit_on_move(person, club)`: if the player needs a permit at the
/// new club (`player_needs_work_permit` with 1) and already has one: replaces the permit's nation
/// (`work_permit::NATION_ID`) with the club's (`nation()`), zeroes `work_permit::MATCHES_PLAYED` and
/// `work_permit::MATCHES_MISSED` and, if the nation changed, unless both nations are in region
/// `world_region::UK_AND_IRELAND` (`actual_region()`), writes today's year (`work_permit::YEAR`); a club without a
/// nation: the "Error" box 0x1dc2. Without a permit: the new one (`add_work_permit` with today's year, sorting), after
/// today + 52 weeks (`exe::date_add_weeks`, unused). If he does not need one (`player_needs_work_permit` is called
/// again) or without a club: removes whatever permit he has (flag 0x20, the last one in its place, count − 1 and
/// re-sorts with `exe::crt_qsort`).
/// Original: `TRANSFER_MANAGER::update_work_permit_on_move` (0x8c7e20, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn update_work_permit_on_move(this: usize, person: usize, club: usize) {
    let this = TransferManagerFields(this);
    let club = Club(club);
    if !club.is_null() {
        if exe::transfer_manager_player_needs_work_permit(this, person, club, 1) != 0 {
            let r = find_work_permit_record(this, person);
            if r != 0 {
                let nation = Nation(read_usize(G_NATION_TABLE).wrapping_add(read_usize(r + work_permit::NATION_ID).wrapping_mul(nation::SIZE)));
                let nc = club.nation();
                if nc.is_null() {
                    show_error_at(0xa8d514, 0x1dc2);
                    return;
                }
                if nation != nc && !(nation.actual_region() == world_region::UK_AND_IRELAND && nc.actual_region() == world_region::UK_AND_IRELAND) {
                    write_u16(r + work_permit::YEAR, read_u16(G_CURRENT_DATE_YEAR));
                }
                write_u16(r + work_permit::MATCHES_PLAYED, 0);
                write_u16(r + work_permit::MATCHES_MISSED, 0);
                write_u32(r + work_permit::NATION_ID, read_usize(nc.addr()) as u32);
                return;
            }
            let weeks: unsafe extern "thiscall" fn(usize, *mut [u32; 2], u32) -> usize = core::mem::transmute(FN_DATE_ADD_WEEKS);
            let mut t = [0u32; 2];
            weeks(G_CURRENT_DATE, &mut t, 0x34);
            covered!("cpq_7 new permit");
            // simplification: the original pushes the year with garbage in the high 16 bits; 0x8c7070 only writes the word
            let year = read_u16(G_CURRENT_DATE_YEAR) as u32;
            exe::transfer_manager_add_work_permit(this, person, club.nation().addr(), year, 0, 1); // the new permission
            return;
        }
        if exe::transfer_manager_player_needs_work_permit(this, person, club, 1) != 0 {
            return;
        }
    }
    let r = find_work_permit_record(this, person);
    if r == 0 {
        return;
    }
    let mark = (this.person_flags() + read_usize(person) * 8) as *mut u8;
    *mark &= 0xdf;
    let last = this.work_permits() + this.work_permit_count() * 0xe - 0xe;
    core::ptr::copy(last as *const u8, r as *mut u8, 0xe);
    let n = this.work_permit_count().wrapping_sub(1);
    this.set_work_permit_count(n);
    exe::crt_qsort(this.work_permits(), n as u32, 0xe, 0x8e55c0);
}

/// Completes an accepted contract offer: without the work permit, the news of the collapsed offer or the refused permit
/// and 0; otherwise signs (`sign_contract`), the club pays the signing-on fee and 1. Ret 4; SEH frame for the local
/// offer: `TRANSFER_MANAGER::complete_accepted_contract_offer(offer)`: contract offer (+0 the person,
/// `contract_offer::CLUB_ID` the club, +8 the signing-on fee, `contract_offer::JOB` the role). If the player needs a
/// permit at the club (`player_needs_work_permit` with 1) and it is not granted (`is_work_permit_granted`): with a type
/// 5 contract (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`), the news of the collapsed
/// offer (`post_offer_collapsed_news` with a local TRANSFER_OFFER: `exe::new_transfer_offer`, ids at +8 and +0xc, +0x1f
/// = 0, reason 0x13; `exe::drop_transfer_offer`); otherwise the refused permit news
/// (`exe::transfer_manager_post_contract_permit_refused_news`); returns 0. Otherwise signs (`sign_contract`) and, once
/// signed, the club pays the signing-on fee (`get_club_finance`, `pay_sign_on_fee`) and returns 1.
/// Original: `TRANSFER_MANAGER::complete_accepted_contract_offer` (0x8c38b0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn complete_accepted_contract_offer(this: usize, offer: usize) -> u32 {
    let person = staff_records_staff_by_id(read_usize(offer));
    let club = friendly_club_by_id(read_usize(offer + contract_offer::CLUB_ID));
    if exe::transfer_manager_player_needs_work_permit(this, person, club, 1) != 0 && exe::transfer_manager_is_work_permit_granted(this, person, club.nation().addr(), offer, 0, 0) == 0 {
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        if !c.is_null() && c.contract_type() & 0x3f == 5 {
            let mut o = [0u8; 0x44];
            exe::new_transfer_offer((o.as_mut_ptr()) as usize);
            o[8..12].copy_from_slice(&(read_usize(club.addr()) as u32).to_le_bytes());
            o[0xc..0x10].copy_from_slice(&(read_usize(person.addr()) as u32).to_le_bytes());
            o[0x1f] = 0;
            exe::transfer_manager_post_offer_collapsed_news(this, (o.as_mut_ptr()) as usize, club, 0x13);
            exe::drop_transfer_offer((o.as_mut_ptr()) as usize);
        } else {
            exe::transfer_manager_post_contract_permit_refused_news(this, person, offer);
        }
        return 0;
    }
    // simplification: the original pushes the job in a register with garbage above; 0x4cf720 and 0x53bd10 only use the byte
    if exe::contract_manager_sign_contract(read_usize(G_CONTRACT_MANAGER), offer, read_u8(offer + contract_offer::JOB) as u32) == 0 {
        return 0;
    }
    let value = read_usize(offer + 8) as u32;
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
    covered!("cpq_7 signing-on fee");
    exe::finance_pay_sign_on_fee(fin, value); // the signing-on fee
    1
}

/// Builds the club's contract (`contract_manager_offer_contract`, factor 1) and adds the contract offer; without one,
/// withdraws the offer (main player) or drops the player from the exchange adding his value. Ret 0xc; SEH frame for the
/// local contract: `TRANSFER_MANAGER::offer_contract_to_offer_player(club, person, offer)`: builds the contract (local
/// STAFF_CONTRACT, `construct_staff_contract`) the club would offer (`contract_manager_offer_contract` with the offer's
/// slot `slot_index()`, wage factor 1 and mode 2). Built: adds the contract offer (`add_contract_offer` with slot
/// `slot_index()`, the value `serial()`, 0xb, 0, 1, 0). Without a contract: if he is the main player
/// (`target_staff_id()`), updates the club's list (`exe::shortlist_manager_find_club_shortlist_entry` and
/// `update_staff_status` with 1) and withdraws the offer (`withdraw_transfer_offer`, reason 0x16); if he is from the
/// exchange, adds his value (`value()`) to the offer's (`offer::FEE`) and takes him out of the exchange
/// (`remove_exchange_player` with 1 and 0x16). Returns what the last call returned.
/// Original: `TRANSFER_MANAGER::offer_contract_to_offer_player` (0x8c1e40, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn offer_contract_to_offer_player(this: usize, club: usize, person: usize, offer: usize) -> u32 {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let person = Staff(person);
    let mut c = [0u8; 0x50];
    exe::new_staff_contract((c.as_mut_ptr()) as usize);
    covered!("cpq_7 offer contract");
    if exe::contract_manager_offer_contract(read_usize(G_CONTRACT_MANAGER), person, club as u32, c.as_mut_ptr() as u32, offer.slot_index() as i32, 1.0f64, 2) != 0 {
        return exe::contract_manager_add_contract_offer(read_usize(G_CONTRACT_MANAGER), c.as_mut_ptr(), offer.slot_index(), offer.serial(), 0xb, 0, 1, 0);
    }
    if read_usize(person.addr()) == offer.target_staff_id() {
        let e = exe::shortlist_manager_find_club_shortlist_entry(this.shortlist_manager(), club, person, (offer.job_type() != job_kind::PLAYER) as u32, 0);
        if e != 0 {
            // simplification: the original pushes the type (setne) with the rest of the entry pointer above; 0x843e10 only reads the byte
            (exe::shortlist_manager_update_staff_status(this.shortlist_manager(), person, club, 1, (read_u8(e) != 0xb) as u32) as usize);
        }
        let mut o = offer.addr();
        return exe::transfer_manager_withdraw_transfer_offer(this, &mut o, 0, 0x16);
    }
    let v = (offer.addr() + offer::FEE) as *mut i32;
    core::ptr::write_unaligned(v, core::ptr::read_unaligned(v).wrapping_add(person.value() as i32));
    exe::transfer_manager_remove_exchange_player(read_usize(G_TRANSFER_MANAGER), person, offer, 1, 0x16)
}

/// Comparador: grava as permissões (pode crescer o vetor e reordena): roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Comparador: assina o contrato (aloca), paga e posta notícias: roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Comparador: acrescenta ofertas de contrato (aloca), mexe nas listas e retira ofertas: roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Offer -> contract of its target person (+0xc), stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn offer_target_contract(offer: Offer) -> Contract {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id()));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    Contract(c)
}

/// Offer -> club of the target's contract unless type 5.
pub(crate) unsafe fn offer_target_seller_club(offer: Offer) -> usize {
    let c = Contract((offer_target_contract(offer)).addr());
    if !c.is_null() && c.contract_type() & 0x3f != 5 {
        (friendly_club_by_id(c.club())).addr()
    } else {
        0
    }
}

/// Rewinds a LLIST cursor (+0xa = +2, first node).
pub(crate) unsafe fn llist_restart(list: Llist) {
    list.set_cursor(list.head());
}

/// Offer status that lets the person's mark 1 clear: 2, 3, 4, 0x10, 0x14, or 0xf with +0x2e >= 3.
pub(crate) unsafe fn is_offer_state_closed(offer: Offer) -> bool {
    match offer.status() {
        2 | 3 | 0x14 | 0x10 | 4 => true,
        0xf => offer.response_round() >= 3,
        _ => false,
    }
}

/// Collapses the offer: state 0x10, closes the proposals, releases the bids, posts the news, schedules the removal,
/// clears the flags, the contract offer and the exchange contracts. Ret 0x10: `TRANSFER_MANAGER::collapse_offer(offer,
/// club, reason, remove_future)`: in an offer in state 0x13 (`offer_status::FUTURE_TRANSFER`) clears flag 0x10 of the
/// person (`target_staff_id()`) and of the exchange players (list `exchange_players()`) and, with `remove_future`,
/// removes the future transfer (`remove_future_transfer`). Sets state 0x10 (`offer_status::CANCELLED`), closes the
/// proposals (`transfer_manager_close_offer_contract_offers`), releases the buyer's (`buyer_club_id()`) bids for the
/// person and the seller's (contract club, stored in `G_CONTRACT_LOOKUP_RESULT`) for the exchange players
/// (`clear_bid_markers_for_player`), posts the news (`post_offer_collapsed_news` with the club and the reason) and
/// schedules the offer (`schedule_offer` with 0x14). With the offer and all those of list +0 closed (states of
/// `is_offer_state_closed`), clears flag 1 of the person. Updates the buyer's list
/// (`exe::shortlist_manager_find_club_shortlist_entry` and `update_staff_status` with 1), removes the contract offer
/// (`remove_contract_offer`), zeroes `terms_state` (`terms_state::NONE`) and releases the exchange contracts
/// (`remove_contract_offer_for_transfer` with slot `slot_index()`; `exchange_player::TERMS_STATE` of the item = 0).
/// Original: `TRANSFER_MANAGER::collapse_offer` (0x8c44e0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn collapse_offer(this: usize, offer: usize, club: usize, reason: u32, remove_future: u32) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let mark = |id: usize| (this.person_flags() + id * 8) as *mut u8;
    covered!("cpq_8 undo offer");
    if offer.status() == offer_status::FUTURE_TRANSFER {
        *mark(offer.target_staff_id()) &= 0xef;
        if !offer.exchange_players().is_null() {
            llist_restart(offer.exchange_players());
            loop {
                let it = exe::llist_get_next(offer.exchange_players());
                if it == 0 {
                    break;
                }
                *mark(read_usize(it)) &= 0xef;
            }
        }
        if remove_future != 0 {
            exe::transfer_manager_remove_future_transfer(this, offer);
        }
    }
    offer.set_status(offer_status::CANCELLED);
    exe::transfer_manager_close_offer_contract_offers(this, offer);
    let person = staff_records_staff_by_id(offer.target_staff_id());
    let c = Contract((offer_target_contract(offer)).addr());
    let seller = if !c.is_null() { friendly_club_by_id(c.club()) } else { Club(0) };
    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), friendly_club_by_id(offer.buyer_club_id()), person);
    if !offer.exchange_players().is_null() {
        llist_restart(offer.exchange_players());
        loop {
            let it = exe::llist_get_next(offer.exchange_players());
            if it == 0 {
                break;
            }
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), seller, staff_records_staff_by_id(read_usize(it)));
        }
    }
    exe::transfer_manager_post_offer_collapsed_news(this, offer, club, reason);
    exe::transfer_manager_schedule_offer(this, offer, 0x14, 0);
    if is_offer_state_closed(offer) {
        let mut all = true;
        if read_usize(offer.addr()) != 0 {
            llist_restart(Llist(read_usize(offer.addr())));
            loop {
                let it = exe::llist_get_next(read_usize(offer.addr()));
                if it == 0 {
                    break;
                }
                if !is_offer_state_closed(Offer(read_usize(read_usize(this.addr()) + read_usize(it) * 4))) {
                    all = false;
                    break;
                }
            }
        }
        if all {
            let m = mark(offer.target_staff_id());
            if *m & 1 != 0 {
                *m &= 0xfe;
            }
        }
    }
    let e = exe::shortlist_manager_find_club_shortlist_entry(this.shortlist_manager(), friendly_club_by_id(offer.buyer_club_id()), staff_records_staff_by_id(offer.target_staff_id()), (offer.job_type() != job_kind::PLAYER) as u32, 0);
    if e != 0 {
        // simplification: the original pushes the type (setne) with garbage in the high bytes; 0x843e10 only reads the byte
        (exe::shortlist_manager_update_staff_status(this.shortlist_manager(), staff_records_staff_by_id(offer.target_staff_id()), friendly_club_by_id(offer.buyer_club_id()), 1, (read_u8(e) != 0xb) as u32) as usize);
    }
    exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id()), friendly_club_by_id(offer.buyer_club_id())); // the contract offer goes out
    offer.set_terms_state(terms_state::NONE);
    if !offer.exchange_players().is_null() {
        llist_restart(offer.exchange_players());
        loop {
            let it = exe::llist_get_next(offer.exchange_players());
            if it == 0 {
                break;
            }
            exe::contract_manager_remove_contract_offer_for_transfer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(read_usize(it)), offer.slot_index());
            write_u8(it + exchange_player::TERMS_STATE, 0);
        }
    }
}

/// builds the loan offer and the contract from the current one (wage percentage), adds both and returns the offer slot;
/// turned off (DESLIGADAS) from 2026-10-30 to 2026-10-31, when the test criterion changed and the list was emptied: with the detour the career in Rust mode left the reference be54a138 (bisection of
/// the 38 routines of batch 253); the original builds the offer and the contract in locals the constructors (`exe::new_transfer_offer`,
/// `construct_staff_contract`) do not fully fill, and the stack residue of those bytes goes into the stored offer, where the copy puts
/// zero; since then the routine is hooked again
/// Original: `TRANSFER_MANAGER::make_loan_offer` (0x8bed60, transfer_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn make_loan_offer(this: usize, player: usize, club: usize, end: usize, percentage: u32, a5: u32, a6: u32) -> u32 {
    let field = |o: &[u8; 0x44], k: usize| u32::from_le_bytes([o[k], o[k + 1], o[k + 2], o[k + 3]]);
    let mut o = [0u8; 0x44];
    exe::new_transfer_offer((o.as_mut_ptr()) as usize);
    exe::transfer_offer_init_loan_offer(o.as_mut_ptr(), player, club);
    let mut c = [0u8; 0x50];
    exe::new_staff_contract((c.as_mut_ptr()) as usize);
    covered!("cpq_8 loan offer");
    exe::staff_contract_init_from_current_contract((c.as_mut_ptr()) as usize, player, club, (end) as u32, percentage, a5, a6); // the salary by percentage
    exe::transfer_manager_add_transfer_offer(this, o.as_mut_ptr(), c.as_mut_ptr());
    exe::contract_manager_add_contract_offer(read_usize(G_CONTRACT_MANAGER), c.as_mut_ptr(), (field(&o, 0x20)) as u32 as usize, (field(&o, 0x24)) as u32 as usize, 0xb, 0, 1, 0);
    let slot = field(&o, 0x20);
    exe::drop_transfer_offer((o.as_mut_ptr()) as usize);
    slot
}

/// Processes the future transfers whose date has come: collapses those the restrictions block, completes the others
/// (`finalise_transfer`) and removes them from the array. No arguments:
/// `TRANSFER_MANAGER::process_due_future_transfers()`: goes through the future transfers (12 bytes: +0 the date,
/// `future_transfer::OFFER_SLOT` the offer index; `future_transfers()`, count
/// `transfer_manager_fields::FUTURE_TRANSFER_COUNT`) up to the first after today (`exe::date_operator_3e`). Null offer:
/// the "Error" box 0x2846. With the permits (`check_offer_work_permits` with 1): if the restrictions
/// (`check_offer_restrictions`) block it for the buyer or, if there is a seller, for the seller (reason 9 does not
/// count), collapses the offer (`collapse_offer` with the club and the reason); otherwise the news
/// (`post_transfer_completed_news`), completes it (`finalise_transfer`), state 0x14 (`offer_status::COMPLETED`) and
/// schedules (`schedule_offer` with 0xa). Then removes the processed ones from the start of the vector
/// (`future_transfer_assign` one by one) and decreases the count.
/// Original: `TRANSFER_MANAGER::process_due_future_transfers` (0x8cbbe0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn process_due_future_transfers(this: usize) {
    let this = TransferManagerFields(this);
    // the reason for the restrictions: only the low word is written; the high 16 bits stay 0, as in the original
    let mut reason = 0u32;
    let mut feitas = 0i32;
    while feitas < this.future_transfer_count() as i32 {
        let e = this.future_transfers() + feitas as usize * 0xc;
        if exe::date_operator_3e(e, read_usize(G_CURRENT_DATE) as u32, read_usize(G_CURRENT_DATE_LEAP) as u32) != 0 {
            break;
        }
        let offer = Offer(read_usize(read_usize(this.addr()) + read_usize(e + future_transfer::OFFER_SLOT) * 4));
        if offer.is_null() {
            show_error_at(0xa8d514, 0x2846);
        } else if exe::transfer_manager_check_offer_work_permits(this, offer, 1) != 0 {
            let buyer = friendly_club_by_id(offer.buyer_club_id());
            let mut segura = false;
            if (exe::transfer_manager_check_offer_restrictions(this, offer, buyer, &mut reason, 0) as u32) as u8 != 0 && reason as u16 != 9 {
                exe::transfer_manager_collapse_offer(this, offer, buyer, reason, 0);
                segura = true;
            } else if offer_target_seller_club(offer) != 0 {
                let v = offer_target_seller_club(offer);
                if (exe::transfer_manager_check_offer_restrictions(this, offer, v, &mut reason, 0) as u32) as u8 != 0 && reason as u16 != 9 {
                    let v = offer_target_seller_club(offer);
                    exe::transfer_manager_collapse_offer(this, offer, v, reason, 0);
                    segura = true;
                }
            }
            if !segura {
                exe::transfer_manager_post_transfer_completed_news(this, offer);
                covered!("cpq_8 future transfer");
                exe::transfer_manager_finalise_transfer(this, offer); // the transfer happens
                offer.set_status(offer_status::COMPLETED);
                exe::transfer_manager_schedule_offer(this, offer, 0xa, 0);
            }
        }
        feitas += 1;
    }
    if feitas < 0 {
        show_error_at(0xa8d514, 0x288a);
    }
    if feitas == 0 {
        return;
    }
    let mut k = feitas;
    if k < this.future_transfer_count() as i32 {
        while k < this.future_transfer_count() as i32 {
            let v = this.future_transfers();
            exe::future_transfer_assign(v + (k - feitas) as usize * 0xc, v + k as usize * 0xc);
            k += 1;
        }
    }
    let n = (this.addr() + transfer_manager_fields::FUTURE_TRANSFER_COUNT) as *mut i32;
    core::ptr::write_unaligned(n, core::ptr::read_unaligned(n).wrapping_sub(feitas));
}

/// Comparador: muda o estado, as listas e as marcas, posta notícia e agenda: roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Comparador: acrescenta a oferta e a oferta de contrato (alocam): roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Comparador: conclui e desfaz transferências (elencos, dinheiro, notícias): roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// A club rejects the offer: counts the offer's attempt; by the refusing side, a random(2 × attempts) rejects or
/// withdraws the offer, otherwise it is rescheduled with the delay news. Ret 0xc:
/// `TRANSFER_MANAGER::club_rejects_offer(offer, club, reason)`: outside states 0x11/0x12 (`status()`), counts the
/// attempt (`response_round`). Refusal by the buying club (id = `buyer_club_id()`): state 0x12
/// (`offer_status::REFUSED_BY_BUYER`); reason 8 (16 bits) reschedules (`schedule_offer` with 7, 0) and exits;
/// otherwise, with no human club in the player's contract (`target_staff_id()`; contract in `G_CONTRACT_LOOKUP_RESULT`,
/// `contract_type()` & 0x3f ≠ 5, `exe::human_manager_is_human_club`) and more than one attempt, a random(2 × attempts)
/// different from 0 rejects the offer (`reject_transfer_offer` with the offer's address, 0, 6) and exits. Refusal by
/// the other side: state 0x11 (`offer_status::REFUSED_BY_SELLING_SIDE`), unsettles the player
/// (`unsettle_player_after_bid`); with reason 8, a computer buying club (`buyer_club_id()`) and a random(2 × attempts)
/// different from 0 withdraw the offer (`withdraw_transfer_offer`) and it exits, otherwise it reschedules and exits
/// (without the more-than-one-attempt test); with another reason, a computer buying club with more than one attempt and
/// the same random draw withdraws the offer and exits. At the end: reschedules and gives the delay news
/// (`post_transfer_delay_request_news` with the whole reason, as the original pushes it).
/// Original: `TRANSFER_MANAGER::club_rejects_offer` (0x8c36b0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn club_rejects_offer(this: usize, offer: usize, club: usize, reason: u32) {
    let offer = Offer(offer);
    let state = offer.status();
    if state == 0x11 || state == 0x12 {
        return;
    }
    covered!("cpp_7 refusal");
    offer.set_response_round(offer.response_round().wrapping_add(1)); // one more attempt
    // the original passes the address of its own argument
    let mut o = offer.addr();
    if read_usize(club) == offer.buyer_club_id() {
        offer.set_status(offer_status::REFUSED_BY_BUYER);
        if reason as u16 == 8 {
            exe::transfer_manager_schedule_offer(this, offer, 7, 0);
            return;
        }
        let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id())));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        let mut in_end = false;
        if !c.is_null() && c.contract_type() & 0x3f != 5 {
            let cl = friendly_club_by_id(c.club());
            in_end = !cl.is_null() && exe::human_manager_is_human_club(cl, 0, 1, 0, 0) != 0;
        }
        if !in_end {
            let n = offer.response_round();
            if n > 1 && exe::utils_random(n as i32 * 2) != 0 {
                exe::transfer_manager_reject_transfer_offer(this, &mut o, 0, 6);
                return;
            }
        }
    } else {
        offer.set_status(offer_status::REFUSED_BY_SELLING_SIDE);
        exe::transfer_manager_unsettle_player_after_bid(this, offer);
        let cl = friendly_club_by_id(offer.buyer_club_id());
        if reason as u16 == 8 {
            if exe::human_manager_is_human_club(cl, 0, 1, 0, 0) == 0 && exe::utils_random(offer.response_round() as i32 * 2) != 0 {
                exe::transfer_manager_withdraw_transfer_offer(this, &mut o, 0, 6);
                return;
            }
            exe::transfer_manager_schedule_offer(this, offer, 7, 0);
            return;
        }
        if exe::human_manager_is_human_club(cl, 0, 1, 0, 0) == 0 {
            let n = offer.response_round();
            if n > 1 && exe::utils_random(n as i32 * 2) != 0 {
                exe::transfer_manager_withdraw_transfer_offer(this, &mut o, 0, 6);
                return;
            }
        }
    }
    exe::transfer_manager_schedule_offer(this, offer, 7, 0);
    exe::transfer_manager_post_transfer_delay_request_news(this, offer, reason);
}

/// Takes the offer's player and each exchange player out of other offers and collapses the offers for each exchange
/// player.
///
/// Ret 4; SEH frame for the local list: `TRANSFER_MANAGER::detach_offer_players(offer)`: builds a local LLIST it does
/// not use (`exe::new_llist`, destroyed at the end by `exe::drop_llist`), takes the offer's player (+0xc; `remove_exchange_player` with the offer, 0, 0)
/// out of the other offers and, through the exchange player list (+4, reread on each call, cursor restarted), takes out
/// each one (`remove_exchange_player`) and collapses the offers for him (`collapse_offers_for_player`). The exchange player's id is reread from the item
/// after `remove_exchange_player`, as in the original.
/// Original: `TRANSFER_MANAGER::detach_offer_players` (0x8c6ae0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn detach_offer_players(this: usize, offer: usize) {
    let offer = Offer(offer);
    let mut local = [0u32; 4]; // the original’s LLIST (0xe bytes)
    exe::new_llist(local.as_mut_ptr() as usize);
    covered!("cpp_7 release players");
    exe::transfer_manager_remove_exchange_player(this, staff_records_staff_by_id(offer.target_staff_id()), offer, 0, 0); // the offer’s player
    let swaps = offer.exchange_players();
    if !swaps.is_null() {
        swaps.set_cursor(swaps.head());
        let mut item = exe::llist_get_next(offer.exchange_players());
        while item != 0 {
            exe::transfer_manager_remove_exchange_player(this, staff_records_staff_by_id(read_usize(item)), offer, 0, 0);
            exe::transfer_manager_collapse_offers_for_player(this, staff_records_staff_by_id(read_usize(item)));
            item = exe::llist_get_next(offer.exchange_players());
        }
    }
    exe::drop_llist(local.as_mut_ptr() as usize);
}

/// Allocates and initialises a cash offer for the player at the given fee (`exe::transfer_offer_init_transfer_offer`),
/// stores it in the output, appeal 50, and returns 1. Ret 0x14; SEH frame only for the new offer:
/// `TRANSFER_MANAGER::build_cash_offer_option(club, player, out, attraction, value)`: allocates the offer
/// (`exe::crt_operator_new`(0x41) and `exe::new_transfer_offer`), stores it in `out`, initialises it with the player,
/// the buying club and the value (`exe::transfer_offer_init_transfer_offer`, which may draw random numbers) and sets
/// the attraction to 50. A club without finances (`exe::financetable_get_club_finance` = 0, looked up after the
/// offer is built): the error box (`transfer_manager.cpp 7988`) and the same result.
/// Original: `TRANSFER_MANAGER::build_cash_offer_option` (0x8c8740, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn build_cash_offer_option(_this: usize, club: usize, player: usize, out: *mut usize, attraction: *mut u8, value: i32) -> u32 {
    let p = exe::crt_operator_new(0x41);
    let offer = if p != 0 { exe::new_transfer_offer(p) } else { 0 };
    *out = offer;
    covered!("cpp_7 cash offer");
    exe::transfer_offer_init_transfer_offer(offer, player, club, value); // the offer value
    if exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club) == 0 {
        show_error_at(TRANSFER_MANAGER_CPP, 0x1f34);
    }
    *attraction = 0x32;
    1
}

/// Comparador: sorteia, reagenda, rejeita ou retira (pode liberar a oferta) e dá notícia: roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Comparador: tira jogadores de ofertas e desfaz ofertas (libera itens): roda só a original.
// simplification: original only; the copy is proven by the branch and by the mutation in the career.

/// Transfer rules of nation `nacao` among the 28 at this+0x8ac (matching +0xa), or 0.
pub(crate) unsafe fn nation_transfer_rules_or_zero(this: TransferManagerFields, nation: Nation) -> usize {
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == nation.addr() {
            return r;
        }
    }
    0
}

/// Returns the offer response delay: from the time until the window closes (the rules of the buyer's and the player
/// club's nations), 0 days, 1 or 2 days with random slices, or a value from the player's interest
/// (`staff_interest_in_joining_club`) or randomly drawn from the status; days = value / 3, slices = value % 3. Ret 0xc:
/// `TRANSFER_MANAGER::get_offer_response_delay(offer, days, slices)`: the deadline is the window closing
/// (`exe::transfer_rules_get_days_until_window_closes`) of the buyer's (`buyer_club_id()`) nation (without a rule: 365)
/// and, with `exchange_players()` of the offer, the lesser of that and the one of the nation of the club of the
/// player's (`target_staff_id()`) contract (a type 5 contract does not count). Below 3: 0 days and 1 slice; below 6 or
/// 11: 1 or 2 days and 1..3 random slices. Otherwise the value by the status of the contract with the club
/// (`contract::HAPPINESS`; without it −100): a player (`exe::database_is_player_job` of `job_type()`; without a sheet,
/// the "Error" box) with ability +7 of the sheet above 130 and above the club's reputation / 60, under 26 years old, in
/// fewer than 3 lists and with a positive status, with the interest (`staff_interest_in_joining_club`) above
/// `rdata::F64_3_15`: the deadline × `rdata::F64_2_5` up to `rdata::F64_30`; otherwise a random draw up to status/10 +
/// 12 (the larger with 1..3). Days = value / 3, slices = value % 3.
/// Original: `TRANSFER_MANAGER::get_offer_response_delay` (0x8cc5b0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn get_offer_response_delay(this: usize, offer: usize, days: *mut u8, slices: *mut u8) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let p = Staff((staff_records_staff_by_id(offer.target_staff_id())).addr());
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    let owner = Club(if !c.is_null() && c.contract_type() & 0x3f != 5 { (friendly_club_by_id(c.club())).addr() } else { 0 });
    let k = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, owner));
    let mut deadline: u16 = 0x16d;
    let r = nation_transfer_rules_or_zero(this, buyer.nation());
    if r != 0 {
        deadline = exe::transfer_rules_get_days_until_window_closes(r) as u16;
    }
    if !offer.exchange_players().is_null() {
        let r = nation_transfer_rules_or_zero(this, owner.nation());
        if r != 0 && deadline >= exe::transfer_rules_get_days_until_window_closes(r) as u16 {
            deadline = exe::transfer_rules_get_days_until_window_closes(r) as u16;
        }
    }
    if deadline < 3 {
        *days = 0;
        *slices = 1;
        return;
    }
    if deadline < 0xb {
        *days = if deadline < 6 { 1 } else { 2 };
        *slices = (exe::utils_random(3) as u8).wrapping_add(1);
        return;
    }
    let status: i8 = if !k.is_null() { (k.happiness() as u8) as i8 } else { -100 };
    // simplification: the original pushes the role in a register with garbage above; 0x53b620 only reads the byte
    if exe::database_is_player_job((offer.job_type() as u32) as i8) != 0 && p.player().is_null() {
        show_error_at(0xa8d514, 0x29c3);
    }
    let mut value: Option<u8> = None;
    if !owner.is_null() && exe::database_is_player_job((offer.job_type() as u32) as i8) != 0 {
        let hab = read_i16(p.player().addr() + 7);
        if hab > 0x82
            && hab as i32 > owner.reputation() as i32 / 60
            && ((p.age() as u8) as i8) < 0x1a
            && read_u8(read_usize(G_STAFF_STATE_TABLE).wrapping_add(read_usize(p.addr()).wrapping_mul(staff_state::SIZE)) + staff_state::STATUS_FLAGS) & 0xf < 3
            && status > 0
        {
            if exe::shortlist_manager_staff_interest_in_joining_club(this.shortlist_manager(), p, buyer, 0, 0, 1, 0) > read_f64(rdata::F64_3_15) {
                let x = deadline as i32 as f64 * read_f64(rdata::F64_2_5);
                let ceiling = read_f64(rdata::F64_30);
                value = Some(ftol(if ceiling < x || x.is_nan() { ceiling } else { x }) as u8);
            }
        }
    }
    let v = match value {
        Some(v) => v,
        None => {
            covered!("cpo_10 drawn deadline");
            let s = exe::utils_random(status as i32 / 10 + 0xc) as i8;
            if exe::utils_random(3) + 1 > s as i32 {
                (exe::utils_random(3) as u8).wrapping_add(1)
            } else {
                s as u8
            }
        }
    } as i8 as i32;
    *days = (v / 3) as u8;
    *slices = (v % 3) as u8;
}

/// Pays each transfer instalment (payer's and receiver's finances), adds the fractions to the instalment figure
/// (`instalment_balance`) in the last 8, removes the finished ones and zeroes the figure of clubs without an instalment
/// in its direction. Ret 0: `TRANSFER_MANAGER::pay_transfer_instalments()`: at the end of the month, each instalment in
/// the list (`transfer_manager_fields::INSTALMENTS`; 13 bytes: +0 the amount, `instalment::PAYING_CLUB_ID` the paying
/// club, `instalment::RECEIVING_CLUB_ID` the receiving one, `instalment::REMAINING` the number remaining) is paid
/// (`pay_players_bought` on the payer's finances, `add_players_sold` on the receiver's, `get_club_finance`) and counts
/// one fewer; with fewer than 4 or 8 remaining, the instalment figure (`instalment_balance` of the finances) receives
/// the fractions (`[0x968918]`/`[0x968f30]` or `[0x967880]`/`[0x969518]`); finished, it leaves the list
/// (`exe::llist_remove`); otherwise both clubs are marked (`exe::crt_calloc`). Then, in each club with finances, the
/// figure is zeroed: without a mark; positive only when paying; negative only when receiving.
/// Original: `TRANSFER_MANAGER::pay_transfer_instalments` (0x8caee0, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn pay_transfer_instalments(this: usize) {
    let this = TransferManagerFields(this);
    let recebe = exe::crt_calloc(read_usize(G_CLUB_COUNT) as u32, 1);
    let paga = exe::crt_calloc(read_usize(G_CLUB_COUNT) as u32, 1);
    let list = Llist(this.addr() + transfer_manager_fields::INSTALMENTS);
    list.set_cursor((this.instalments_head() as u32) as usize);
    loop {
        let e = exe::llist_get_next(list);
        if e == 0 {
            break;
        }
        let fr = Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), friendly_club_by_id(read_usize(e + instalment::RECEIVING_CLUB_ID))));
        let fp = Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), friendly_club_by_id(read_usize(e + instalment::PAYING_CLUB_ID))));
        exe::finance_pay_players_bought(fp, read_i32(e) as i64);
        exe::finance_add_players_sold(fr, read_i32(e) as i64);
        let n = (read_u8(e + instalment::REMAINING) as i8).wrapping_sub(1);
        write_i8(e + instalment::REMAINING, n);
        let fractions = if n < 4 { Some((0x968918, 0x968f30)) } else if n < 8 { Some((0x967880, 0x969518)) } else { None };
        if let Some((a, b)) = fractions {
            fp.set_instalment_balance((fp.instalment_balance().wrapping_add(ftol(read_i32(e) as f64 * read_f64(a))) as u32) as i32);
            fr.set_instalment_balance((fr.instalment_balance().wrapping_add(ftol(read_i32(e) as f64 * read_f64(b))) as u32) as i32);
        }
        if read_u8(e + instalment::REMAINING) == 0 {
            covered!("cpo_10 instalment finished");
            exe::llist_remove(list, e);
        } else {
            write_u8(recebe + read_usize((friendly_club_by_id(read_usize(e + instalment::RECEIVING_CLUB_ID))).addr()), 1);
            write_u8(paga + read_usize((friendly_club_by_id(read_usize(e + instalment::PAYING_CLUB_ID))).addr()), 1);
        }
    }
    let mut i = 0usize;
    while (i as i32) < read_i32(G_CLUB_COUNT) {
        let f = Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), read_usize(G_CLUB_TABLE).wrapping_add(i * club::SIZE)));
        if !f.is_null() {
            let (r, p) = (read_u8(recebe + i) != 0, read_u8(paga + i) != 0);
            let v = f.instalment_balance();
            let clear = match (r, p) {
                (false, false) => true,
                (false, true) => v > 0,
                (true, false) => v < 0,
                (true, true) => false,
            };
            if clear {
                f.set_instalment_balance((0) as i32);
            }
        }
        i += 1;
    }
    if recebe != 0 {
        exe::crt_free(recebe);
    }
    if paga != 0 {
        exe::crt_free(paga);
    }
}

/// Removes the offer: destroys the linked offer, removes the pair from the loan list and the contract offers of the
/// exchange and of the player, lowers the player's (`person_flags()`) and the manager's offer counts, the lowest free
/// slot follows and the offer is destroyed. Ret 4: `TRANSFER_MANAGER::remove_offer(offer)`: the linked offer
/// (`negotiation_index()` ≠ −1, in `negotiations()`) is destroyed (`exe::drop_transfer_offer`,
/// `exe::crt_operator_delete`), the slot is zeroed and count `negotiation_count()` drops; with `offer_type()` at 1, the
/// pair (club `buyer_club_id()`, player `target_staff_id()`) leaves the loan list (`loan_negotiations()`); for each
/// exchange player (`exchange_players()`): the contract proposal linked to slot `slot_index()` is removed
/// (`remove_contract_offer_for_transfer`, if the offer's player has a contract) and +2 of his 8-byte record
/// (`person_flags()`) drops; the player's contract proposal with the buyer is removed (`remove_contract_offer`), +1 of
/// the player's record drops, the lowest free slot (`lowest_free_slot()`) follows, slot `slot_index()` of the vector
/// (+0) is zeroed, the offer is destroyed and count `offer_count()` drops.
/// Original: `TRANSFER_MANAGER::remove_offer` (0x8d0f60, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn remove_offer(this: usize, offer: usize) {
    let this = TransferManagerFields(this);
    let offer = Offer(offer);
    covered!("cpo_10 remove offer");
    if (offer.negotiation_index() as i32) != -1 {
        let x = read_usize(this.negotiations().wrapping_add(((offer.negotiation_index() as i32) as usize).wrapping_mul(4)));
        if x != 0 {
            exe::drop_transfer_offer(x);
            exe::crt_operator_delete(x);
        }
        write_u32(this.negotiations().wrapping_add(((offer.negotiation_index() as i32) as usize).wrapping_mul(4)), 0);
        this.set_negotiation_count((this.negotiation_count().wrapping_sub(1) as u32) as i32);
    }
    if offer.offer_type() == 1 && this.loan_negotiations() != 0 {
        let l = this.loan_negotiations();
        write_u32(l + llist::CURSOR, read_usize(l + llist::HEAD) as u32);
        loop {
            let e = exe::llist_get_next(this.loan_negotiations());
            if e == 0 {
                break;
            }
            if read_usize(e + 4) == offer.buyer_club_id() && read_usize(e) == offer.target_staff_id() {
                exe::llist_remove(this.loan_negotiations(), e);
                break;
            }
        }
    }
    if !offer.exchange_players().is_null() {
        let l = offer.exchange_players();
        write_u32(l.addr() + llist::CURSOR, l.head() as u32);
        loop {
            let e = exe::llist_get_next(offer.exchange_players());
            if e == 0 {
                break;
            }
            let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id())));
            write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
            if !c.is_null() && friendly_club_by_id(c.club()) != Club(0) {
                exe::contract_manager_remove_contract_offer_for_transfer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(read_usize(e)), ((offer.slot_index() as i32)) as usize);
            }
            let q = (this.person_flags().wrapping_add(read_usize(e).wrapping_mul(8)) + 2) as *mut u8;
            *q = (*q).wrapping_sub(1);
        }
    }
    exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(offer.target_staff_id()), friendly_club_by_id(offer.buyer_club_id()));
    let q = (this.person_flags().wrapping_add(offer.target_staff_id().wrapping_mul(8)) + 1) as *mut u8;
    *q = (*q).wrapping_sub(1); // the offers for the person
    if (offer.slot_index() as i32) < this.lowest_free_slot() {
        this.set_lowest_free_slot((offer.slot_index() as u32) as i32);
    }
    write_u32(read_usize(this.addr()).wrapping_add(((offer.slot_index() as i32) as usize).wrapping_mul(4)), 0);
    if !offer.is_null() {
        exe::drop_transfer_offer(offer);
        exe::crt_operator_delete(offer);
    }
    this.set_offer_count(((this.offer_count() as i32).wrapping_sub(1) as u32) as usize);
}

/// Comparador: só a original, conferindo o plano (feito antes): saem da lista as prestações que tinham 1 a pagar.
// simplification: the original pays (finances), removes items from the list (frees) and allocates the flags; it does not run twice. The copy
// has the branches and the proof is by the career.

/// Comparador: só a original, conferindo o plano (feito antes): a vaga zerada, as contas +8 e +0x14, a menor vaga livre
/// e o +1 do registro do jogador.
// simplification: the original destroys and frees the offer and touches the lists; it does not run twice.

/// Person id has the "under offer" flag (bit 0 of [this+0x86e] + id x 8).
pub(crate) unsafe fn is_marked_under_offer(this: TransferManagerFields, id: usize) -> bool {
    read_u8(this.person_flags().wrapping_add(id.wrapping_mul(8))) & 1 != 0
}

/// Offer at index k in the pointer vector [this].
pub(crate) unsafe fn offer_at(this: usize, k: usize) -> usize {
    read_usize(read_usize(this).wrapping_add(k.wrapping_mul(4)))
}

/// Builds the local list of indices of the offers for the person (`0x68d020`, which `0x8c5cf0` fills with `todas`),
/// runs `f` on it and destroys it.
///
/// The cursor (`+0xa`) is reset to the start (`+2`) as in the original routine; `f` walks it and the list is destroyed
/// (`0x68d040`) at the end. On the exits before `0x8c5cf0` the original routine builds and destroys the empty list,
/// with no effect (it does not allocate): here it is not created.
pub(crate) unsafe fn with_offers_for_player<R>(this: usize, person: usize, all: u32, f: impl FnOnce(usize) -> R) -> R {
    let mut l = [0u8; 0x10];
    let list = Llist(l.as_mut_ptr() as usize);
    exe::new_llist(list);
    exe::transfer_manager_get_offers_for_player(this, person, list, all);
    list.set_cursor(((list.head() as u32)) as usize);
    let r = f(list.addr());
    exe::drop_llist(list);
    r
}

/// Next node of the LLIST (`next_list_item`), or 0.
pub(crate) unsafe fn llist_next_node(list: usize) -> usize {
    exe::llist_get_next(list)
}

/// Non-null person whose id is >= G_STAFF_COUNT.
pub(crate) unsafe fn staff_out_of_table(person: usize) -> bool {
    person != 0 && read_usize(person) as i32 >= read_usize(G_STAFF_COUNT) as i32
}

/// Returns 1 when the person flagged as under offer (bit 0 of `person_flags()` + id × 8) has, among the open offers
/// (`get_offers_for_player`), one from the club (offer +8); else 0. Ret 8:
/// `TRANSFER_MANAGER::club_has_offer_for_player(person, club)`: 1 if the person flagged as under offer (bit 0 of
/// `person_flags()` + id × 8) has, among the open offers (`get_offers_for_player` without `all`), one from the club (+8
/// of the offer = club id); otherwise 0 (also for an id outside the table).
/// Original: `TRANSFER_MANAGER::club_has_offer_for_player` (0x8cdc90, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn club_has_offer_for_player(this: usize, person: usize, club: usize) -> u32 {
    if staff_out_of_table(person) || !is_marked_under_offer(TransferManagerFields(this), read_usize(person)) {
        return 0;
    }
    with_offers_for_player(this, person, 0, |lista| loop {
        let in_the = llist_next_node(lista);
        if in_the == 0 {
            return 0;
        }
        if read_usize(offer_at(this, read_usize(in_the)) + 8) == read_usize(club) { // the offer is from the club
            covered!("cpl_1 club has offer");
            return 1;
        }
    })
}

/// Returns the club's offer for the person (with `all`, closed ones too and without requiring the flag), or 0.
///
/// Ret 0xc: `TRANSFER_MANAGER::find_club_offer_for_player(person, club, all)`: the club's offer for the person (the
/// first in the list from `get_offers_for_player`, with `all` also the closed ones), or 0. Without `all`, the person must be flagged
/// as under offer; id outside the table: 0.
/// Original: `TRANSFER_MANAGER::find_club_offer_for_player` (0x8cdd80, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn find_club_offer_for_player(this: usize, person: usize, club: usize, all: u32) -> usize {
    if staff_out_of_table(person) || (all == 0 && !is_marked_under_offer(TransferManagerFields(this), read_usize(person))) {
        return 0;
    }
    with_offers_for_player(this, person, all, |lista| loop {
        let in_the = llist_next_node(lista);
        if in_the == 0 {
            return 0;
        }
        let o = Offer(offer_at(this, read_usize(in_the)));
        if o.buyer_club_id() == read_usize(club) { // the club’s offer
            covered!("cpl_1 club offer");
            return o.addr();
        }
    })
}

/// Returns 1 when the person is under offer (`is_player_under_offer`) and an open offer is in state (`status()`) 0, 1,
/// 5 or 6; else 0. Ret 4: `TRANSFER_MANAGER::player_has_pending_offer(person)`: 1 if the person is under offer
/// (`is_player_under_offer` without the human view) and one of the open offers (`get_offers_for_player`) is in state
/// (`status()`) 0, 1, 5 or 6; otherwise 0. An index beyond the count (`offer_capacity()`) reads offer 0, as the
/// original.
/// Original: `TRANSFER_MANAGER::player_has_pending_offer` (0x8cd150, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn player_has_pending_offer(this: usize, person: usize) -> u32 {
    let this = TransferManagerFields(this);
    // simplification: the original builds the list before asking; empty, 0x68d020/0x68d040 do not allocate (nothing to imitate)
    if exe::transfer_manager_is_player_under_offer(this, person, 0) == 0 {
        return 0;
    }
    with_offers_for_player(this.addr(), person, 0, |lista| loop {
        let in_the = llist_next_node(lista);
        if in_the == 0 {
            return 0;
        }
        let k = read_usize(in_the) as i32;
        let o = Offer(if k < this.offer_capacity() as i32 { offer_at(this.addr(), k as usize) } else { read_usize(read_usize(this.addr())) });
        if matches!(o.status(), 0 | 1 | 5 | 6) { // the pending status
            covered!("cpl_1 pending offer");
            return 1;
        }
    })
}

/// Region touched by `get_offers_for_player`: the cursor bytes of the person's offer list (or a dummy region if none).
pub(crate) unsafe fn offer_cursor_region(this: usize, person: usize) -> [(usize, usize); 1] {
    let e = offer_for_player(TransferManagerFields(this), read_usize(person) as i32);
    let l = if e == 0 { 0 } else { read_usize(e) };
    if l == 0 { [(G_STAFF_COUNT, 4)] } else { [(l, 0xe)] }
}

// simplification: all three only read (the local list is born and dies in them); with a null person, original only (reads address 0)

/// Club id -> club record (0x245 bytes in G_CLUB_TABLE).
pub(crate) unsafe fn club_record(i: usize) -> usize {
    read_usize(G_CLUB_TABLE).wrapping_add(i.wrapping_mul(club::SIZE))
}

/// Person -> contract (get_contract), stored in G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn contract_of_person(person: usize) -> usize {
    let c = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person);
    write_usize(G_CONTRACT_LOOKUP_RESULT, c);
    c
}

/// Contract is non-null and its type (+0x35 & 0x3f) is not 5.
pub(crate) unsafe fn is_contract_valid(c: Contract) -> bool {
    !c.is_null() && c.contract_type() & 0x3f != 5
}

/// The current human manager ([0xb74c26 + 0x300 x current screen slot]).
pub(crate) unsafe fn transfer_manager_current_human_manager() -> usize {
    let i = read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize;
    read_usize((0xb74c26isize + i * 0x300) as usize)
}

/// The current human manager controls the club (HUMAN_MANAGER current_controls_club with 0, 1).
pub(crate) unsafe fn current_human_controls_club(club: usize) -> bool {
    exe::human_manager_current_controls_club(club, 0, 1) != 0
}

/// Body of TRANSFER_MANAGER::is_player_under_offer (`is_player_under_offer`) over a built local list: the under-offer flag, or as seen
/// by the current human (shortlist, offers involving clubs they control).
pub(crate) unsafe fn is_under_offer_body(this: TransferManagerFields, person: usize, visao: u32, list: Llist) -> u32 {
    if person != 0 && read_usize(person) as i32 >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    let mark = || (read_u8(this.person_flags().wrapping_add(read_usize(person).wrapping_mul(8))) & 1) as u32;
    if visao == 0 {
        return mark(); // a marca "sob oferta"
    }
    let m = transfer_manager_current_human_manager();
    if m == 0 {
        return mark();
    }
    let marked = exe::scout_manager_is_player_shortlisted(read_usize(G_SCOUT_MANAGER), person, m);
    exe::transfer_manager_get_offers_for_player(this, person, list, 0);
    list.set_cursor(((list.head() as u32)) as usize);
    loop {
        let in_the = exe::llist_get_next(list);
        if in_the == 0 {
            break;
        }
        let o = read_usize(read_usize(this.addr()).wrapping_add(read_usize(in_the).wrapping_mul(4)));
        if read_u8(o + offer::PLAYER_AWARE) != 0 || current_human_controls_club(club_record(read_usize(o + 8))) {
            return 1;
        }
        let p = read_usize(G_STAFF_TABLE).wrapping_add(read_usize(o + offer::TARGET_STAFF_ID).wrapping_mul(staff::SIZE));
        let c = contract_of_person(p);
        if is_contract_valid(Contract(c)) && club_record(read_usize(c + contract::CLUB)) != 0 {
            // the player’s club: the original asks for the contract again
            let c = contract_of_person(p);
            let club = if is_contract_valid(Contract(c)) { club_record(read_usize(c + contract::CLUB)) } else { 0 };
            if current_human_controls_club(club) {
                return 1;
            }
        }
        if marked != 0 {
            return 1;
        }
    }
    let x = read_usize(transfer_manager_current_human_manager() + staff::CLUB_JOB);
    if x != 0 {
        let o = exe::contract_manager_find_contract_offer(read_usize(G_CONTRACT_MANAGER), read_usize(person) as u32, read_usize(x) as u32);
        if o != 0 && *((o + contract_offer::CONTRACT_TYPE) as *const u8) & 0x3f == 5 {
            return 1;
        }
    }
    0
}

/// Tells whether the player is under offer: without the human view, the "under offer" flag (bit 0 of `person_flags()` +
/// id × 8); with it, 1 when an offer is known (+0x2d), comes from a club of the current human or is for a player of his
/// club, when the person is on his shortlist or when he has an accepted contract offer for the person. Ret 8:
/// `TRANSFER_MANAGER::is_player_under_offer(person, view)`: id outside the table: 0. Without `view` (or without a human
/// whose turn it is), the "under offer" flag (bit 0 of `person_flags()` + id × 8). With it: 1 if some open offer for
/// the person (`get_offers_for_player`, into a local list) is known (+0x2d), is from a club of the human whose turn it
/// is (`human_runs_club`) or the current club of the offer's player (+0xc; contract
/// `exe::contract_manager_get_contract`, which stays in `G_CONTRACT_LOOKUP_RESULT`) is his, or if the person is on his
/// shortlist (`is_player_shortlisted`; valid after the 1st offer); finally, 1 if the human (+0x39) has an accepted
/// contract offer (`contract_offer`, +0x35 & 0x3f = 5) for the person. Otherwise 0.
/// Original: `TRANSFER_MANAGER::is_player_under_offer` (0x8cde70, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn is_player_under_offer(this: usize, person: usize, visao: u32) -> u32 {
    let mut l = [0u8; 0x10];
    let list = l.as_mut_ptr() as usize;
    exe::new_llist(list);
    let r = is_under_offer_body(TransferManagerFields(this), person, visao, Llist(list));
    exe::drop_llist(list);
    r
}

/// Returns 1 when the nation of the club of the person's contract has free transfers at contract expiry
/// (`nation_allows_free_transfers`); without a contract, club or nation: 1. Stdcall, ret 4:
/// `player_club_uses_bosman(person)`: 1 if the club of the person's contract (`exe::contract_manager_get_contract`,
/// stored in `G_CONTRACT_LOOKUP_RESULT`) is from a nation with free transfer at the end of the contract
/// (`nation_allows_free_transfers`); without a valid contract, without a club or without a nation (`nation()`): 1. Null
/// person: the error box (`transfer_manager.cpp 14232`) and 0. The original's local date (`exe::date_date_54a110`) only serves the
/// SEH frame. Hot (~31 million calls): no counter.
/// Original: `player_club_uses_bosman` (0x8d0a70, transfer_manager.cpp, stdcall, ret 4).
pub(crate) unsafe extern "stdcall" fn player_club_uses_bosman(person: usize) -> u32 {
    if person == 0 {
        show_error_at(TRANSFER_MANAGER_CPP, 0x3798);
        return 0;
    }
    let c = Contract(contract_of_person(person));
    if !is_contract_valid(c) {
        return 1;
    }
    let club = Club(club_record(c.club()));
    if club.is_null() || club.nation().addr() == 0 {
        return 1;
    }
    exe::nation_allows_free_transfers(club.nation().addr()) // the club’s nation
}

/// Checks the board veto: with an empty exchange part, the deciding club's board answers (`check_board_transfer_veto`,
/// by the `exe::transfer_offer_get_weighted_value` value); 0x2000: reason 0x24 and the player loses 10% of his
/// reputations (+0xb current, +9 home, +0xd world); 0x800: 0x17; 0x200: 0x18; each returns 1. Ret 0x18:
/// `TRANSFER_MANAGER::check_board_veto(offer, buyer, _seller, player, decides, reason)`: the offer value
/// (`exe::transfer_offer_get_weighted_value` with 0, 0, 1, 0, 1); if the offer's exchange part (`exchange_players()`)
/// is empty (null or word 0), the board of the deciding club answers (`check_board_transfer_veto` on
/// `G_MANAGER_MANAGER` with the player, the club, the value and "is the buyer" in the low byte of the buyer pointer, as
/// the original pushes it). Bit 0x2000: reason 0x24 and the player (`player()`) loses 10% of reputations +0xb
/// (current), +9 (in the nation) and +0xd (world); 0x800: reason 0x17; 0x200: 0x18; each returns 1. Otherwise 0.
/// Original: `TRANSFER_MANAGER::check_board_veto` (0x8cdb80, transfer_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn check_board_veto(_this: usize, offer: usize, buyer: usize, _seller: usize, player: usize, decides: usize, reason: *mut u16) -> u32 {
    let offer = Offer(offer);
    let player = Staff(player);
    let v = exe::transfer_offer_get_weighted_value(offer, 0, 0, 1, 0, 1) as u32;
    // no offer, or with the exchange part (+4) filled in: the board is not consulted
    let reply = if offer.is_null() || { let t = offer.exchange_players(); !t.is_null() && *(t.addr() as *const u16) != 0 } {
        0
    } else {
        let and_buyer = (buyer as u32 & 0xffff_ff00) | (decides == buyer) as u32;
        exe::manager_manager_check_board_transfer_veto(read_usize(G_MANAGER_MANAGER), player, decides, v, and_buyer)
    };
    let give = |m: u16| {
        if !reason.is_null() {
            *reason = m;
        }
    };
    if reply & 0x2000 != 0 {
        give(0x24);
        covered!("cpl_2 board veto values");
        for k in [0xb, 9, 0xd] {
            let p = (player.player().addr() + k) as *mut i16;
            core::ptr::write_unaligned(p, ftol(core::ptr::read_unaligned(p) as f64 * read_f64(rdata::F64_0_9)) as i16); // 90%;
        }
        return 1;
    }
    if reply & 0x800 != 0 {
        give(0x17);
        return !on(Opt::BoardAcceptsOffers) as u32;
    }
    if reply & 0x200 != 0 {
        give(0x18);
        return 1;
    }
    0
}

/// Regions touched by `get_offers_for_player` (the person's offer-list cursor) plus G_CONTRACT_LOOKUP_RESULT.
pub(crate) unsafe fn offer_cursor_and_lookup_regions(this: usize, person: usize) -> [(usize, usize); 2] {
    let e = offer_for_player(TransferManagerFields(this), read_usize(person) as i32);
    let l = if e == 0 { 0 } else { read_usize(e) };
    [(G_CONTRACT_LOOKUP_RESULT, 4), if l == 0 { (G_STAFF_COUNT, 4) } else { (l, 0xe) }]
}

// simplification: only reads (the local list is born and dies in it); with a null person, original only (reads address 0)

/// Shows transfer_manager.cpp's (0xa8d514) "Memory Allocation Error" box; the game continues.
///
/// Text "v%s %s.%s %d (%s)" (version 0x90d130, name and extension, `linha`, `texto`) at 0xae24d0, the translated title
/// (0x66f4e0) at 0xae28bc, the body (0x9a7ff8 with 0xae24d0) at 0xae26c4, and the box `exe::gui_show_message_box`.
pub(crate) unsafe fn show_transfer_memory_error(row: u32, text: usize) {
    let version: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let translate: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
    exe::crt_strtok(0xa8d514, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
    let s = version(nome.as_mut_ptr(), ext.as_mut_ptr(), row);
    format(0xae24d0, 0x9a8120, s, nome.as_ptr(), ext.as_ptr(), row, text);
    translate(0xae28bc, 0x9a8108);
    translate(0xae26c4, 0x9a7ff8, 0xae24d0usize);
    exe::gui_show_message_box(0xae28bc, 0xae26c4, 0);
}

/// Grows the vector at [this+v] by `passo` records of `tam` bytes when full (malloc/realloc), showing the memory box on
/// failure; returns whether a vector exists.
pub(crate) unsafe fn grow_record_vector(this: TransferManagerFields, v: usize, c: usize, step_towards: usize, size: usize, row: u32, text: usize) -> bool {
    if read_usize(this.addr() + v + 12 - c) != read_usize(this.addr() + v + c) {
        return true;
    }
    let cap = read_usize(this.addr() + v + c).wrapping_add(step_towards);
    write_usize(this.addr() + v + c, cap);
    let p = if read_usize(this.addr() + v) == 0 {
        exe::crt_malloc(cap.wrapping_mul(size) as u32)
    } else {
        exe::crt_realloc(read_usize(this.addr() + v), cap.wrapping_mul(size) as u32)
    };
    write_usize(this.addr() + v, p);
    if p == 0 {
        show_transfer_memory_error(row, text);
        return false;
    }
    true
}

/// Appends the past transfer (0x25 bytes, `past_transfer_copy_construct`) to the `past_transfers()` vector (capacity
/// +0x866, count `past_transfer_count()`), growing by 100; returns the new record. Ret 4:
/// `TRANSFER_MANAGER::add_past_transfer(record)`: appends the past transfer (0x25 bytes, copy
/// `past_transfer_copy_construct`) to vector `past_transfers()` (capacity +0x866, count `past_transfer_count()`, which
/// goes up before the copy); full, grows by 100 at a time (out of memory: box 0x2794 and nothing). Returns the new
/// record.
/// Original: `TRANSFER_MANAGER::add_past_transfer` (0x8cb810, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_past_transfer(this: usize, record: usize) -> usize {
    let this = TransferManagerFields(this);
    covered!("cpl_3 past transfer");
    // simplification: out of memory the original returns whatever the message box left in eax; here 0 (the game does not read it)
    if !grow_record_vector(this, 0x862, 4, 100, 0x25, 0x2794, 0xa8ec34) {
        return 0;
    }
    let n = this.past_transfer_count();
    let new = this.past_transfers().wrapping_add(n.wrapping_mul(0x25));
    this.set_past_transfer_count(n.wrapping_add(1)); // the count of past transfers
    exe::past_transfer_copy_construct(new, record)
}

/// Appends the work permit (14 bytes: person, year `work_permit::YEAR`, nation `work_permit::NATION_ID`) to the
/// `work_permits()` vector (growing by 30), sets the person's 0x20 flag at `person_flags()` and, when asked, sorts
/// (0x8e55c0). Ret 0x14: `TRANSFER_MANAGER::add_work_permit(person, nation, year, _not_used, sort)`: appends the work
/// permit (14 bytes: +0 person id, `work_permit::MATCHES_PLAYED` and `work_permit::MATCHES_MISSED` zeroed,
/// `work_permit::YEAR` year, `work_permit::NATION_ID` nation id) to vector `work_permits()` (capacity +0x942, count
/// `work_permit_count()`); full, grows by 30 at a time (out of memory: box 0x1b1b and nothing). Sets the permit flag
/// (bit 0x20 of `person_flags()` + id × 8) and, with `sort`, sorts (qsort `exe::crt_qsort` with 0x8e55c0, the order of
/// search `player_needs_work_permit`).
/// Original: `TRANSFER_MANAGER::add_work_permit` (0x8c7070, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn add_work_permit(this: usize, person: usize, nation: usize, year: u32, _not_used: u32, sort: u32) {
    let this = TransferManagerFields(this);
    covered!("cpl_3 work permit");
    if !grow_record_vector(this, 0x93a, 8, 30, 0xe, 0x1b1b, 0xa8eb04) {
        return;
    }
    let n = this.work_permit_count();
    let r = this.work_permits().wrapping_add(n.wrapping_mul(0xe));
    write_usize(r, read_usize(person));
    write_usize(r + work_permit::NATION_ID, read_usize(nation));
    write_u16(r + work_permit::YEAR, year as u16);
    write_u16(r + work_permit::MATCHES_MISSED, 0);
    write_u16(r + work_permit::MATCHES_PLAYED, 0);
    this.set_work_permit_count(n.wrapping_add(1));
    let mark = (this.person_flags().wrapping_add(read_usize(person).wrapping_mul(8))) as *mut u8;
    *mark |= 0x20; // the permission flag
    if sort != 0 {
        exe::crt_qsort(this.work_permits(), this.work_permit_count() as u32, 0xe, 0x8e55c0);
    }
}

/// Appends the first-team appearance money (13 bytes) to the `appearance_money()` vector (growing by 50) and sorts by
/// person (0x8b4e00). Ret 4: `TRANSFER_MANAGER::add_first_team_appearance_money(record)`: appends the first-team
/// appearance bonus (13 bytes copied from `record`) to vector `appearance_money()` (capacity +0x890, count
/// `appearance_money_count()`); full, grows by 50 at a time (out of memory: box 0x2581 and nothing). Sorts by person
/// (qsort `exe::crt_qsort` with 0x8b4e00).
/// Original: `TRANSFER_MANAGER::add_first_team_appearance_money` (0x8cac40, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn add_first_team_appearance_money(this: usize, record: usize) {
    let this = TransferManagerFields(this);
    covered!("cpl_3 appearance bonus");
    if !grow_record_vector(this, 0x88c, 4, 50, 0xd, 0x2581, 0xa8eb94) {
        return;
    }
    let n = this.appearance_money_count();
    core::ptr::copy_nonoverlapping(record as *const u8, this.appearance_money().wrapping_add(n.wrapping_mul(0xd)) as *mut u8, 0xd);
    this.set_appearance_money_count(n.wrapping_add(1)); // one more prize
    exe::crt_qsort(this.appearance_money(), this.appearance_money_count() as u32, 0xd, 0x8b4e00);
}

/// Some of the n records of `tam` bytes in vector v equals `alvo`.
pub(crate) unsafe fn vector_contains_record(v: usize, n: usize, size: usize, target: &[u8]) -> bool {
    (0..n).any(|i| core::slice::from_raw_parts((v + i * size) as *const u8, size) == target)
}

/// Returns the fixture's rules scope: reserves, the home nation and type 1; friendly, 0xff; otherwise the key nation of
/// the competition (`key_nation_index_of_comp`), the continent (`continent()`) and type 4 (0, 1), 2 (3 to 7) or 1. Ret
/// 0x10: `TRANSFER_MANAGER::get_fixture_rules_scope(fixture, kind, nation, continent)`: the fixture's competition
/// (`competition()`) is the reserves one (`KEY_CLUB_COMP_RESERVE`): the home side's nation (`home_club()`, `nation()`),
/// its continent (`continent()`, or 0) and type 1. Friendly (`exe::friendly_is_friendly_competition` over
/// `G_FRIENDLY`): 0, 0 and 0xff. Otherwise, by the competition's key nation (`key_nation_index_of_comp`, signed): the
/// nation from table 0xb63d60 (72 bytes each), the competition's continent (`continent()`) and type 4 (keys 0 and 1), 2
/// (3 to 7) or 1.
/// Original: `TRANSFER_MANAGER::get_fixture_rules_scope` (0x8d2fa0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn get_fixture_rules_scope(_this: usize, fixture: usize, kind: *mut u8, nation: *mut usize, continent: *mut usize) {
    let fixture = Fixture(fixture);
    let comp = fixture.competition();
    if read_usize(comp.addr()) == read_usize(KEY_CLUB_COMP_RESERVE) {
        let n = fixture.home_club().nation();
        *nation = n.addr();
        *continent = if !n.is_null() { n.continent() } else { 0 };
        *kind = 1;
        return;
    }
    if exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 {
        *nation = 0;
        *continent = 0;
        *kind = 0xff;
        return;
    }
    let k = exe::key_nation_index_of_comp(comp) as i8;
    *nation = read_usize((0xb63d60isize + k as isize * 72) as usize);
    *continent = fixture.competition().continent();
    *kind = match k {
        0 | 1 => 4,
        3..=7 => 2,
        _ => {
            covered!("cpk_4 nation scope");
            1 // the competition’s nation
        }
    };
}

/// Returns the ineligibility code: 9 for an AWOL player (outside national sides); otherwise the first of the 28 rules
/// (`transfer_manager_fields::TRANSFER_RULES`) of the continent or nation with the same type answers (virtual
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE`); none: 0. Ret 8: `TRANSFER_MANAGER::get_ineligibility_code(player,
/// fixture)`: a home side (`home_club()`) that is not a national side (`exe::database_is_national_team`) and a player
/// absent without leave (AWOL: `is_player_awol` over `G_AWOL`, with 0, which clears the flag of those without a club):
/// 9. Otherwise, by the rules' scope (`get_fixture_rules_scope`; 0xff and 4: 0): the first of the 28 rules at
/// `transfer_manager_fields::TRANSFER_RULES` of the continent (`transfer_rules::CONTINENT_ID`, type 2) or of the nation
/// (`transfer_rules::NATION_ID`) with the same type (`transfer_rules::SCOPE`) answers (virtual
/// `transfer_rules_vtable::GET_INELIGIBILITY_CODE` with player and fixture). None: 0.
/// Original: `TRANSFER_MANAGER::get_ineligibility_code` (0x8cf5e0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_ineligibility_code(this: usize, player: usize, fixture: usize) -> u8 {
    let this = TransferManagerFields(this);
    let fixture = Fixture(fixture);
    if !fixture.is_null() {
        if exe::database_is_national_team(fixture.home_club()) == 0 {
            if exe::awol_is_player_awol(read_usize(G_AWOL), player, 0) != 0 {
                return 9;
            }
        }
    }
    let (mut kind, mut nacao, mut continente) = (0u8, 0usize, 0usize);
    exe::transfer_manager_get_fixture_rules_scope(this, fixture, &mut kind, &mut nacao, &mut continente);
    if kind == 0xff || kind == 4 {
        return 0;
    }
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        let home = if kind == 2 {
            read_usize(r + transfer_rules::CONTINENT_ID) == continente && *((r + transfer_rules::SCOPE) as *const u8) == 2
        } else {
            read_usize(r + transfer_rules::NATION_ID) == nacao && *((r + transfer_rules::SCOPE) as *const u8) == kind // the nation’s rule
        };
        if home {
            covered!("cpk_4 match rule");
            let respond: unsafe extern "thiscall" fn(usize, usize, usize) -> u8 = core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::GET_INELIGIBILITY_CODE));
            return respond(r, player, fixture.addr());
        }
    }
    0
}

/// Transfer rules object i (pointers at this+0x8ac).
pub(crate) unsafe fn transfer_rules_at(this: TransferManagerFields, i: usize) -> usize {
    read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + i.wrapping_mul(4))
}

/// Writes the transfer deadline news text through the rules of the nation in news slot 0 (method
/// `transfer_rules_vtable::WRITE_DEADLINE_NEWS_TEXT`). Ret 0xc: `TRANSFER_MANAGER::write_deadline_news_text(news, full,
/// text)`: the text of the transfer deadline news item is left to the rules of the nation in slot 0 of the news item
/// (`get_slot`): their method `transfer_rules_vtable::WRITE_DEADLINE_NEWS_TEXT`, with the same arguments. Returns what
/// it returns.
/// Original: `TRANSFER_MANAGER::write_deadline_news_text` (0x8e05a0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_deadline_news_text(this: usize, news: usize, full: u32, text: usize) -> u32 {
    let rules = transfer_rules_at(TransferManagerFields(this), exe::newsitem_get_slot(news, (0) as u32) as usize); // the rules of slot 0
    let metodo: unsafe extern "thiscall" fn(usize, usize, u32, usize) -> u32 = core::mem::transmute(read_usize(read_usize(rules) + transfer_rules_vtable::WRITE_DEADLINE_NEWS_TEXT));
    metodo(rules, news, full, text)
}

/// Transfer rules of the club's nation if the player's owning club (+0x39) is in that nation; else None.
pub(crate) unsafe fn loan_transfer_rules(this: usize, club: Club, player: Staff) -> Option<usize> {
    let owner = player.club_job();
    if owner.is_null() || owner.nation() != club.nation() {
        return None;
    }
    let nation = club.nation().addr();
    (0..0x1c).map(|i| transfer_rules_at(TransferManagerFields(this), i)).find(|&r| read_usize(r + transfer_rules::NATION_ID) == nation) // the nation of the rules
}

/// Tells whether a loan can end: with the player's parent club in the same nation as the club, that nation's rules
/// answer (method `transfer_rules_vtable::CAN_END_LOAN`); else 1. Ret 0x14: `TRANSFER_MANAGER::can_end_loan(club,
/// player, a, b, c)`: with the club that owns the player (+0x39) in the same nation (+0x53) as `club`, the rules of
/// that nation answer (the first of the 28 at +0x8ac with an equal +0xa): their method
/// `transfer_rules_vtable::CAN_END_LOAN` with `club`, `player`, `a`, `b`, `c`. Otherwise 1.
/// Original: `TRANSFER_MANAGER::can_end_loan` (0x8d0530, transfer_manager.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn can_end_loan(this: usize, club: usize, player: usize, a: u32, b: u32, c: u32) -> u32 {
    match loan_transfer_rules(this, Club(club), Staff(player)) {
        Some(r) => {
            let metodo: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, u32) -> u32 = core::mem::transmute(read_usize(read_usize(r) + transfer_rules_vtable::CAN_END_LOAN));
            metodo(r, club, player, a, b, c)
        }
        None => 1,
    }
}

/// Staff id -> person record (110 bytes each in G_STAFF_TABLE).
pub(crate) unsafe fn staff_record_by_id(i: u32) -> Staff {
    Staff((read_u32(G_STAFF_TABLE) as usize).wrapping_add((i as usize).wrapping_mul(staff::SIZE)))
}

/// Club id -> club record (581 bytes each in G_CLUB_TABLE).
pub(crate) unsafe fn club_record_by_id(i: u32) -> usize {
    let i = i as usize;
    (read_u32(G_CLUB_TABLE) as usize).wrapping_add(i).wrapping_add(i.wrapping_mul(145).wrapping_mul(4))
}

/// Person needs a work permit to play at the club (`player_needs_work_permit` with 0).
pub(crate) unsafe fn needs_work_permit(this: usize, person: usize, club: usize) -> bool {
    exe::transfer_manager_player_needs_work_permit(this, person, club, 0) != 0
}

/// Returns 1 when the offer's player needs a permit at the offer club (`player_needs_work_permit`) or one of the
/// exchange players does at his contract club; else 0. Ret 4: `transfer_manager_offer_needs_work_permit(offer)`: 1 if
/// the offer's player (`target_staff_id()`) needs a permit at the offer's club (`buyer_club_id()`), or if any of the
/// exchange players (the list at `exchange_players()`, from the start: cursor +0xa goes back to +2 and advances through
/// `next_list_item`) needs one at the club of his contract (`exe::contract_manager_get_contract` on
/// `G_CONTRACT_MANAGER`, written into `G_CONTRACT_LOOKUP_RESULT`; without a contract, null club); otherwise 0.
/// Original: `transfer_manager_offer_needs_work_permit` (0x8c7470, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_manager_offer_needs_work_permit(this: usize, offer: usize) -> u32 {
    let offer = Offer(offer);
    if needs_work_permit(this, (staff_record_by_id(offer.target_staff_id() as u32)).addr(), club_record_by_id(offer.buyer_club_id() as u32)) {
        return 1; // the offer’s player
    }
    let list = Llist((offer.exchange_players().addr() as u32) as usize);
    if list.is_null() {
        return 0;
    }
    list.set_cursor(((list.head() as u32)) as usize); // the cursor at the start
    let mut item = exe::llist_get_next(list);
    while item != 0 {
        let c = Contract(exe::contract_manager_get_contract(read_u32(G_CONTRACT_MANAGER) as usize, staff_record_by_id(read_u32(item))));
        write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
        let club = if !c.is_null() { club_record_by_id(c.club() as u32) } else { 0 };
        if needs_work_permit(this, (staff_record_by_id(read_u32(item))).addr(), club) {
            return 1;
        }
        item = exe::llist_get_next(list);
    }
    0
}

/// Updates the work permits: clears the flag of whoever lacks bit 0x20; after more than 4 years grants the second
/// nationality and drops the permit; drops the permit of non-players; sorts and trims the dropped ones from the end.
/// `TRANSFER_MANAGER::update_work_permits`: in the permit vector (`work_permits()`, `work_permit_count()` records of 14
/// bytes: +0 person, `work_permit::YEAR` year, `work_permit::NATION_ID` nation), the person's flag (byte at
/// `person_flags()` + 8 × id) without bit 0x20 is zeroed entirely; with more than 4 years (game year −
/// `work_permit::YEAR`) the person gains the second nationality (`set_second_nation` = nation `work_permit::NATION_ID`,
/// 0x122 bytes in `G_NATION_TABLE`), loses bit 0x20 and the permit is dropped (person −1); whoever is not a player
/// (`player()`) also loses it. If any are dropped: sorts (qsort `exe::crt_qsort` with 0x8e55c0) and discounts those at
/// the end with person −1.
/// Original: `TRANSFER_MANAGER::update_work_permits` (0x8c7330, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn update_work_permits(this: usize) {
    let this = TransferManagerFields(this);
    let n = (this.addr() + transfer_manager_fields::WORK_PERMIT_COUNT) as *mut i32;
    let mut left = false;
    let mut i = 0i32;
    let mut off = 0usize;
    while i < *n {
        let r = ((this.work_permits() as u32) as usize).wrapping_add(off);
        let person = Staff((staff_record_by_id(read_u32(r))).addr());
        let mark = |p: usize| (((this.person_flags() as u32) as usize).wrapping_add((read_u32(p) as usize).wrapping_mul(8))) as *mut u8;
        if *mark(person.addr()) & 0x20 == 0 {
            *mark(person.addr()) = 0; // the mark without permission
        }
        let r = ((this.work_permits() as u32) as usize).wrapping_add(off);
        let years = (read_u16(G_CURRENT_DATE_YEAR) as i32).wrapping_sub(read_u16(r + work_permit::YEAR) as i32);
        if years > 4 {
            let nation = read_u32(r + work_permit::NATION_ID) as usize;
            person.set_second_nation(Nation((read_u32(G_NATION_TABLE) as usize).wrapping_add(nation.wrapping_mul(nation::SIZE))));
            *mark(person.addr()) &= 0xdf;
            write_u32(((this.work_permits() as u32) as usize).wrapping_add(off), u32::MAX);
            left = true;
        } else if (person.player().addr() as u32) == 0 {
            *mark(person.addr()) &= 0xdf;
            write_u32(((this.work_permits() as u32) as usize).wrapping_add(off), u32::MAX);
            left = true; // whoever is not a player
        }
        i += 1;
        off = off.wrapping_add(0xe);
    }
    if !left {
        return;
    }
    exe::crt_qsort((this.work_permits() as u32) as usize, (*n) as u32, 0xe, 0x8e55c0);
    let mut k = *n - 1;
    while k >= 0 {
        let r = ((this.work_permits() as u32) as usize).wrapping_add(k as usize * 0xe);
        if read_u32(r) != u32::MAX {
            break;
        }
        *n -= 1;
        k -= 1;
    }
}

/// copies the past transfer (0x25 bytes): seven dwords, the byte `past_transfer::MOVE_TYPE` and the date
/// (`past_transfer::DATE`)
/// Original: `past_transfer_copy_construct` (0x8cb940, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn past_transfer_copy_construct(this: usize, source: usize) -> usize {
    for k in 0..7 {
        write_u32(this + past_transfer::FIRST_NAME_ID * k, read_u32(source + past_transfer::FIRST_NAME_ID * k)); // the transfer pairs
    }
    write_u8(this + past_transfer::MOVE_TYPE, read_u8(source + past_transfer::MOVE_TYPE));
    copy_record_date(this + past_transfer::DATE, source + past_transfer::DATE);
    this
}

/// copies the future transfer (0xc bytes): the date (+0) and the offer index (+8)
/// Original: `future_transfer_assign` (0x8cbf40, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn future_transfer_assign(this: usize, source: usize) -> usize {
    copy_record_date(this, source);
    write_u32(this + future_transfer::OFFER_SLOT, read_u32(source + future_transfer::OFFER_SLOT)); // the offer index
    this
}

/// Transfer rules of the nation among the 28 pointers at [manager+0x8ac] (matching +0xa), or 0.
pub(crate) unsafe fn nation_transfer_rules(manager: TransferManagerFields, nation: Nation) -> usize {
    (0..0x1c)
        .map(|i| read_usize(manager.addr() + transfer_manager_fields::TRANSFER_RULES + 4 * i))
        .find(|&r| read_usize(r + transfer_rules::NATION_ID) == nation.addr())
        .unwrap_or(0)
}

/// Tells whether the club may sign the player under the nation rules, with the refusal reason and the human club's
/// second try on the foreign player limit. Ret 0x18: whether `club` can sign `player`, by the rules of the club's
/// nation (method `transfer_rules_vtable::CAN_SIGN_PLAYER` with club, player, a4, a2 and the reason); without rules, 1.
/// The reason (word) goes into `out` (zeroed first). Refused with `a5`, a human club
/// (`exe::human_manager_is_human_club`) and a foreign-player reason (0x11, 0x14, 0x15, 0x1f): asks again with the
/// player's nation (`staff::NATION`) replaced by the club's (and restored afterwards); accepted that way, 1.
/// Original: `TRANSFER_MANAGER::can_sign_player` (0x8ced40, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn can_sign_player(manager: usize, club: usize, a2: u32, player: usize, a4: u32, a5: u32, out: *mut u16) -> u32 {
    let player = Staff(player);
    let club = Club(club);
    let rules = nation_transfer_rules(TransferManagerFields(manager), club.nation());
    if !out.is_null() {
        *out = 0;
    }
    if rules == 0 {
        return 1;
    }
    let consultar: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32, *mut u32) -> u32 =
        core::mem::transmute(read_usize(read_usize(rules) + transfer_rules_vtable::CAN_SIGN_PLAYER));
    // the reason is the slot of the `clube` argument on the original’s stack: with no answer from the rules the club stays
    let mut reason = club.addr() as u32;
    let r = consultar(rules, club.addr(), player.addr(), a4, a2, &mut reason);
    if !out.is_null() {
        *out = reason as u16;
    }
    if r != 0 {
        return r;
    }
    if a5 == 0 {
        return 0; // refused, no second question
    }
    if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 || !matches!(reason as u16, 0x11 | 0x14 | 0x15 | 0x1f) {
        if !out.is_null() {
            *out = reason as u16;
        }
        return 0;
    }
    let nation = (player.addr() + staff::NATION) as *mut u32;
    let stored = core::ptr::read_unaligned(nation);
    core::ptr::write_unaligned(nation, club.nation().addr() as u32);
    let r = consultar(rules, club.addr(), player.addr(), a4, a2, &mut reason);
    core::ptr::write_unaligned(nation, stored);
    if r != 0 {
        return 1;
    }
    if !out.is_null() {
        *out = reason as u16;
    }
    0
}

/// Returns how many of the club's open offers include the player in the exchange, listing their indices when asked. Ret
/// 8: how many open offers of the club of `player`'s contract (`exe::contract_manager_get_contract`) offer him in the
/// exchange (list `offer::EXCHANGE_PLAYERS` of the offer, a node with his id), noting the index (`offer::SLOT_INDEX`)
/// in `out` (`exe::llist_add_tail`) if there is one. Offers in state (`offer::STATUS`) 2, 3, 4, 0x10, 0x14 or 0xf with
/// `offer::RESPONSE_ROUND` ≥ 3 do not count. Stops on reaching the number of exchanges recorded (`person_flags()` + 8 ×
/// id + 2); recorded 0 or an id out of range, 0.
/// Original: `TRANSFER_MANAGER::get_exchange_offers_for_player` (0x8c5e40, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_exchange_offers_for_player(manager: usize, player: usize, out: usize) -> u32 {
    let manager = TransferManagerFields(manager);
    if player != 0 && *(player as *const i32) >= *(G_STAFF_COUNT as *const i32) {
        return 0;
    }
    let limit = || *((manager.person_flags() as isize + *(player as *const i32) as isize * 8 + 2) as *const u8) as u32;
    if limit() == 0 {
        return 0; // no swaps marked
    }
    if transfer_manager_contract_club(player) == 0 {
        return 0;
    }
    let club = *(transfer_manager_contract_club(player) as *const u32);
    let mut count = 0u32;
    let mut i = 0;
    while i < (manager.offer_capacity() as i32) {
        let slot = (*(manager.addr() as *const usize) + 4 * i as usize) as *const usize;
        i += 1;
        let offer = *slot;
        if offer == 0 || *((offer + offer::BUYER_CLUB_ID) as *const u32) != club {
            continue;
        }
        let state = *((offer + offer::STATUS) as *const u8);
        if matches!(state, 2 | 3 | 4 | 0x10 | 0x14) || (state == 0xf && *((offer + offer::RESPONSE_ROUND) as *const u8) >= 3) {
            continue;
        }
        let l = Llist(*((offer + offer::EXCHANGE_PLAYERS) as *const usize));
        if !l.is_null() {
            l.set_cursor(((l.head() as u32)) as usize);
            loop {
                let in_the = exe::llist_get_next(*((*slot + offer::EXCHANGE_PLAYERS) as *const usize));
                if in_the == 0 {
                    break;
                }
                if *(in_the as *const u32) == *(player as *const u32) {
                    if out != 0 {
                        exe::llist_add_tail(out, *slot + offer::SLOT_INDEX, 4);
                    }
                    count += 1; // trocas
                    break;
                }
            }
        }
        if count == limit() {
            break;
        }
    }
    count
}

/// Walks a game LLIST from head (+2) and returns each node's data (+0), next at +6.
pub(crate) unsafe fn llist_data_values(l: Llist) -> Vec<usize> {
    let mut v = Vec::new();
    let mut in_the = l.head();
    while in_the != 0 {
        v.push(read_usize(in_the));
        in_the = read_usize(in_the + llist_node::NEXT);
    }
    v
}

/// Person -> club record of their contract (G_CLUB_TABLE + 581 x [contract+4]), contract stored in
/// G_CONTRACT_LOOKUP_RESULT; 0 without.
pub(crate) unsafe fn transfer_manager_contract_club(person: usize) -> usize {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() {
        return 0;
    }
    read_usize(G_CLUB_TABLE).wrapping_add((c.club()).wrapping_mul(club::SIZE))
}

/// Closes (state 4) the contract offers linked to the transfer offer: the target player's and the exchange players'.
/// Stdcall, ret 4: closes (state `contract_offer::STATE` = 4) the contract proposals linked to the offer: that of the
/// target player (`exe::contract_manager_find_contract_offer` with id `target_staff_id()` and club `buyer_club_id()`)
/// and that of each exchange player (list `exchange_players()`, with the club of the target's contract,
/// `exe::contract_manager_get_contract`).
/// Original: `transfer_manager_close_offer_contract_offers` (0x8c6db0, transfer_manager.cpp, stdcall).
pub(crate) unsafe extern "stdcall" fn transfer_manager_close_offer_contract_offers(offer: usize) {
    let offer = Offer(offer);
    let id = offer.target_staff_id();
    let person = read_usize(G_STAFF_TABLE).wrapping_add(id.wrapping_mul(staff::SIZE));
    let club = transfer_manager_contract_club(person);
    let r = exe::contract_manager_find_contract_offer(read_usize(G_CONTRACT_MANAGER), id as u32, offer.buyer_club_id() as u32);
    if r != 0 {
        write_u8(r + contract_offer::STATE, 4);
    }
    let l = offer.exchange_players();
    if l.is_null() {
        return;
    }
    l.set_cursor(((l.head() as u32)) as usize);
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        // without the target’s contract the original reads [0] (crashes); the copy too
        let t = exe::contract_manager_find_contract_offer(read_usize(G_CONTRACT_MANAGER), read_u32(e), core::ptr::read_volatile(club as *const u32));
        if t != 0 {
            write_u8(t + contract_offer::STATE, 4);
        }
        e = exe::llist_get_next(l);
    }
}

/// Port of `queue_free_transfer`: appends a 9-byte record (id, reason, compensation) to the free-transfer queue (+0x92c) via the
/// injected `anexar`; false if the person is on loan.
pub(crate) unsafe fn queue_free_transfer_with(manager: TransferManagerFields, person: usize, reason: u8, compensation: u32, anexar: &mut dyn FnMut(usize, &[u8; 9])) -> bool {
    if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), person) != 0 {
        return false;
    }
    let mut r = [0u8; 9];
    r[..4].copy_from_slice(&read_u32(person).to_le_bytes());
    r[4] = reason;
    r[5..].copy_from_slice(&compensation.to_le_bytes());
    anexar(manager.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE, &r);
    true
}

/// queues the player for a free transfer (id, reason and compensation), refusing players out on loan (error box
/// `transfer_manager.cpp 3046`, nothing queued)
/// Original: `TRANSFER_MANAGER::queue_free_transfer` (0x8c16b0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn queue_free_transfer(manager: usize, person: usize, reason: u8, compensation: u32) {
    let anexar_9: unsafe extern "thiscall" fn(usize, usize, u32) = core::mem::transmute(FN_LLIST_ADD_TAIL);
    if !queue_free_transfer_with(TransferManagerFields(manager), person, reason, compensation, &mut |l, r| anexar_9(l, r.as_ptr() as usize, 9)) {
        show_error_at(TRANSFER_MANAGER_CPP, 0xbe6);
    }
}

/// Counts the open negotiations of the player's club that include him in a part exchange and, if asked, lists the offer
/// indices. Ret 8: goes through the negotiation slots (`.negotiations()`, `.negotiation_capacity()` of them, empty
/// slots skipped) and counts those of the club of the player's contract (`buyer_club_id()`) whose offer (`[manager]` +
/// 4 × `slot_index()`) is still open (states 2, 3, 4, 0x10 and 0x14 not; 0xf only with `response_round()` < 3) and that
/// have the player in the exchange list (`exchange_players()`); with `out`, puts the offer index in it
/// (`exe::llist_add_tail`, 4 bytes). A player outside the database or without a contract: 0.
/// Original: `TRANSFER_MANAGER::get_exchange_negotiations_for_player` (0x8c5fc0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_exchange_negotiations_for_player(manager: usize, person: usize, out: usize) -> i32 {
    let manager = TransferManagerFields(manager);
    if person != 0 && *(person as *const i32) >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    // like `transfer_manager_contract_club`, kept separate so this routine’s mutation does not fall into 0x8c6db0
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), person));
    write_usize(G_CONTRACT_LOOKUP_RESULT, c.addr());
    if c.is_null() {
        return 0;
    }
    let p = read_usize(G_CLUB_TABLE).wrapping_add((c.club()).wrapping_mul(club::SIZE));
    if p == 0 {
        return 0;
    }
    let club = read_u32(p);
    let negotiations = manager.negotiations();
    let mut total = 0;
    let mut i = 0;
    while i < manager.negotiation_capacity() as i32 {
        let neg = Offer(read_usize(negotiations + i as usize * 4));
        i += 1;
        if neg.is_null() || (neg.buyer_club_id() as u32) != club {
            continue;
        }
        let k = neg.slot_index();
        let offer = Offer(read_usize(read_usize(manager.addr()).wrapping_add(k.wrapping_mul(4))));
        if offer.is_null() {
            continue;
        }
        match offer.status() {
            2 | 3 | 4 | 0x10 | 0x14 => continue,
            0xf if offer.response_round() >= 3 => continue,
            _ => {}
        }
        let l = neg.exchange_players();
        if l.is_null() {
            continue;
        }
        l.set_cursor(((l.head() as u32)) as usize);
        let mut e = exe::llist_get_next(l);
        while e != 0 && *(e as *const u32) != read_u32(person) {
            e = exe::llist_get_next(l);
        }
        if e == 0 {
            continue;
        }
        if out != 0 {
            exe::llist_add_tail(out, neg.addr() + offer::SLOT_INDEX, 4);
        }
        total += 1;
    }
    total
}

/// Offers in the vector but not yet in `OFFER_COUNT` (inside `add_transfer_offer`).
static ADDING_OFFER: AtomicUsize = AtomicUsize::new(0);

/// First offer in the manager's vector [this] (count [this+4]) whose target id (+0xc) is `id`, or 0.
pub(crate) unsafe fn offer_for_player(this: TransferManagerFields, id: i32) -> usize {
    let offers = read_usize(this.addr());
    let n = this.offer_capacity() as i32;
    (0..n.max(0) as usize)
        .map(|i| read_usize(offers + 4 * i))
        .find(|&e| e != 0 && *((e + offer::TARGET_STAFF_ID) as *const i32) == id)
        .unwrap_or(0)
}

/// Counts the transfer offers for a player (skipping closed ones unless asked) and may list their indices. Ret 0xc:
/// counts the offers for the person and, with `list`, appends to it (`exe::llist_add_tail`, 4 bytes) the index of each
/// one. Id from `G_STAFF_COUNT` up or no offer: 0. The offer found without its own list (+0) counts 1 (appends
/// `offer::SLOT_INDEX`); with a list, goes through its indices (cursor +0xa restarted from +2) and counts those
/// pointing to offers for the same person. Without `all`, the closed ones are left out (`transfer_offer_closed`,
/// inlined here as in the original).
/// Original: `TRANSFER_MANAGER::get_offers_for_player` (0x8c5cf0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_offers_for_player(this: usize, person: *const i32, list: usize, all: u32) -> u32 {
    // the original reads the id before testing the pointer
    let id = core::ptr::read_volatile(person);
    if !person.is_null() && id >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    // nobody has an offer in for him (an offer being added is in the list before it is counted: then search)
    if id >= 0 && ADDING_OFFER.load(Relaxed) == 0
        && read_u8(TransferManagerFields(this).person_flags().wrapping_add(id as usize * 8) + person_transfer_record::OFFER_COUNT) == 0
    {
        return 0;
    }
    let e = Offer(offer_for_player(TransferManagerFields(this), id));
    if e.is_null() {
        return 0;
    }
    let l = Llist(read_usize(e.addr()));
    if l.is_null() {
        if all == 0 && transfer_offer_closed(e.addr()) != 0 {
            return 0;
        }
        if list != 0 {
            (exe::llist_add_tail(list, e.addr() + offer::SLOT_INDEX, 4) as u32);
        }
        return 1;
    }
    l.set_cursor(((l.head() as u32)) as usize);
    let mut count = 0u32;
    loop {
        let in_the = (exe::llist_get_next(read_usize(e.addr())) as u32) as usize;
        if in_the == 0 {
            break;
        }
        let k = read_usize(in_the);
        let o = Offer(read_usize(read_usize(this).wrapping_add(k.wrapping_mul(4))));
        if o.is_null() || (o.target_staff_id() as i32) != id {
            continue;
        }
        if all == 0 && transfer_offer_closed(o.addr()) != 0 {
            continue;
        }
        if list != 0 {
            (exe::llist_add_tail(list, in_the, 4) as u32);
        }
        count += 1;
    }
    count
}

/// 9-byte entry of the club (id +0) in the shopping list [this+0xdc].
pub(crate) unsafe fn shopping_list_entry(this: usize, club: usize) -> usize {
    (read_i32(club) as usize).wrapping_mul(9).wrapping_add(read_usize(this + shortlist_manager_fields::CLUB_SHORTLISTS))
}

/// Clears bit `bit` of the player's flags (+0x86e) and removes their 13-byte record from the payment list at
/// [manager+lista], shifting the rest down and decrementing the count.
pub(crate) unsafe fn remove_from_payment_list(manager: TransferManagerFields, id: *const i32, bit: u8, list: usize, how_many: usize, key: usize) {
    let marks = (manager.person_flags() as isize + *id as isize * 8) as *mut u8;
    if *marks & bit != 0 {
        *marks -= bit;
    }
    let n = read_i32(manager.addr() + how_many);
    let base = read_usize(manager.addr() + list);
    let Some(i) = (0..n.max(0) as usize).find(|&i| read_i32(base + i * 13 + key) == *id) else {
        return;
    };
    let mut j = i + 1;
    while (j as i32) < read_i32(manager.addr() + how_many) {
        let source = read_usize(manager.addr() + list) + j * 13;
        core::ptr::copy(source as *const u8, (base + (j - 1) * 13) as *mut u8, 13);
        j += 1;
    }
    *((manager.addr() + how_many) as *mut i32) -= 1;
}

/// removes the player's next sale percentage (flag and list record)
/// Original: `TRANSFER_MANAGER::remove_next_sale_percentage` (0x8cb4f0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn remove_next_sale_percentage(manager: usize, id: *const i32) {
    remove_from_payment_list(TransferManagerFields(manager), id, 8, 0x880, 0x888, 9);
}

/// removes the first-team appearance bonus (flag and list record)
/// Original: `TRANSFER_MANAGER::remove_first_team_appearance_money` (0x8cb590, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn remove_first_team_appearance_money(manager: usize, id: *const i32) {
    remove_from_payment_list(TransferManagerFields(manager), id, 2, 0x88c, 0x894, 0);
}

/// removes the international appearance bonus (flag and list record)
/// Original: `TRANSFER_MANAGER::remove_international_team_appearance_money` (0x8cb630, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn remove_international_team_appearance_money(manager: usize, id: *const i32) {
    remove_from_payment_list(TransferManagerFields(manager), id, 4, 0x898, 0x8a0, 0);
}

/// Comparer regions for the payment-list removals: the flags byte, the counter and the whole list.
pub(crate) unsafe fn payment_list_regions(manager: TransferManagerFields, id: *const i32, list: usize, how_many: usize) -> Vec<(usize, usize)> {
    let marks = (manager.person_flags() as isize + *id as isize * 8) as usize;
    let n = read_i32(manager.addr() + how_many).max(0) as usize;
    let mut r = vec![(marks, 1), (manager.addr() + how_many, 4)];
    if n > 0 {
        r.push((read_usize(manager.addr() + list), n * 13));
    }
    r
}

/// Returns the club of the person's agreed contract (clears the flag when the contract is gone). Ret 8: with the agreed
/// contract flag (0x40) of person `*id`, looks for the contract (`agreed_contract_offer` on `G_CONTRACT_MANAGER`):
/// found, writes into `club` (if not null) the contract's club (`G_CLUB_TABLE`, `club::SIZE` bytes per club, by the id
/// `club()`) and returns 1; not found, clears the flag and returns 0.
/// Original: `TRANSFER_MANAGER::get_agreed_contract_club` (0x8c5450, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn get_agreed_contract_club(manager: usize, id: *const i32, club: *mut usize) -> u32 {
    let marks = |g: usize| (read_usize(g + transfer_manager_fields::PERSON_FLAGS) as isize + *id as isize * 8) as *mut u8;
    if *marks(manager) & 0x40 == 0 {
        return 0;
    }
    let contract = Contract(exe::contract_manager_find_agreed_contract_offer(read_usize(G_CONTRACT_MANAGER), *id));
    if contract.is_null() {
        *marks(manager) &= 0xbf;
        return 0;
    }
    if !club.is_null() {
        *club = (read_usize(G_CLUB_TABLE) as isize + (contract.club() as i32) as isize * (club::SIZE as isize)) as usize;
    }
    1
}

/// Address of person *id's 8-byte record in the transfer manager (+0x86e).
pub(crate) unsafe fn staff_flags_entry(manager: TransferManagerFields, id: *const i32) -> usize {
    (manager.person_flags() as isize + *id as isize * 8) as usize
}

/// records the player's national team match in the recent-matches bits
/// Original: `TRANSFER_MANAGER::record_international_appearance` (0x8ce920, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn record_international_appearance(manager: usize, id: *const i32, number: i16) {
    let r = staff_flags_entry(TransferManagerFields(manager), id);
    let bits = (r + person_transfer_record::RECENT_INTERNATIONAL_BITS) as *mut u16;
    let last = (r + person_transfer_record::LAST_INTERNATIONAL_MATCH) as *mut i16;
    let d = number.wrapping_sub(core::ptr::read_unaligned(last));
    for _ in 0..d.max(0) {
        core::ptr::write_unaligned(bits, core::ptr::read_unaligned(bits) << 1);
        *(bits as *mut u8) &= 0xfe;
    }
    *(bits as *mut u8) |= 1;
    core::ptr::write_unaligned(last, number);
}

/// Pointer to person *id's flags byte in the transfer manager (+0x86e, 8 bytes per person).
pub(crate) unsafe fn staff_flags_ptr(manager: TransferManagerFields, id: *const i32) -> *mut u8 {
    (manager.person_flags() as isize + *id as isize * 8) as *mut u8
}

/// sets the person's agreed-contract flag (0x40) in the transfer manager
/// Original: `set_agreed_contract_flag` (0x8c5410, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn set_agreed_contract_flag(manager: usize, id: *const i32) {
    *staff_flags_ptr(TransferManagerFields(manager), id) |= 0x40;
}

/// clears the person's agreed-contract flag
/// Original: `clear_agreed_contract_flag` (0x8c5430, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn clear_agreed_contract_flag(manager: usize, id: *const i32) {
    *staff_flags_ptr(TransferManagerFields(manager), id) &= 0xbf;
}

/// the address of an offer slot (out of range, the table start)
/// Original: `offer_slot` (0x8c61e0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn offer_slot(table: usize, k: i32) -> usize {
    let table = TransferManagerFields(table);
    let base = read_usize(table.addr());
    if k < (table.offer_capacity() as i32) { (base as isize + 4 * k as isize) as usize } else { base }
}

/// Returns the selection limit from the match restriction table (`fill_squad_restrictions`), the first one present: type at +0, count at
/// +5 (and the age at +1 for type 3).
///
/// Ret 8: `get_selection_limit(fixture, out)`: zeroes the 6 bytes of the output, asks for the fixture's 42-byte
/// restrictions table (`fill_squad_restrictions` with 1; `this` is passed straight through) and keeps the first one that exists (≠
/// 0xff): +5 or +3 (type 1), +2 or +0 (type 2), +0x16 with the count in +0x17 (type 3, the age in +1). The type goes in
/// +0 and the count in +5.
/// Original: `get_selection_limit` (0x8cf7e0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_selection_limit(this: usize, fixture: usize, out: *mut u8) {
    core::ptr::write_unaligned(out as *mut u32, 0);
    core::ptr::write_unaligned(out.add(4) as *mut u16, 0);
    let mut t = [0u8; 0x2c];
    exe::transfer_manager_fill_squad_restrictions(this, fixture, t.as_mut_ptr(), 1);
    let (kind, n) = if t[5] != 0xff {
        (1, t[5])
    } else if t[3] != 0xff {
        (1, t[3])
    } else if t[2] != 0xff {
        (2, t[2]) // o 3º limite
    } else if t[0] != 0xff {
        (2, t[0])
    } else if t[0x16] != 0xff {
        *out.add(1) = t[0x16];
        (3, t[0x17])
    } else {
        return;
    };
    *out = kind;
    *out.add(5) = n;
}

/// Finds the person's work permit: with the 0x20 flag of the id in `person_flags()`, the binary search for the permit
/// (0xe-byte entries in `work_permits()`); else 0. Ret 4: `TRANSFER_MANAGER::find_work_permit(person)`: the person's
/// work permit: id outside the `G_STAFF_COUNT` (signed), 0; without flag 0x20 in the id's byte (8 bytes each, in
/// `person_flags()`), 0; otherwise the binary search (bsearch `exe::crt_bsearch`, 0xe-byte records in `work_permits()`,
/// `work_permit_count()` of them, comparison 0x8e55c0) by the id. Null person: reads address 0 as the original.
/// Original: `TRANSFER_MANAGER::find_work_permit` (0x8c7260, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_work_permit(this: usize, person: *const i32) -> usize {
    let this = TransferManagerFields(this);
    let id = core::ptr::read_volatile(person);
    if !person.is_null() && id >= read_usize(G_STAFF_COUNT) as i32 {
        return 0;
    }
    if read_u8(this.person_flags().wrapping_add((id as usize).wrapping_mul(8))) & 0x20 == 0 {
        return 0; // without the permission flag
    }
    let key = id;
    exe::crt_bsearch((&key) as *const i32 as usize, this.work_permits(), (this.work_permit_count()) as usize as u32, 0xe as u32, 0x8e55c0)
}

/// Fills a vacated staff job: the first unemployed person of the club's nation in the wanted job (6, 8, 9, 10; 13 → 6,
/// 15 → 8) joins the club (`database_add_staff_to_club`). Stdcall, ret 8: `fill_vacated_staff_job(club, job)`: the
/// staff vacancy that became free is filled by the first unemployed person of the club's nation in the job sought (6,
/// 8, 9 and 10; 13 looks for 6, 15 looks for 8): `database_add_staff_to_club` with the job (the argument's dword),
/// today's date `G_CURRENT_DATE`, write and without reducing. Null club: the error box (`transfer_manager.cpp 10062`)
/// and nothing else.
/// Original: `fill_vacated_staff_job` (0x8cb6d0, transfer_manager.cpp, stdcall, ret 8).
pub(crate) unsafe extern "stdcall" fn fill_vacated_staff_job(club: usize, job: u32) {
    if club == 0 {
        return show_error_at(TRANSFER_MANAGER_CPP, 0x274e);
    }
    let Some(c) = job_sought_by_slot(job) else { return };
    if let Some(p) = first_unemployed_staff(Club(club), c as u8) {
        exe::database_add_staff_to_club(club, p, c, G_CURRENT_DATE, 1, 0);
    }
}

/// is the person in list `transfer_manager_fields::FREE_TRANSFER_QUEUE`?
/// Original: `person_in_transfer_list` (0x8c1870, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn person_in_transfer_list(t: usize, p: *const i32) -> u32 {
    let t = TransferManagerFields(t);
    let list = Llist(t.addr() + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    list.set_cursor(((t.free_transfer_queue_head() as u32)) as usize);
    loop {
        let e = exe::llist_get_next(list);
        if e == 0 {
            return 0;
        }
        if *p == read_i32(e) {
            return 1;
        }
    }
}

/// The player refuses the terms: the offer returns in 10 days, the bid markers go, his reputation rises if the buyer is
/// more famous; or he leaves the exchange and his value moves to the fee. Ret 0xc:
/// `TRANSFER_MANAGER::handle_player_rejected_terms(person, index, silencioso)`: index outside vector `[this]` (count
/// `offer_capacity()`): the "Error" box (0xf49, 0xf4e). Empty slot: nothing. If the person is the offer's player
/// (`target_staff_id()`): terms refused (`terms_state` = `terms_state::REFUSED`), status 0xf
/// (`offer_status::COLLAPSED`); `response_round` goes up with a human buyer (`exe::human_manager_is_human_club` without
/// holidays) and `offer_type()` ≠ 1, otherwise 3; the bid marks (`clear_bid_markers_for_player`) of the buyer and of
/// the owner of each exchange player are removed; the list manager notes the refusal (`update_staff_status`) if the
/// buyer is the computer; rescheduled in 10 days (`schedule_offer`); resolved with all rivals resolved, bit 0 of the
/// player's 8-byte record (`person_flags()`) is cleared; the contract proposals (`remove_contract_offer`) of the
/// exchange players with the seller are removed. Without `silencioso`: with a buyer more famous than the seller
/// (`club::REPUTATION`), the player's reputation (`player_sheet::CURRENT_REPUTATION` of sheet `player()`) rises by the
/// difference × 0.075 (above 7750 with the sheet below 4750), × 0.05 (above 4250) or × 0.025, up to 10000; the reply
/// news (`exe::transfer_manager_post_contract_response_news`). Otherwise, the person is an exchange player
/// (`exchange_players()`; empty list: box 0x101f): leaves the list (`exe::llist_remove`; the empty list is freed), her
/// value (`calc_player_value`) moves to the price (`fee()`), her 8-byte record loses an offer (+2), the news (without
/// `silencioso`), and the reaction of the computer seller (`ai_respond_to_bid`) and of the buyer
/// (`exe::transfer_manager_review_ai_club_bid`), stopping if the offer became resolved. At the end, the offer goes on
/// (`advance_offer_to_club_approval`).
/// Original: `handle_player_rejected_terms` (0x8c28c0, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn handle_player_rejected_terms(this: usize, person: usize, index: i32, silencioso: u32) {
    let this = TransferManagerFields(this);
    let person = Staff(person);
    if index < 0 {
        return show_error_at(0xa8d514, 0xf49);
    }
    if index >= this.offer_capacity() as i32 {
        return show_error_at(0xa8d514, 0xf4e);
    }
    let slot = || read_usize(this.addr()).wrapping_add(index as usize * 4);
    let o = Offer(read_usize(slot()));
    if o.is_null() {
        return;
    }
    let price = o.fee();
    if read_usize(person.addr()) == o.target_staff_id() {
        o.set_terms_state(terms_state::REFUSED);
        let buyer = friendly_club_by_id(o.buyer_club_id());
        let seller = offer_contract_club(Contract((transfer_manager_main_contract_stored(person.addr())).addr()), true);
        o.set_status(offer_status::COLLAPSED);
        if silencioso == 0 && exe::human_manager_is_human_club(buyer, 1, 1, 0, 0) != 0 && o.offer_type() != 1 {
            o.set_response_round(o.response_round().wrapping_add(1));
        } else {
            o.set_response_round(3);
        }
        let p = staff_records_staff_by_id(o.target_staff_id());
        let owner = offer_contract_club(Contract((transfer_manager_main_contract_stored(p.addr())).addr()), false);
        exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), friendly_club_by_id(o.buyer_club_id()), p);
        let l = o.exchange_players();
        if !l.is_null() {
            transfer_manager_llist_rewind(l);
            loop {
                let y = list_next_item(l.addr());
                if y == 0 {
                    break;
                }
                exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), owner, staff_records_staff_by_id(read_usize(y)));
            }
        }
        if exe::human_manager_is_human_club(buyer, 0, 1, 0, 0) == 0 {
            covered!("cpv_2 refusal noted in the list");
            // the original tests the byte with eax zeroed by the previous query (above, zero)
            (exe::shortlist_manager_update_staff_status(this.shortlist_manager(), person, buyer, 1, (o.job_type() != job_kind::PLAYER) as u32) as usize); // cpv2: the refusal in the list
        }
        covered!("cpv_2 player refusal");
        exe::transfer_manager_schedule_offer(this, o, 0xa, 0); // cpv2: back in 10 days
        if is_offer_resolved(o) {
            let rivais = read_usize(o.addr());
            let mut all = true;
            if rivais != 0 {
                transfer_manager_llist_rewind(Llist(rivais));
                loop {
                    let x = list_next_item(rivais);
                    if x == 0 {
                        break;
                    }
                    if !is_offer_resolved(Offer(read_usize(read_usize(this.addr()) + read_usize(x) * 4))) {
                        all = false;
                        break;
                    }
                }
            }
            if all {
                let m = this.person_flags().wrapping_add(o.target_staff_id() * 8);
                if read_u8(m) & 1 != 0 {
                    write_u8(m, read_u8(m) & 0xfe);
                }
            }
        }
        let l = o.exchange_players();
        if !l.is_null() {
            transfer_manager_llist_rewind(l);
            loop {
                let y = list_next_item(l.addr());
                if y == 0 {
                    break;
                }
                exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), staff_records_staff_by_id(read_usize(y)), seller);
            }
        }
        if silencioso == 0 {
            let sheet = person.player();
            if !buyer.is_null() && seller != 0 && !sheet.is_null() {
                let rc = buyer.reputation();
                let rv = read_i16(seller + club::REPUTATION);
                if rc > rv {
                    let dif = rc.wrapping_sub(rv) as f64;
                    let k = if rc > 0x1e46 && sheet.current_reputation() < 0x128e {
                        read_f64(rdata::F64_0_075)
                    } else if rc > 0x109a {
                        read_f64(rdata::F64_0_05)
                    } else {
                        read_f64(rdata::F64_0_025)
                    };
                    covered!("cpv_2 player injury_word_0c");
                    let sum = ftol(dif * k) as i16; // cpv2: the reputation rises
                    let r = (sheet.addr() + player_sheet::CURRENT_REPUTATION) as *mut i16;
                    core::ptr::write_unaligned(r, core::ptr::read_unaligned(r).wrapping_add(sum));
                    let f2 = person.player();
                    if f2.current_reputation() > 0x2710 {
                        f2.set_current_reputation(0x2710);
                    }
                }
            }
            exe::transfer_manager_post_contract_response_news(this, person, buyer, seller, 4, o, 0, 0, price as u32);
        }
        return exe::transfer_manager_advance_offer_to_club_approval(this, o);
    }
    let swap = o.exchange_players();
    if swap.is_null() {
        show_error_at(0xa8d514, 0x101f);
        return exe::transfer_manager_advance_offer_to_club_approval(this, o);
    }
    transfer_manager_llist_rewind(swap);
    let mut x = list_next_item(swap.addr());
    while x != 0 && read_usize(x) != read_usize(person.addr()) {
        x = list_next_item(swap.addr());
    }
    if x == 0 {
        return exe::transfer_manager_advance_offer_to_club_approval(this, o);
    }
    covered!("cpv_2 player left the exchange");
    let buyer = friendly_club_by_id(o.buyer_club_id());
    let new_price = exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), person, buyer, 0, -1, 0).wrapping_add(o.fee() as i32);
    let seller = offer_contract_club(Contract((transfer_manager_main_contract_stored((staff_records_staff_by_id(o.target_staff_id())).addr())).addr()), false);
    let buyer = friendly_club_by_id(o.buyer_club_id());
    exe::llist_remove(o.exchange_players(), x);
    let l = o.exchange_players();
    if read_u16(l.addr()) == 0 {
        if !l.is_null() {
            exe::drop_llist(l);
            exe::crt_operator_delete(l);
        }
        o.set_exchange_players(Llist(0));
    }
    let m = this.person_flags().wrapping_add(read_usize(person.addr()) * 8 + 2);
    write_u8(m, read_u8(m).wrapping_sub(1));
    if silencioso == 0 {
        exe::transfer_manager_post_contract_response_news(this, person, seller, buyer, 4, o, 0, 0, new_price as u32);
    }
    o.set_fee((new_price) as usize);
    if seller != 0 && exe::human_manager_is_human_club(seller, 0, 1, 0, 0) == 0 {
        exe::transfer_manager_ai_respond_to_bid(this, slot(), 1);
        if is_offer_resolved(o) {
            return;
        }
    }
    if exe::human_manager_is_human_club(buyer, 0, 1, 0, 0) != 0 {
        return exe::transfer_manager_advance_offer_to_club_approval(this, o);
    }
    exe::transfer_manager_review_ai_club_bid(read_usize(G_TRANSFER_MANAGER), slot(), 1);
    if is_offer_resolved(o) {
        return;
    }
    exe::transfer_manager_advance_offer_to_club_approval(this, o);
}

/// Holds offers at window close: completes the approved offers and puts the nation's offers on hold: news if a human is
/// involved, otherwise withdrawn or rejected; for the computer, status 3 and back the next day. Ret 4:
/// `TRANSFER_MANAGER::hold_offers_at_window_close(nation)`: the nation's rules (of the 28 in `[this +
/// transfer_manager_fields::TRANSFER_RULES]`, the one whose `transfer_rules::NATION_ID` equals nation `club::NATION` of
/// the national side `exe::database_get_national_team`; otherwise none). For each offer in vector `[this]` (count
/// `offer_capacity()`): status 0xe completes (`try_complete_offer` at the deadline). Buyer from the nation: not
/// resolved, a player with a sheet (`staff::PLAYER`), without flag `offer::COMPLETION_TIMING` & 0xf, outside status
/// 0x13 and accepted by the rules (virtual `transfer_rules_vtable::CAN_MAKE_OFFER` with the buyer and today; answer 0 =
/// hold): on hold; the waiting news (`exe::transfer_manager_post_offer_on_hold_news`) if the buyer or the seller is
/// human, otherwise withdrawn (`withdraw_transfer_offer`); computer buyer (`exe::human_manager_is_human_club`): status
/// 3 and rescheduled in 1 day. Otherwise, with players in the exchange and a seller from the nation, by the same tests
/// with the seller in the rules: on hold; the news, or refused (`reject_transfer_offer`); and the same rescheduling.
/// Original: `hold_offers_at_window_close` (0x8c4e10, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn hold_offers_at_window_close(this: usize, nation: usize) {
    let this = TransferManagerFields(this);
    let of_nation = read_usize(exe::database_get_national_team(nation) + club::NATION);
    let mut rules = 0usize;
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + 4 * k);
        if read_usize(r + transfer_rules::NATION_ID) == of_nation {
            rules = r;
            break;
        }
    }
    let accepted = |o: usize, club: usize| -> bool {
        if rules == 0 {
            return true;
        }
        let segurar: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32) -> u32 = core::mem::transmute(read_usize(read_usize(rules) + transfer_rules_vtable::CAN_MAKE_OFFER));
        segurar(rules, o, club, G_CURRENT_DATE, 0) == 0
    };
    let mut i = 0usize;
    while (i as i32) < this.offer_capacity() as i32 {
        let slot = read_usize(this.addr()).wrapping_add(i * 4);
        let o = read_usize(slot);
        i += 1;
        if o == 0 {
            continue;
        }
        let st = read_u8(o + offer::STATUS);
        if st == 0xe {
            exe::transfer_manager_try_complete_offer(this, o, 1);
            continue;
        }
        let buyer = friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID));
        if buyer.nation().addr() == nation
            && !is_offer_resolved(Offer(o))
            && read_usize((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr() + staff::PLAYER) != 0
            && read_u8(o + offer::COMPLETION_TIMING) & 0xf == 0
            && st != 0x13
            && accepted(o, buyer.addr())
        {
            put_offer_on_hold(Offer(o));
            let human_sells = || {
                let c = transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr());
                if c.is_null() || c.contract_type() & 0x3f == 5 || friendly_club_by_id(c.club()) == Club(0) {
                    return false;
                }
                let v = offer_contract_club(Contract((transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr())).addr()), true);
                exe::news_club_has_human_manager(read_usize(G_NEWS), v) != 0
            };
            if exe::news_club_has_human_manager(read_usize(G_NEWS), friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID))) != 0 || human_sells() {
                exe::transfer_manager_post_offer_on_hold_news(this, o, nation);
            } else {
                covered!("cpv_3 withdrawn in the window");
                // the slot reread from [this] as in the original
                exe::transfer_manager_withdraw_transfer_offer(this, (read_usize(this.addr()).wrapping_add((i - 1) * 4)) as *mut usize, 0, 0); // cpv3: o comprador retira
            }
            if exe::human_manager_is_human_club(friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID)), 0, 1, 0, 0) == 0 {
                covered!("cpv_3 rescheduled in the window");
                write_u8(o + offer::STATUS, 3); // cpv3: status 3
                exe::transfer_manager_schedule_offer(this, o, 1, 0); // cpv3: back tomorrow
            }
            continue;
        }
        // the others: swap offer whose seller is from the nation
        if read_usize(o + offer::EXCHANGE_PLAYERS) == 0 {
            continue;
        }
        let c = transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr());
        if c.is_null() || friendly_club_by_id(c.club()) == Club(0) {
            continue;
        }
        let seller = Club(offer_contract_club(Contract((transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr())).addr()), false));
        if seller.nation().addr() != nation || is_offer_resolved(Offer(o)) || read_u8(o + offer::STATUS) == 0x13 {
            continue;
        }
        if rules != 0 {
            let owner = offer_contract_club(Contract((transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr())).addr()), false);
            if !accepted(o, owner) {
                continue;
            }
        }
        put_offer_on_hold(Offer(o));
        let human_sells = || {
            let c = transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr());
            if c.is_null() || friendly_club_by_id(c.club()) == Club(0) {
                return false;
            }
            let v = offer_contract_club(Contract((transfer_manager_main_contract_stored((staff_records_staff_by_id(read_usize(o + offer::TARGET_STAFF_ID))).addr())).addr()), false);
            exe::news_club_has_human_manager(read_usize(G_NEWS), v) != 0
        };
        if exe::news_club_has_human_manager(read_usize(G_NEWS), friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID))) != 0 || human_sells() {
            exe::transfer_manager_post_offer_on_hold_news(this, o, nation);
        } else {
            covered!("cpv_3 refused in the window");
            exe::transfer_manager_reject_transfer_offer(this, (read_usize(this.addr()).wrapping_add((i - 1) * 4)) as usize as *mut usize, 0, 0); // cpv3: o vendedor recusa
        }
        if exe::human_manager_is_human_club(friendly_club_by_id(read_usize(o + offer::BUYER_CLUB_ID)), 0, 1, 0, 0) == 0 {
            write_u8(o + offer::STATUS, 3);
            exe::transfer_manager_schedule_offer(this, o, 1, 0);
        }
    }
}

/// Schedules the offer: gives it today's date + days and the day slice (0 to 2, every 3 slices one more day) and puts
/// it in the bucket (days since the base date + start, modulo 50, × 3 + slice) of the +0x18 lists. Ret 0xc:
/// `TRANSFER_MANAGER::schedule_offer(offer, days, slices)`: without a base date (`current_year()` zeroed), it becomes
/// today (`exe::date_operator_3d` of `G_CURRENT_DATE` into `transfer_manager_fields::CURRENT_DATE`) and slice
/// `current_slice` today's (`G_CURRENT_DAY_SLICE`); `days` ≥ 50: the "Error" box (line 0x18b9) and 10 days. The offer
/// gets the date (`offer::DUE_DATE`) and the slice (`due_slice`) of the plan (`vacancy_schedule_plan`) and its
/// `offer::SLOT_INDEX` (4 bytes) goes into the bucket (`exe::llist_add_tail`, which allocates); returns what
/// `exe::llist_add_tail` returns. No SEH, no random draw.
///
/// Fix: an offer that is no longer in the table is left alone (0). The news of a negotiation can be answered at once by
/// the buyer's own assistant with a better bid, which frees the offer the caller still holds; the original then wrote
/// into freed memory. The new bid has its own date.
/// Original: `TRANSFER_MANAGER::schedule_offer` (0x8c6220, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn schedule_offer(this: usize, offer: usize, days: u32, slices: u32) -> u32 {
    let this = TransferManagerFields(this);
    // ponytail: a walk over the table; keep a set of live offers if this ever shows in a profile
    let table = read_usize(this.addr());
    if !(0..this.offer_capacity()).any(|k| read_usize(table + 4 * k) == offer) {
        crate::registro::linha("transfers: an offer replaced by a newer one is not planned again");
        return 0;
    }
    let offer = Offer(offer);
    covered!("cpn_5 schedule offer");
    if this.current_year() == 0 {
        let mut tmp = [0u8; 8];
        exe::date_operator_3d(this.addr() + transfer_manager_fields::CURRENT_DATE, (tmp.as_mut_ptr()) as usize, G_CURRENT_DATE);
        this.set_current_slice(read_u8(G_CURRENT_DAY_SLICE));
    }
    if days as u8 as i8 >= 0x32 {
        show_error_at(0xa8d514, 0x18b9);
    }
    // simplification: the dates are built in the plan on copies (0x54c5b0, 0x54cdb0 and 0x417c10 only read and copy) and written
    // at once; the original writes the date and the slice on each pass of the slice, with the same end
    let (data, fatia, balde) = vacancy_schedule_plan(this, days as u8, slices as u8);
    core::ptr::copy_nonoverlapping(data.as_ptr(), (offer.addr() + offer::DUE_DATE) as *mut u8, 8);
    offer.set_due_slice((fatia) as u8);
    exe::llist_add_tail(balde, offer.addr() + offer::SLOT_INDEX, 4) as u32 
}

/// Returns, of the offers for the player from the club (or flagged) in state 2, the highest
/// (`exe::transfer_offer_get_total_value`); 0 when none. Ret 8:
/// `TRANSFER_MANAGER::find_highest_offer_for_player(player, club)`: with the player's offers flag (byte +1 of the 8 of
/// `person_flags()`), the first record of vector `[this]` (`offer_capacity()` of them) for the player
/// (`target_staff_id()`): without a list (+0), itself if it qualifies; with a list, of the offers (indices into the
/// vector) that qualify, the one with the highest value (`exe::transfer_offer_get_total_value` with 0, 0, 0, 1; the
/// first on a tie). Otherwise 0.
/// Original: `TRANSFER_MANAGER::find_highest_offer_for_player` (0x8cc930, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn find_highest_offer_for_player(this: usize, player: *const u32, club: *const u32) -> usize {
    let this = TransferManagerFields(this);
    let id = *player;
    if read_u8(this.person_flags().wrapping_add((id as usize).wrapping_mul(8)) + 1) == 0 {
        return 0;
    }
    let mut t = 0;
    let mut k = 0i32;
    while k < this.offer_capacity() as i32 {
        let x = Offer(read_usize(read_usize(this.addr()).wrapping_add(k as usize * 4)));
        if !x.is_null() && x.target_staff_id() as u32 == id {
            t = x.addr();
            break;
        }
        k += 1;
    }
    if t == 0 {
        return 0;
    }
    let l = Llist(read_usize(t));
    if l.is_null() {
        return if is_offer_eligible(Offer(t), *club) { t } else { 0 };
    }
    l.set_cursor(l.head());
    let (mut melhor, mut maior) = (0usize, -1i32);
    let mut e = exe::llist_get_next(l);
    while e != 0 {
        let o = read_usize(read_usize(this.addr()).wrapping_add(read_usize(e).wrapping_mul(4)));
        if is_offer_eligible(Offer(o), *club) {
            let v = exe::transfer_offer_get_total_value(o, 0, 0, 0, 1);
            if v > maior { // the first one on a tie
                melhor = o;
                maior = v;
            }
        }
        e = exe::llist_get_next(l);
    }
    melhor
}

/// With the person's flag 4, binary-searches the international appearance fee clause; when not found, clears the flag.
/// Ret 4: `TRANSFER_MANAGER::find_international_appearance_money(p)`, from the person screens (0x884ea2): without the
/// person's flag 4 (`person_flags()` + id × 8), 0. The binary search (`exe::crt_bsearch`: cdecl(key, vector
/// `international_appearance_money()`, count `international_appearance_money_count()`, 0xd, 0x8b4e00)) by the key with
/// the person's id at +0, the only field the comparison reads; found, the record; otherwise flag 4 is cleared and 0.
/// Original: `TRANSFER_MANAGER::find_international_appearance_money` (0x8d0f00, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn find_international_appearance_money(this: usize, p: usize) -> usize {
    let this = TransferManagerFields(this);
    let m = (this.person_flags().wrapping_add(read_usize(p).wrapping_mul(8))) as *mut u8;
    if *m & 4 == 0 {
        return 0;
    }
    let key = [read_usize(p) as u32, 0, 0, 0];
    let r = exe::crt_bsearch((key.as_ptr()) as usize, this.international_appearance_money(), (this.international_appearance_money_count()) as u32, 0xd, 0x8b4e00);
    if r != 0 {
        return r;
    }
    *m = (*m).wrapping_sub(4);
    0
}

/// Pays appearance money: finds the appearance money record (club or national side) and, when the appearances match,
/// posts the news, adds to the totals and the former club receives the amount the current one pays; returns 1 when
/// paid. Ret 0x10: `TRANSFER_MANAGER::pay_appearance_money(player, games, kind, arg)`: with a contract (stored in
/// `G_CONTRACT_LOOKUP_RESULT`) and the person's bonus record (the whole `kind` is passed, as the original pushes it)
/// whose matches (`appearance_clause::GAMES`, signed) are `games` (> 0): gives the news (`post_appearance_money_news`),
/// adds the amount (`appearance_clause::AMOUNT`) to the transfer totals (`add_transfer_totals` on `G_CLUB_RECORDS`,
/// with the current and the former club), the former club (`appearance_clause::CLUB_ID`) receives (`add_players_sold`)
/// and the current one pays (`pay_players_bought`), in signed 64 bits. Returns 1 if it paid.
/// Original: `TRANSFER_MANAGER::pay_appearance_money` (0x8cb340, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn pay_appearance_money(this: usize, player: usize, games: i32, kind: u32, arg: u32) -> u32 {
    let c = shortlist_manager_get_contract_and_store(player);
    if c == 0 || friendly_club_by_id(read_usize(c + contract::CLUB)) == Club(0) {
        return 0;
    }
    let r = appearance_bonus_record(TransferManagerFields(this), player, kind);
    if r == 0 {
        return 0;
    }
    // the original: different matches only continue with −1, which falls into the next test (≤ 0)
    if read_u8(r + appearance_clause::GAMES) as i8 as i32 != games || games <= 0 {
        return 0;
    }
    let receber: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_FINANCE_ADD_PLAYERS_SOLD);
    let pay: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_FINANCE_PAY_PLAYERS_BOUGHT);
    exe::transfer_manager_post_appearance_money_news(this, r, games, kind, arg);
    let f_old = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), friendly_club_by_id(read_usize(r + appearance_clause::CLUB_ID)));
    let c = shortlist_manager_get_contract_and_store(player);
    let f_current = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), if c != 0 { friendly_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) });
    let c = shortlist_manager_get_contract_and_store(player);
    let current = if c != 0 { friendly_club_by_id(read_usize(c + contract::CLUB)) } else { Club(0) };
    let value = read_i32(r + appearance_clause::AMOUNT);
    exe::club_records_add_transfer_totals(read_usize(G_CLUB_RECORDS), value, current, friendly_club_by_id(read_usize(r + appearance_clause::CLUB_ID)));
    covered!("cpp_6 appearances bonus");
    receber(f_old, value as u32, (value >> 31) as u32); // the former club receives
    pay(f_current, value as u32, (value >> 31) as u32);
    1
}

/// the period from the club nation's rules and, with a type 2 contract, moves the end back month by month until it no
/// longer passes the contract end (the start follows); without a contract, expired, too far or before this year: the
/// default year 1972; turned off (DESLIGADAS) from 2026-10-29 to 2026-10-31, when the test criterion changed and the list was emptied: with the detour the career in Rust mode left the reference
/// be54a138 (bisection of batch 251's 39 routines; with `construct_news_item`, the news constructor, the game later crashed in
/// `player_stats_reset_player` on a broken index); the cause (stack residue or a difference in the copy) is not isolated yet; the copy
/// stays in the code and does not run
/// Original: `TRANSFER_MANAGER::get_loan_period` (0x8d0590, transfer_manager.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn transfer_manager_get_loan_period(this: usize, club: usize, a2: u32, player: usize, start_month: *mut i8, start_year: *mut u16, month: *mut i8, year: *mut u16) {
    let this = TransferManagerFields(this);
    let club = Club(club);
    let nation = club.nation().addr();
    let mut rule = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES);
    for k in 0..0x1c {
        let r = read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + k * 4);
        if read_usize(r + transfer_rules::NATION_ID) == nation {
            if r != 0 {
                rule = r;
            }
            break;
        }
    }
    let period: unsafe extern "thiscall" fn(usize, usize, u32, *mut i8, *mut u16, *mut i8, *mut u16, usize) = core::mem::transmute(read_usize(read_usize(rule) + transfer_rules_vtable::GET_LOAN_PERIOD));
    period(rule, club.addr(), a2, start_month, start_year, month, year, player);
    let day = exe::date_get_day_of_month(G_CURRENT_DATE) as i32;
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
    if c.is_null() || c.contract_type() & 0x3f != 2 || is_after_contract_end(read_i16(G_CURRENT_DATE), read_i16(G_CURRENT_DATE_YEAR) as u16, c) {
        *year = default_date_year();
        return;
    }
    if *year as i32 > read_i16(G_CURRENT_DATE_YEAR) as u16 as i32 + 5 {
        *year = default_date_year();
        return;
    }
    // simplification: the original pushes the month and the year in registers with garbage above; 0x549f70 reads the byte and the word
    loop {
        let mut data = [0u8; 8];
        let d = exe::date_date_549f70((data.as_mut_ptr() as usize) as usize as *mut [u16; 4], (day) as i32 as u32, (*month as i32) as i32 as u32, *year as u32, (-1) as i32 as u32);
        if !is_after_contract_end(read_i16(d), read_i16(d + cm_date::YEAR) as u16, c) {
            return;
        }
        covered!("cpo_9 steps back the month");
        let m = (*month).wrapping_sub(1);
        *month = m;
        if m < 0 {
            *year = (*year).wrapping_sub(1);
            *month = 11;
        }
        if *start_year > *year || (*start_year == *year && *start_month > *month) {
            *start_month = *month;
            *start_year = *year;
        }
        if *year < read_i16(G_CURRENT_DATE_YEAR) as u16 {
            *year = default_date_year();
            return;
        }
    }
}

/// Updates the transfer window news: checks each transfer window in the previous, current and next months: on the day,
/// the opening or closing notice; the day after the opening, the notice and the nation's waiting offers; a week before
/// the opening, the notice. Ret 4; SEH frame with no destructor on the normal path (the local dates):
/// `TRANSFER_MANAGER::update_transfer_window_news(today)`, from the transfers' day. The previous, current and next
/// months (`exe::date_get_month`: mov ecx, today -> thiscall, ret 0; the month before January is December of year −1,
/// the one after December is January of year +1), today + 1 week (`exe::date_add_weeks`: push 1; push out; mov ecx,
/// today -> thiscall, ret 8) and yesterday (`exe::date_sub_days`: likewise). For each window of vector
/// `transfer_windows()` (count `transfer_window_count()`, reread): in the first of the three months equal to its own
/// (`transfer_window::MONTH`), its date in that year (`exe::transfer_window_get_date`: push year; push out; mov ecx,
/// window -> thiscall, ret 8; copied through `exe::date_operator_3d`). Today: virtual
/// `transfer_rules_vtable::POST_DEADLINE_NEWS` of the rules of its nation (`[this +
/// transfer_manager_fields::TRANSFER_RULES + 4·(+0)]`: push the dword of the date's year; push code 1, or 3 if the
/// window closes (`transfer_window::CLOSES`), with the high bytes of the same dword; push window -> thiscall, ret 0xc);
/// yesterday and a window that opens: the virtual with 0 and the waiting offers of the rules' nation
/// (`transfer_rules::NATION_ID`; `hold_offers_at_window_close`: push nation; mov ecx, esi -> thiscall, ret 4); a week
/// from now and a window that opens: the virtual with 2.
/// Original: `TRANSFER_MANAGER::update_transfer_window_news` (0x8c6bc0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn update_transfer_window_news(this: usize, today: usize) {
    let this = TransferManagerFields(this);
    let mut years = [0i16; 3];
    let mut d = [0u8; 8];
    let pd = d.as_mut_ptr() as usize;
    exe::date_date_54a110(pd);
    let mut months = [0u8; 3];
    months[0] = exe::date_get_month(today).wrapping_sub(1);
    if (months[0] as i8) < 0 {
        months[0] = 0xb;
        years[0] = -1;
    }
    months[1] = exe::date_get_month(today);
    months[2] = exe::date_get_month(today).wrapping_add(1);
    if (months[2] as i8) > 0xb {
        months[2] = 0;
        years[2] = 1;
    }
    let (mut semana, mut ontem) = ([0u8; 8], [0u8; 8]);
    let (ps, po) = (semana.as_mut_ptr() as usize, ontem.as_mut_ptr() as usize);
    exe::date_add_weeks(today, (ps) as *mut [u8; 8], 1);
    exe::date_sub_days(today, po, 1);
    let mut v = this.transfer_windows();
    let mut i: i32 = 0;
    while i < this.transfer_window_count() as i32 {
        for j in 0..3 {
            let w = read_usize(v);
            if read_u8(w + transfer_window::MONTH) != months[j] {
                continue;
            }
            let year = (years[j] as u16).wrapping_add(read_i16(today + cm_date::YEAR) as u16);
            let (mut t, mut c) = ([0u8; 8], [0u8; 8]);
            let r = exe::transfer_window_get_date(w, t.as_mut_ptr() as usize, year as u32);
            exe::date_operator_3d(pd, c.as_mut_ptr() as usize, r);
            let (hd, ha) = (read_i16(today), read_i16(today + cm_date::YEAR));
            let (dd, da, dw) = (read_i16(pd), read_i16(pd + cm_date::YEAR), read_usize(pd + cm_date::YEAR) as u32);
            let rules = |w: usize| read_usize(this.addr() + transfer_manager_fields::TRANSFER_RULES + (read_u8(w) as i8 as isize * 4) as usize);
            let aviso = |w: usize, code: u32| {
                let rg = rules(w);
                let f: unsafe extern "thiscall" fn(usize, usize, u32, u32) = core::mem::transmute(read_usize(read_usize(rg) + transfer_rules_vtable::POST_DEADLINE_NEWS));
                f(rg, w, code, dw);
            };
            if ha == da && hd == dd {
                let code = if read_u8(w + transfer_window::CLOSES) != 0 { 3 } else { 1 };
                aviso(w, (dw & 0xffff_ff00) | code); // cqc5: the notice of the window day
                break;
            }
            if read_i16(po + cm_date::YEAR) == da && read_i16(po) == dd && read_u8(w + transfer_window::CLOSES) == 0 {
                aviso(w, 0);
                let nation = read_usize(rules(read_usize(v)) + transfer_rules::NATION_ID);
                if nation != 0 {
                    covered!("cqc_5 window open");
                    exe::transfer_manager_hold_offers_at_window_close(this, nation); // cqc5: the pending offers of the window that opened
                }
                break;
            }
            if read_i16(ps + cm_date::YEAR) == da && read_i16(ps) == dd && read_u8(w + transfer_window::CLOSES) == 0 {
                aviso(w, 2);
                break;
            }
        }
        i += 1;
        v += 4;
    }
}

/// Marks that the transfer offer had contract terms offered to the player. Ret 4: marks that offer `k` (not a loan,
/// `offer_type()` ≠ 1) had the terms offered to the player: state `offer::STATUS` becomes 8 if it was 6, otherwise 7.
/// Index outside the list: the error box (`transfer_manager.cpp 3473` below 0, `3478` from `offer_capacity()` on) and
/// nothing else.
/// Original: `TRANSFER_MANAGER::note_terms_offered_to_main_player` (0x8c1f80, transfer_manager.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn note_terms_offered_to_main_player(manager: usize, k: i32) {
    let manager = TransferManagerFields(manager);
    if k < 0 {
        return show_error_at(TRANSFER_MANAGER_CPP, 0xd91);
    }
    if k >= (manager.offer_capacity() as i32) {
        return show_error_at(TRANSFER_MANAGER_CPP, 0xd96);
    }
    let offer = Offer(*((*(manager.addr() as *const usize) as isize + k as isize * 4) as *const usize));
    if !offer.is_null() && offer.offer_type() != 1 {
        let state = (offer.addr() + offer::STATUS) as *mut u8;
        *state = (*state == 6) as u8 + 7;
    }
}

/// Writes the headline or the body of the news that a transfer, a contract or a player exchange is set to complete,
/// with the confirmations, the cancellations or a delay.
///
/// `write_transfer_finalised_news_text(news, full, out)` (the 0xfa5 news of `post_transfer_finalised_news`): slots 0
/// (the person), 1..3 (his name ids), 4 (the buyer), 5 (the seller, −1 none), 6 and 7 (the offer's index and serial),
/// 8 (the fee), 9 (the offer status), 10 (the total value), 11 (the exchange players), 12 (`pre_contract`), 13 (the
/// completion timing), 14 and 15 (the completion day and year), 17 (the job type).
///
/// First, for the human manager of the current slot (`G_SCREEN_RECORDS_MANAGER`), the status is brought up to date
/// unless it is already final (0xe, 3, 0x10, 2, 0x12, 0x11 or −1): the offer at the index (`G_TRANSFER_MANAGER`, an
/// index past the count reads the first) with the same serial gives its status (0: the news keeps its own); a missing
/// offer stores −1. At the manager's club (the buyer): 0x12 and 3 are stored as they are, 0xd, 0xe and 0x13 become
/// 0xd; at the other club: 0x11 and 2 as they are, 0xc, 0xe and 0x13 become 0xc; other statuses store nothing. Storing
/// goes through `News::set_item_slot` (slot 9, into the inbox and into this news item).
///
/// The body: the name (mode 1); the fee text (`news_text_money`) of the total when it is above the fee and there is no
/// pre-contract (with the exchange: 0xa9705c with the number of players, "a player" 0xa97210 or 0xa91ba0 with the
/// number in words, `exe::utils_number_to_words`; without: 0xa97158), otherwise of the fee: without the exchange, a fee
/// above 0 and no pre-contract 0xa96fa8, else with a seller 0xa96f10, else the contract offer 0xa96e98; with the
/// exchange, a fee above 0 0xa96da8, else 0xa96cfc. Then, with a completion timing, the completion date (0xa96ca8,
/// `date_string_no_weekday`) appended. Then by the status: 0xe both clubs confirmed (0xa96c7c with a seller, else the
/// buyer confirmed 0xa96c38); 0xd the buyer confirmed the transfer (0xa96c38 with a seller) or the deal (0xa96bf8);
/// with a seller, 0xc the seller confirmed (0xa96c38; nothing with a pre-contract); 3 the buyer cancelled (0xa96bb4);
/// 2 the seller cancelled (0xa96bb4; nothing without a seller); 0x10 cancelled (0xa96b90); 0x12 the buyer asked for a
/// week's delay (0xa96b3c), 0x11 the seller (0xa96b3c); otherwise nothing; a non-empty sentence is appended. The links
/// to the buyer, the seller (when ≥ 0) and the person (0x7d7) when the names still match.
///
/// The headline: the name (mode 5); a job that is not the plain player job (`exe::database_is_not_plain_player_job`)
/// with a pre-contract "set for role" (0xa96ae4), else with a total value "set to buy" (0xa96a90), else "set to sign"
/// (0xa96a3c); the links to the buyer and to the person.
/// Original: `TRANSFER_MANAGER::write_transfer_finalised_news_text` (0x8da8f0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_finalised_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let mut status = slot(9) as u8;
    let hm = Staff(read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize));
    if !hm.is_null() && ![0xe, 3, 0x10, 2, 0x12, 0x11, 0xff].contains(&status) {
        let index = slot(6) as i32;
        let serial = slot(7);
        let tm = read_usize(G_TRANSFER_MANAGER);
        let arr = read_usize(tm);
        let at = if index < read_i32(tm + 4) { arr.wrapping_add((index as usize).wrapping_mul(4)) } else { arr };
        let o = Offer(read_usize(at));
        let set: unsafe extern "thiscall" fn(usize, usize, u32, u32, i32, usize) = core::mem::transmute(FN_NEWS_SET_ITEM_SLOT); // News::set_item_slot
        let store = |v: u8| set(read_usize(G_NEWS), hm.addr(), read_u32(news + news_item::ID), 9, v as i8 as i32, news);
        if o.is_null() || (o.serial() as u32) != serial {
            store(0xff);
            status = 0xff;
        } else {
            let st = o.status();
            if st != 0 {
                let buyer = club_at(o.buyer_club_id() as i32 as isize).addr();
                let new = if hm.club_job().addr() == buyer {
                    match st { 0x12 | 3 => Some(st), 0xd | 0xe | 0x13 => Some(0xd), _ => None }
                } else {
                    match st { 0x11 | 2 => Some(st), 0xc | 0xe | 0x13 => Some(0xc), _ => None }
                };
                if let Some(v) = new {
                    covered!("gra_11 finalised status stored");
                    store(v);
                    status = v;
                }
            }
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        covered!("gra_11 finalised body");
        let (person, s1, s2, s3, buyer, seller) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
        let (fee, total) = (slot(8) as i32, slot(0xa) as i32);
        let swap = slot(0xb) as u8;
        let pre_contract = slot(0xc) as u8;
        let timing = slot(0xd) as u8;
        let (day, year) = (slot(0xe), slot(0xf));
        let mut money = [0u8; 0x34];
        let mut players = [0u8; 0x34];
        if swap != 0 {
            exe::utils_number_to_words(swap as i8 as i32, money.as_mut_ptr(), 0x32, 1);
            if swap == 1 {
                fmt(players.as_mut_ptr() as usize, 0xa97210); // "a player"
            } else {
                fmt(players.as_mut_ptr() as usize, 0xa91ba0, money.as_ptr() as usize); // "<number> players"
            }
        }
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let c4 = club_at(buyer as i32 as isize).addr();
        let c5 = Club(club_at(seller as i32 as isize).addr());
        let (g4, g5) = (read_i8(c4 + club::SHORT_GENDER_NAME) as i32, (c5.short_gender_name() as i8) as i32);
        let (sn4, sn5) = (c4 + club::SHORT_NAME, c5.addr() + club::SHORT_NAME);
        let (mp, pp) = (money.as_ptr() as usize, players.as_ptr() as usize);
        if total > fee && pre_contract == 0 {
            news_text_money(total as u32, &mut money);
            if swap == 0 {
                fmt(NEWS_TEXT_BUFFER, 0xa97158, g5, g5, 100, g4, g4, sn5, np, sn4, mp);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa9705c, g5, g5, 100, g4, g4, mp, pp, sn5, np, sn4);
            }
        } else {
            news_text_money(fee as u32, &mut money);
            if swap == 0 {
                if fee > 0 && pre_contract == 0 {
                    fmt(NEWS_TEXT_BUFFER, 0xa96fa8, 100, g5, g5, 100, g4, g4, mp, sn5, np, sn4);
                } else if seller as i32 > -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa96f10, g5, g5, 100, g4, g4, sn5, np, sn4); // gra11: the transfer set to complete
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa96e98, 100, g4, g4, np, sn4);
                }
            } else if fee > 0 {
                fmt(NEWS_TEXT_BUFFER, 0xa96da8, g5, g5, 100, g4, g4, mp, pp, sn5, np, sn4);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa96cfc, g5, g5, 100, g4, g4, sn5, np, sn4);
            }
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        if timing != 0 {
            covered!("gra_11 completion date");
            let mut date = [0u8; 8];
            let mut when = [0u8; 0xc8];
            exe::new_date(date.as_mut_ptr() as usize, day, year);
            date_string_no_weekday(date.as_ptr() as usize, when.as_mut_ptr() as usize, 0xc8, 0xff);
            fmt(NEWS_TEXT_BUFFER, 0xa96ca8, 100, when.as_ptr() as usize);
            news_text_append(out, NEWS_TEXT_BUFFER);
        }
        let has_seller = seller as i32 != -1;
        let written = match status {
            0xe => {
                if has_seller { fmt(NEWS_TEXT_BUFFER, 0xa96c7c); } else { fmt(NEWS_TEXT_BUFFER, 0xa96c38, g4, g4, sn4); }
                true
            }
            0xd => {
                if has_seller { fmt(NEWS_TEXT_BUFFER, 0xa96c38, g4, g4, sn4); } else { fmt(NEWS_TEXT_BUFFER, 0xa96bf8, g4, g4, sn4); }
                true
            }
            0xc if has_seller => {
                if pre_contract == 0 { fmt(NEWS_TEXT_BUFFER, 0xa96c38, g5, g5, sn5); }
                pre_contract == 0
            }
            3 => { fmt(NEWS_TEXT_BUFFER, 0xa96bb4, g4, g4, sn4); true }
            2 if has_seller => { fmt(NEWS_TEXT_BUFFER, 0xa96bb4, g5, g5, sn5); true }
            0x10 => { fmt(NEWS_TEXT_BUFFER, 0xa96b90); true }
            0x12 => { fmt(NEWS_TEXT_BUFFER, 0xa96b3c, g4, g4, sn4); true }
            0x11 => { fmt(NEWS_TEXT_BUFFER, 0xa96b3c, g5, g5, sn5); true }
            _ => false,
        };
        if !written {
            write_u8(NEWS_TEXT_BUFFER, 0);
        } else if read_u8(NEWS_TEXT_BUFFER) != 0 {
            news_text_append(out, NEWS_TEXT_BUFFER);
        }
        news_text_link_club(out, buyer); // gra11: the buyer's link in the body
        if has_seller {
            news_text_link_club(out, seller);
        }
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    } else {
        let (person, s1, s2, s3, buyer) = (slot(0), slot(1), slot(2), slot(3), slot(4));
        let total = slot(0xa);
        let pre_contract = slot(0xc) as u8;
        let job = slot(0x11) as u8;
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        let c4 = club_at(buyer as i32 as isize).addr();
        let g4 = read_i8(c4 + club::SHORT_GENDER_NAME) as i32;
        let sn4 = c4 + club::SHORT_NAME;
        if exe::database_is_not_plain_player_job(job as i8) != 0 && pre_contract != 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa96ae4, g4, g4, np, sn4); // "<name> set for <club> role"
        } else if total != 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa96a90, g4, g4, sn4, np); // "<club> set to buy <name>"
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa96a3c, g4, g4, sn4, np); // "<club> set to sign <name>"
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, buyer);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    }
}

/// Comparer for `write_transfer_finalised_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_finalised_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_FINALISED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_finalised_news_text(this, news, full, t), || format!("write_transfer_finalised_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player rejected a contract or a loan, or agreed terms with a
/// buying club.
///
/// `write_contract_response_news_text(news, full, out)` (the 0xfa4 news): slots 0..3 (the player and his name ids), 4
/// (the selling club, −1 none), 5 (the buying club), 6 (the answer: 2 agreed, 3 rejected, 4 rejected with the
/// reasons), 9 (1 a loan), 10 and 11 (the two wages, or fees, compared), 12..15 (a second person and his name ids),
/// 16 (the club he joins instead, −1 none), 17 (6 a loan), 18..21 (an agent and his name ids, mode 1), 22..25 (another
/// person and his name ids, mode 1), 26 (the reason flags), 27 (the interest × 1000, read as a float × 0.001f), 28 (the
/// number of rejected clubs) and 29.. (up to three of those clubs).
///
/// The body (the player's name in mode 1; c4 the selling club, c5 the buying one; "standard" = the selling club's short
/// gender twice, the buying one's twice, the selling club's short name, the name, the buying club's short name;
/// "swapped" = the buying club's gender twice, the selling one's twice, the name, the buying and the selling club's
/// short names):
/// - not agreed (answer ≠ 2) and no other club: answer 3: rejected 0xa9696c (standard), without a selling club
///   0xa968cc; answer 4: without a selling club 0xa96464; a loan: interest < 1.0 "no intention of going on loan"
///   0xa96828, else 0xa96788 (standard); different wages: the money (`news_text_money` of slot 10, 0x64 bytes) and the
///   second person's name (mode 1) in 0xa9663c, the second person's link (0x7d7) added before the text when the names
///   still match; equal wages: with refusal reasons (`refusal_reasons_text`) and interest > 1.25 0xa9657c with them,
///   else 0xa964d8; other answers write nothing (the buffer stays as it was).
/// - agreed or joining another club (16 ≠ −1: that club becomes the buying one and slot 17 = 6 makes it a loan):
///   without a selling club by the flags (0x10 0xa956f8; 0x40 with the other person 0xa9561c; else 0xa955b4); a loan:
///   interest < 5.5 with flag 0x20000 "close proximity" 0xa963a4, else 0xa9630c; otherwise by the flags: 0x10, 8 and
///   0x4000 0xa96210 (swapped); 0x10 and 0x4000 0xa96110; 0x10 and 0x200000 with a European buying club (nation →
///   continent = `KEY_CONTINENT_EUROPE`) 0xa96018; 0x10 or interest > 10.5 0xa95770; 0x4000 and 0x200000 with a
///   European club 0xa95f1c; 0x4000 0xa95e2c; 0x200000 with a European club 0xa95d44; 0x40 with the other person
///   0xa95c44; 0x800 or 4 0xa95814 (swapped); 0x100 with the agent 0xa95b30; 0x40000000 with a wage above 100000, not
///   a loan, by 8 and 0x400 (0xa95a34) or by 0x400 alone (0xa95964); otherwise 0xa958d0.
/// Then the text, the player's link (0x7d7, always), the buying club's and the selling club's (when ≥ 0) links (0x7d5);
/// the rejected clubs (one 0xa95570, two 0xa95510, three 0xa95490, more 0xa953e4 with the number) appended with their
/// links, and the other person's link (0x7d7) when slot 22 ≥ 0.
///
/// The headline (the name in mode 5): not agreed and no other club: a loan 0xa95384, else by the player id mod 3 "snubs"
/// 0xa95334 (0) or "rejects" 0xa952e4; agreed or another club: a loan "set for loan deal" 0xa95244, else by (club id +
/// player id) mod 3 "set for" 0xa95298 (0) or "accepts offer" 0xa951f4; the player's link (always) and the club's.
/// Original: `TRANSFER_MANAGER::write_contract_response_news_text` (0x8d9480, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_contract_response_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let s: [u32; 28] = core::array::from_fn(|k| if (6..9).contains(&k) && k != 6 { 0 } else { slot(k as u32) });
    let (s0, s1, s2, s3, s4) = (s[0], s[1], s[2], s[3], s[4]);
    let mut s5 = s[5];
    let answer = s[6] as u8;
    let s9 = s[9] as u8;
    let (s10, s11, s12, s13, s14, s15, s16) = (s[10] as i32, s[11] as i32, s[12], s[13], s[14], s[15], s[16] as i32);
    let flags = s[26];
    let interest = (s[27] as i32 as f64 * read_f32(rdata::F32_0_001000000047) as f64) as f32 as f64; // f32 = 0.001 (x87, 53 bits, stored as f32)
    let count = slot(0x1c) as u8 as i8;
    let shown = if count > 3 { 3 } else { count };
    let mut clubs = [0usize; 3];
    let mut i = 0i8;
    while i < shown {
        clubs[i as usize] = club_at(exe::newsitem_get_slot(news, (i as u8).wrapping_add(0x1d) as u32) as i32 as isize).addr();
        i += 1;
    }
    let mut agent = [0u8; 0x190];
    let mut other = [0u8; 0x190];
    if s[18] as i32 > -1 {
        exe::database_format_name_from_ids(s[19], s[20], s[21], agent.as_mut_ptr(), 0x190, 1, s[18]);
    }
    if s[22] as i32 > -1 {
        exe::database_format_name_from_ids(s[23], s[24], s[25], other.as_mut_ptr(), 0x190, 1, s[22]);
    }
    let mut reasons = [0u8; 0x190];
    let mut name = [0u8; 0x190];
    let np = name.as_ptr() as usize;
    let player = staff_at(s0 as i32 as isize);
    if full != 0 {
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x190, 1, s0);
        let club = |id: u32| club_at(id as i32 as isize).addr();
        let european = |c: usize| {
            let nation = Nation(read_usize(c + club::NATION));
            if nation.is_null() { return false; }
            let continent = nation.continent();
            continent != 0 && read_u32(continent) == read_u32(KEY_CONTINENT_EUROPE)
        };
        if answer != 2 && s16 == -1 {
            let (c4, c5) = (club(s4), club(s5));
            let (g4, g5) = (read_i8(c4 + club::SHORT_GENDER_NAME) as i32, read_i8(c5 + club::SHORT_GENDER_NAME) as i32);
            let (sn4, sn5) = (c4 + club::SHORT_NAME, c5 + club::SHORT_NAME);
            if answer == 3 {
                if s4 as i32 != -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa9696c, g4, g4, g5, g5, sn4, np, sn5);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa968cc, g5, g5, np, sn5);
                }
            } else if answer == 4 {
                if s4 as i32 == -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa96464, g5, g5, np, sn5);
                } else if s9 == 1 {
                    if interest < read_f64(rdata::F64_1) {
                        fmt(NEWS_TEXT_BUFFER, 0xa96828, g4, g4, g5, g5, sn4, np, sn5);
                    } else {
                        fmt(NEWS_TEXT_BUFFER, 0xa96788, g4, g4, g5, g5, sn4, np, sn5);
                    }
                } else if s10 != s11 {
                    covered!("gra_12 rejected over the money");
                    let mut money = [0u8; 0x64];
                    let amount = exe::cash_get_display_amount(&(s10 as u32), 6);
                    exe::cash_format_money(money.as_mut_ptr() as usize, 0x64, amount, 6);
                    let mut second = [0u8; 0x12c];
                    exe::database_format_name_from_ids(s13, s14, s15, second.as_mut_ptr(), 0x12c, 1, s12);
                    fmt(NEWS_TEXT_BUFFER, 0xa9663c, g4, g4, g5, g5, g4, g4, sn4, np, sn5, sn4, second.as_ptr() as usize, money.as_ptr() as usize);
                    let p12 = staff_at(s12 as i32 as isize);
                    if exe::database_staff_matches_names(p12, s13, s14, s15, 0usize) != 0 {
                        exe::text_add_link(out, second.as_ptr(), 0x7d7, p12);
                    }
                } else if refusal_reasons_text(s4, s5, s[18], s[22], flags, interest, reasons.as_mut_ptr() as usize) != 0
                    && interest > read_f64(rdata::F64_1_25)
                {
                    fmt(NEWS_TEXT_BUFFER, 0xa9657c, g4, g4, g5, g5, sn4, np, sn5, reasons.as_ptr() as usize);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa964d8, g4, g4, g5, g5, sn4, np, sn5);
                }
            }
        } else {
            // the loan byte: slot 9, or with another club (slot 16) whether slot 17 is 6
            let b13 = if s16 != -1 {
                s5 = s16 as u32;
                (s[17] as u8 == 6) as u8
            } else {
                s9
            };
            let (c4, c5) = (club(s4), club(s5));
            let (g4, g5) = (read_i8(c4 + club::SHORT_GENDER_NAME) as i32, read_i8(c5 + club::SHORT_GENDER_NAME) as i32);
            let (sn4, sn5) = (c4 + club::SHORT_NAME, c5 + club::SHORT_NAME);
            let standard = |t: usize| { fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, sn4, np, sn5); };
            let swapped = |t: usize| { fmt(NEWS_TEXT_BUFFER, t, g5, g5, g4, g4, np, sn5, sn4); };
            if s4 as i32 == -1 {
                if flags as u8 & 0x10 != 0 {
                    fmt(NEWS_TEXT_BUFFER, 0xa956f8, g5, g5, np, sn5);
                } else if flags as u8 & 0x40 != 0 && s[22] as i32 > -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa9561c, g5, g5, 100, np, sn5, other.as_ptr() as usize);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa955b4, g5, g5, np, sn5);
                }
            } else if b13 == 1 {
                if interest < read_f64(rdata::F64_5_5) && flags & 0x20000 != 0 {
                    standard(0xa963a4);
                } else {
                    standard(0xa9630c);
                }
            } else {
                covered!("gra_12 agreed terms");
                let f10 = flags & 0x10 != 0;
                if f10 && flags & 8 != 0 && flags & 0x4000 != 0 {
                    swapped(0xa96210);
                } else if f10 && flags & 0x4000 != 0 {
                    standard(0xa96110);
                } else if f10 && flags & 0x200000 != 0 && european(c5) {
                    standard(0xa96018);
                } else if f10 || interest > read_f64(rdata::F64_10_5) {
                    standard(0xa95770);
                } else if flags & 0x4000 != 0 && flags & 0x200000 != 0 && european(c5) {
                    fmt(NEWS_TEXT_BUFFER, 0xa95f1c, g4, g4, 100, 100, g5, g5, sn4, np, sn5);
                } else if flags & 0x4000 != 0 {
                    standard(0xa95e2c);
                } else if flags & 0x200000 != 0 && european(c5) {
                    standard(0xa95d44);
                } else if flags & 0x40 != 0 && s[22] as i32 > -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa95c44, g4, g4, g5, g5, 100, sn4, np, sn5, other.as_ptr() as usize);
                } else if flags & 0x800 != 0 || flags & 4 != 0 {
                    swapped(0xa95814);
                } else if flags & 0x100 != 0 && s[18] as i32 > -1 {
                    fmt(NEWS_TEXT_BUFFER, 0xa95b30, g5, g5, g4, g4, np, sn5, sn4, agent.as_ptr() as usize);
                } else if flags & 0x40000000 != 0 && (s11 > 100000 || s10 > 100000) && b13 == 0 && flags & 0x400 != 0 {
                    swapped(if flags & 8 != 0 { 0xa95a34 } else { 0xa95964 });
                } else {
                    standard(0xa958d0); // gra12: the plain agreed terms
                }
            }
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, name.as_ptr(), 0x7d7, player);
        let c5 = club(s5);
        exe::text_add_link(out, (c5 + club::SHORT_NAME) as *const u8, 0x7d5, c5);
        if s4 as i32 != -1 {
            news_text_link_club(out, s4);
        }
        let sentence = match count {
            1 => {
                let c = clubs[0];
                let g = read_i8(c + club::SHORT_GENDER_NAME) as i32;
                fmt(NEWS_TEXT_BUFFER, 0xa95570, g, g, c + club::SHORT_NAME);
                true
            }
            2 => {
                let (c0, c1) = (clubs[0], clubs[1]);
                let (g0, g1) = (read_i8(c0 + club::SHORT_GENDER_NAME) as i32, read_i8(c1 + club::SHORT_GENDER_NAME) as i32);
                fmt(NEWS_TEXT_BUFFER, 0xa95510, g0, g0, g1, g1, c0 + club::SHORT_NAME, c1 + club::SHORT_NAME);
                true
            }
            n if n >= 3 => {
                let [c0, c1, c2] = clubs;
                let g = |c: usize| read_i8(c + club::SHORT_GENDER_NAME) as i32;
                let (g0, g1, g2) = (g(c0), g(c1), g(c2));
                let (n0, n1, n2) = (c0 + club::SHORT_NAME, c1 + club::SHORT_NAME, c2 + club::SHORT_NAME);
                if n == 3 {
                    fmt(NEWS_TEXT_BUFFER, 0xa95490, g0, g0, g1, g1, g2, g2, n0, n1, n2);
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa953e4, g0, g0, g1, g1, g2, g2, n as i32, n0, n1, n2);
                }
                true
            }
            _ => false,
        };
        if sentence {
            covered!("gra_12 rejected clubs");
            news_text_append(out, NEWS_TEXT_BUFFER);
            for &c in clubs.iter().take(shown.max(0) as usize) {
                exe::text_add_link(out, (c + club::SHORT_NAME) as *const u8, 0x7d5, c);
            }
        }
        if s[22] as i32 > -1 {
            exe::text_add_link(out, other.as_ptr(), 0x7d7, staff_at(s[22] as i32 as isize));
        }
    } else {
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x190, 5, s0);
        let t;
        if answer != 2 && s16 == -1 {
            t = if s9 == 1 {
                0xa95384 // "<name> rejects loan offer from <club>"
            } else if (s0 as i32) % 3 == 0 {
                0xa95334 // "<name> snubs <club>"
            } else {
                0xa952e4 // "<name> rejects <club>"
            };
        } else {
            let on_loan = if s16 != -1 {
                s5 = s16 as u32;
                s[17] as u8 == 6
            } else {
                s9 == 1
            };
            t = if on_loan {
                0xa95244 // "<name> set for <club> loan deal"
            } else if (s5 as i32).wrapping_add(s0 as i32) % 3 == 0 {
                0xa95298 // "<name> set for <club>"
            } else {
                0xa951f4 // "<name> accepts <club> offer"
            };
        }
        let c = club_at(s5 as i32 as isize).addr();
        let g = read_i8(c + club::SHORT_GENDER_NAME) as i32;
        fmt(NEWS_TEXT_BUFFER, t, g, g, np, c + club::SHORT_NAME);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        exe::text_add_link(out, name.as_ptr(), 0x7d7, player);
        exe::text_add_link(out, (c + club::SHORT_NAME) as *const u8, 0x7d5, c);
    }
}

/// Comparer for `write_contract_response_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_contract_response_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CONTRACT_RESPONSE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_contract_response_news_text(this, news, full, t), || format!("write_contract_response_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club signed or appointed a person, for a fee, on a free
/// transfer or in a player swap.
///
/// `write_transfer_completed_news_text(news, full, out)` (the 0xfa8 news). The body: slots 0..3 (the person and his
/// name ids, mode 1), 4 (the buying club, always linked), 5 (the selling club, −1 none), 6 (the fee), 9 (a pending
/// move: 0 the move is done), 10 and 11 (the joining day and year), 12 (the job), 13 (the appearance fee clause), 14
/// (the swapped players); from slot 15 on, read in turn: four slots per swapped player for up to three of them (the
/// person and his three name ids; their names, mode 1, joined as "A", "A and B" (0xa91c40), "A, B and C" (0xa91bc0)
/// or, for more, the number in words, "<n> players" 0xa91ba0), then the kind of move (0 / 1 / other), then a flag
/// that, when not 0, brings two more slots (the strengths and the positions: `exe::write_position_name` then
/// `exe::write_player_description` (person, positions, strengths, 0xc8, the gender of the position, 1) give the player
/// type and its gender; without the flag the "gender" is the slot counter, as in the original).
///
/// - A pending move (slot 9 ≠ 0) of a job that is not the plain player's (`exe::database_is_not_plain_player_job`):
///   the job name (`exe::database_get_job_name`, long form, lower case, with its gender) and, with a joining year, the
///   joining date (`exe::new_date`, `exe::date_get_long_date_string`): appointed from another club 0xa98d20 or not
///   0xa98c64; without the year: 0xa98bcc / 0xa98b58.
/// - A pending move of a player with no fee: with a joining year (the date), from another club by the kind: 0
///   "snapped up" 0xa9882c, 1 "agreed to sign" 0xa98948, other "signed from" 0xa98a6c; with no other club: 0xa985e8,
///   0xa986c8, 0xa98780; without the year, from another club: 0xa983d4, 0xa98490, 0xa9855c; with no other club:
///   0xa98240, 0xa982d4, 0xa9836c.
/// - Otherwise (the move done, or a fee): the fee text (`news_text_money`); without swapped players and a fee above 0
///   by the kind 0xa98028, 0xa980c8, 0xa981a4; with no fee as the no-year texts above; with swapped players and a fee
///   0xa97d30, 0xa97e30, 0xa97f54; with no fee 0xa97aac, 0xa97b94, 0xa97c64.
/// Then the text and the links of the two clubs; with the appearance clause, the fee text of fee + clause is appended
/// ("may be increased" 0xa97a54 with a fee, "a fee may be payable" 0xa97a00 without) unless it equals the fee text
/// (a defect of the original: on the paths that never wrote the fee text it compares with whatever the stack held;
/// the copy compares with an empty text); the person's link (0x7d7) and the swapped players' links (for 1..3 of them)
/// when the names still match.
///
/// The headline: slots 0..4 and 15 (the name in mode 5); by (slot 15 × club + person) mod 4 (C remainder): 0 "get"
/// 0xa978cc, 1 "moves to" 0xa97914, 2 "seal deal" 0xa97968, otherwise "sign" 0xa979b8; the club's link and the
/// person's (when the names still match).
/// Original: `TRANSFER_MANAGER::write_transfer_completed_news_text` (0x8dc370, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_completed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (s0, s1, s2, s3, s4) = (slot(0), slot(1), slot(2), slot(3), slot(4));
        let s15 = slot(0xf) as u8 as i8 as i32;
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x12c, 5, s0);
        let c = club_at(s4 as i32 as isize).addr();
        let g = read_i8(c + club::SHORT_GENDER_NAME) as i32;
        let sn = c + club::SHORT_NAME;
        match s15.wrapping_mul(s4 as i32).wrapping_add(s0 as i32) % 4 {
            0 => { fmt(NEWS_TEXT_BUFFER, 0xa978cc, g, g, sn, np); } // "<club> get <name>"
            1 => { fmt(NEWS_TEXT_BUFFER, 0xa97914, 100, g, g, np, sn); } // "<name> moves to <club>"
            2 => { fmt(NEWS_TEXT_BUFFER, 0xa97968, g, g, 3, sn, np); } // "<club> seal <name> deal"
            _ => { fmt(NEWS_TEXT_BUFFER, 0xa979b8, g, g, sn, np); } // "<club> sign <name>"
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s4);
        news_text_link_person(out, &name, s0, s1, s2, s3, 0x7d7);
        return;
    }
    covered!("gra_13 completed body");
    let mut kind_text = [0u8; 0xc8]; // the player type (write_player_description)
    let mut players = [0u8; 0x190];
    let (s0, s1, s2, s3, buyer, seller, fee) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5), slot(6) as i32);
    let pending = slot(9) as u8;
    let (day, year) = (slot(0xa), slot(0xb));
    let job = slot(0xc) as u8;
    let clause = slot(0xd);
    let swaps = slot(0xe) as u8 as i8;
    let mut counter: u8 = 0xf;
    let mut next = || { let k = counter; counter = counter.wrapping_add(1); exe::newsitem_get_slot(news, k as u32) };
    let mut swap_names = [[0u8; 0x12c]; 3];
    let mut swap_ids = [[0u32; 4]; 3]; // the person and his three name ids
    if swaps != 0 {
        let shown = if swaps < 3 { swaps } else { 3 };
        let mut i = 0i8;
        while i < shown {
            let ids = [next(), next(), next(), next()];
            swap_ids[i as usize] = ids;
            exe::database_format_name_from_ids(ids[1], ids[2], ids[3], swap_names[i as usize].as_mut_ptr(), 0x12c, 1, ids[0]);
            i += 1;
        }
        let pp = players.as_mut_ptr() as usize;
        match swaps {
            1 => players[..0x12c].copy_from_slice(&swap_names[0]),
            2 => { fmt(pp, 0xa91c40, swap_names[0].as_ptr() as usize, swap_names[1].as_ptr() as usize); }
            3 => { fmt(pp, 0xa91bc0, swap_names[0].as_ptr() as usize, swap_names[1].as_ptr() as usize, swap_names[2].as_ptr() as usize); }
            _ => {
                let mut words = [0u8; 0x34];
                exe::utils_number_to_words(swaps as i32, words.as_mut_ptr(), 0x32, 1);
                fmt(pp, 0xa91ba0, words.as_ptr() as usize); // "<number> players"
            }
        }
    }
    let kind = next() as u8 as i8;
    // the player type's gender, or without one the slot counter (as in the original)
    let type_gender;
    if next() != 0 {
        let strengths = exe::newsitem_get_slot(news, counter as u32);
        counter = counter.wrapping_add(1);
        let positions = exe::newsitem_get_slot(news, counter as u32);
        let position_gender = exe::write_position_name(positions, kind_text.as_mut_ptr() as usize, 0xc8, 1);
        type_gender = exe::write_player_description(s0 as i32, positions, strengths, kind_text.as_mut_ptr() as usize, 0xc8, position_gender as u32, 1);
    } else {
        type_gender = counter;
    }
    exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x12c, 1, s0);
    let c4 = club_at(buyer as i32 as isize).addr();
    let c5 = club_at(seller as i32 as isize).addr();
    // a porting defect, as in `write_offer_made_news_text`: with no selling club (-1) the gender was read 0x245 bytes
    // before the club table, which in the standalone exe is unmapped (the crash of 18/12/2026, a free transfer's
    // completed news); it is read only when there is a seller, the only case that uses it
    let g4 = read_i8(c4 + club::SHORT_GENDER_NAME) as i32;
    let g5 = if seller as i32 > -1 { read_i8(c5 + club::SHORT_GENDER_NAME) as i32 } else { 0 };
    let (sn4, sn5) = (c4 + club::SHORT_NAME, c5 + club::SHORT_NAME);
    let n = type_gender as i8 as i32;
    let kt = kind_text.as_ptr() as usize;
    let has_seller = seller as i32 > -1;
    let mut money = [0u8; 0x34];
    let mp = money.as_ptr() as usize;
    let pl = players.as_ptr() as usize;
    let with_date = year as u16 != 0;
    let mut when = [0u8; 0xc8];
    let wp = when.as_ptr() as usize;
    let long_date = |when: &mut [u8; 0xc8]| {
        let mut date = [0u8; 8];
        exe::new_date(date.as_mut_ptr() as usize, day, year);
        exe::date_get_long_date_string(date.as_ptr() as usize, when.as_mut_ptr() as usize, 0xc8, 0xff);
    };
    // the "no year" texts of a player with no fee, shared with the done move without swaps
    let free_in_the_year = |kind: i8| {
        if has_seller {
            match kind {
                0 => { fmt(NEWS_TEXT_BUFFER, 0xa983d4, g4, g4, n, n, g5, g5, sn4, kt, np, sn5); }
                1 => { fmt(NEWS_TEXT_BUFFER, 0xa98490, g4, g4, n, n, g5, g5, sn4, kt, np, sn5); }
                _ => { fmt(NEWS_TEXT_BUFFER, 0xa9855c, g4, g4, g5, g5, sn4, np, sn5); }
            }
        } else {
            match kind {
                0 => { fmt(NEWS_TEXT_BUFFER, 0xa98240, g4, g4, n, n, sn4, kt, np); }
                1 => { fmt(NEWS_TEXT_BUFFER, 0xa982d4, g4, g4, n, n, sn4, kt, np); }
                _ => { fmt(NEWS_TEXT_BUFFER, 0xa9836c, g4, g4, sn4, np); }
            }
        }
    };
    let not_plain = exe::database_is_not_plain_player_job(job as i8) != 0;
    if pending != 0 && not_plain {
        covered!("gra_13 appointment");
        let mut job_gender = pending as i8;
        if with_date {
            long_date(&mut when);
        }
        let r = exe::database_get_job_name(job as u32, 0, 0, &mut job_gender);
        let jg = job_gender as i32;
        match (with_date, has_seller) {
            (true, true) => { fmt(NEWS_TEXT_BUFFER, 0xa98d20, g4, g4, g5, g5, jg, jg, g4, g4, 100, sn4, sn5, np, r, sn4, wp); }
            (true, false) => { fmt(NEWS_TEXT_BUFFER, 0xa98c64, g4, g4, jg, jg, 100, sn4, np, r, wp); }
            (false, true) => { fmt(NEWS_TEXT_BUFFER, 0xa98bcc, g4, g4, g5, g5, jg, jg, sn4, sn5, np, r); }
            (false, false) => { fmt(NEWS_TEXT_BUFFER, 0xa98b58, g4, g4, jg, jg, sn4, np, r); }
        }
    } else if pending != 0 && fee == 0 {
        covered!("gra_13 free transfer");
        if with_date {
            long_date(&mut when);
            if has_seller {
                match kind {
                    0 => { fmt(NEWS_TEXT_BUFFER, 0xa9882c, g4, g4, n, n, g5, g5, g4, g4, 100, sn4, kt, np, sn5, sn4, wp); }
                    1 => { fmt(NEWS_TEXT_BUFFER, 0xa98948, g4, g4, g5, g5, n, n, g4, g4, 100, sn4, sn5, kt, np, sn4, wp); }
                    _ => { fmt(NEWS_TEXT_BUFFER, 0xa98a6c, g4, g4, g5, g5, g4, g4, 100, sn4, np, sn5, sn4, wp); }
                }
            } else {
                match kind {
                    0 => { fmt(NEWS_TEXT_BUFFER, 0xa985e8, g4, g4, n, n, 100, sn4, kt, np, wp); }
                    1 => { fmt(NEWS_TEXT_BUFFER, 0xa986c8, g4, g4, 100, np, sn4, wp); }
                    _ => { fmt(NEWS_TEXT_BUFFER, 0xa98780, g4, g4, 100, sn4, np, wp); }
                }
            }
        } else {
            free_in_the_year(kind);
        }
    } else {
        news_text_money(fee as u32, &mut money);
        if swaps == 0 {
            if fee > 0 {
                match kind {
                    0 => { fmt(NEWS_TEXT_BUFFER, 0xa98028, g4, g4, g5, g5, sn4, sn5, np, mp); }
                    1 => { fmt(NEWS_TEXT_BUFFER, 0xa980c8, g4, g4, g5, g5, n, n, sn4, sn5, kt, np, mp); }
                    _ => { fmt(NEWS_TEXT_BUFFER, 0xa981a4, g4, g4, g5, g5, sn4, np, sn5, mp); } // gra13: signed for a fee
                }
            } else {
                free_in_the_year(kind);
            }
        } else if fee > 0 {
            match kind {
                0 => { fmt(NEWS_TEXT_BUFFER, 0xa97d30, g4, g4, n, n, g5, g5, sn4, kt, np, sn5, mp, pl); }
                1 => { fmt(NEWS_TEXT_BUFFER, 0xa97e30, g4, g4, g5, g5, n, n, sn4, sn5, kt, np, mp, pl); }
                _ => { fmt(NEWS_TEXT_BUFFER, 0xa97f54, g4, g4, g5, g5, sn4, np, sn5, mp, pl); }
            }
        } else {
            match kind {
                0 => { fmt(NEWS_TEXT_BUFFER, 0xa97aac, g4, g4, g5, g5, n, n, sn4, sn5, kt, np, pl); }
                1 => { fmt(NEWS_TEXT_BUFFER, 0xa97b94, g4, g4, g5, g5, sn4, np, sn5, pl); }
                _ => { fmt(NEWS_TEXT_BUFFER, 0xa97c64, g4, g4, g5, g5, sn4, np, sn5, pl); }
            }
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, buyer);
    if seller as i32 != -1 {
        news_text_link_club(out, seller);
    }
    if clause != 0 {
        let mut total = [0u8; 0x34];
        news_text_money(clause.wrapping_add(fee as u32), &mut total);
        let same = money.iter().position(|&b| b == 0).map(|e| &money[..e]) == total.iter().position(|&b| b == 0).map(|e| &total[..e]);
        if !same {
            covered!("gra_13 appearance clause");
            if fee != 0 {
                fmt(NEWS_TEXT_BUFFER, 0xa97a54, total.as_ptr() as usize); // "The fee may be increased to ..."
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa97a00, total.as_ptr() as usize); // "A fee of ... may be payable ..."
            }
            news_text_append(out, NEWS_TEXT_BUFFER);
        }
    }
    news_text_link_person(out, &name, s0, s1, s2, s3, 0x7d7);
    if swaps > 0 && swaps <= 3 {
        for i in 0..swaps as usize {
            let [id, a, b, c] = swap_ids[i];
            let person = staff_at(id as i32 as isize);
            if exe::database_staff_matches_names(person, a, b, c, 0usize) != 0 {
                exe::text_add_link(out, swap_names[i].as_ptr(), 0x7d7, person);
            }
        }
    }
}

/// Comparer for `write_transfer_completed_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_completed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_COMPLETED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_completed_news_text(this, news, full, t), || format!("write_transfer_completed_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club offered a fee, players, a contract or a job for a person.
///
/// `write_offer_made_news_text(news, full, out)` (the 0xfa0 news). First the offer status (slot 9): when it is 0, the
/// offer at the index of slot 6 (an index past the count reads the first) with the serial of slot 7 gives its status
/// (`offer::STATUS`, when not 0), stored back through `News::set_item_slot` (slot 9, into the inbox of the human
/// manager of the current slot, even when there is none, and into this news item).
///
/// The body: slots 0..3 (the person and his name ids, mode 1), 4 (the bidding club: its long name and gender, always
/// linked by the long name), 5 (the selling club, −1 none), 8 (the fee), 10 (the total value), 11 (a contract offer),
/// 12 and 13 (the start day and year), 14 (the kind: 1, 2, 3 and 5), 15 (the contract kind: 1 and 3), 16 (the flags:
/// 1 and 2), 17 (a third club), 18 (the job), 23 (the swapped players); from slot 24 on, four slots per swapped player
/// for up to three of them (their names, mode 1, joined as in the other transfer texts) and then the job slot (read
/// without advancing). "The seller is someone else" = the selling club exists and its manager (`club::MANAGER`) is
/// not the human manager of the current slot.
/// - A contract offer (slot 11): the job name (`exe::database_get_job_name`, with its gender); a job that is not the
///   plain player's with a name: 0xa91afc with the seller or 0xa91a80; otherwise by the seller: contract kind 1 or 3
///   0xa91668 (someone else) / 0xa91314; with a start year (the long date of slots 12 and 13) by the kind 3 (0xa91980
///   / 0xa91590), 5 (0xa91870 / 0xa914a8) or other (0xa91794 / 0xa913f4); without the year 0xa91708 / 0xa91390.
/// - A transfer with the total above the fee: the two money texts (`news_text_money`); without swapped players, the
///   seller someone else: kind 1 0xa91260, 2 0xa911b4, else by the flags (1 and 3 with a third club 0xa910ec with the
///   fee, without 0xa9101c; otherwise 0xa90d98 with the total); not someone else: 1 0xa90f8c, 2 0xa90f08, else by the
///   flags (1 and 2: a third club 0xa910ec, else 0xa90e3c with the fee; 2 alone 0xa90e3c; otherwise 0xa90d98); with
///   swapped players: 0xa90ca8, 0xa90bc4, 0xa90ae4 (someone else) / 0xa90a1c, 0xa9095c, 0xa908a0.
/// - Otherwise (the fee text): without swapped players and a fee above 0, someone else: 1 0xa907f0, 2 0xa90748, else
///   flags 1 and 2 (a third club 0xa90674, else 0xa905b0), flag 1 with a third club and a fee of at least 500000
///   0xa910ec, flag 2 0xa905b0, otherwise 0xa9050c; not someone else: 0xa90480, 0xa903fc, 0xa90380; no fee: 0xa902f0,
///   0xa90268, 0xa901e4 / 0xa90178, 0xa90114, 0xa900b4; with swapped players and a fee: 0xa8ffc8, 0xa8fee4, 0xa8fe08 /
///   0xa8fd40, 0xa8fc84, 0xa8fbcc; with no fee: 0xa8faf4, 0xa8fa28, 0xa8f960 / 0xa8f8b0, 0xa8f808, 0xa8f764.
/// Then the text; a contract offer with a fee: the compensation due to the seller (0xa8f6ec); otherwise by the status
/// the seller's sentence (1 0xa8f6a0, 5 0xa8f660, 2 0xa8f620, 0x11 0xa8f5d4, else nothing); a non-empty sentence is
/// appended. The links: the bidding club (long name), the seller (short name, when ≥ 0), the person and the swapped
/// players (0x7d7, for 1..3 of them) when the names still match.
///
/// The headline: "transfer bid for" (0xa8f578) with the club of slot 4 and the name (mode 5); its link and the
/// person's.
/// Original: `TRANSFER_MANAGER::write_offer_made_news_text` (0x8d3520, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_made_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let hm = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
    let mut status = slot(9) as u8;
    if status == 0 {
        let index = slot(6) as i32;
        let serial = slot(7);
        let tm = read_usize(G_TRANSFER_MANAGER);
        let arr = read_usize(tm);
        let at = if index < read_i32(tm + 4) { arr.wrapping_add((index as usize).wrapping_mul(4)) } else { arr };
        let o = Offer(read_usize(at));
        if !o.is_null() && (o.serial() as u32) == serial && o.status() != 0 {
            covered!("gra_14 offer status stored");
            status = o.status();
            let set: unsafe extern "thiscall" fn(usize, usize, u32, u32, i32, usize) = core::mem::transmute(FN_NEWS_SET_ITEM_SLOT); // News::set_item_slot
            let hm2 = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
            set(read_usize(G_NEWS), hm2, read_u32(news + news_item::ID), 9, status as i8 as i32, news);
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (s0, s1, s2, s3, s4) = (slot(0), slot(1), slot(2), slot(3), slot(4));
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x12c, 5, s0);
        let c = club_at(s4 as i32 as isize).addr();
        let g = read_i8(c + club::SHORT_GENDER_NAME) as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa8f578, g, g, c + club::SHORT_NAME, np); // "<club> transfer bid for <name>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s4);
        news_text_link_person(out, &name, s0, s1, s2, s3, 0x7d7);
        return;
    }
    covered!("gra_14 offer body");
    let mut players = [0u8; 0x190];
    let (s0, s1, s2, s3, bidder, seller) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let fee = slot(8) as i32;
    let total = slot(0xa) as i32;
    let contract = slot(0xb) as u8;
    let (day, year) = (slot(0xc), slot(0xd));
    let kind = slot(0xe) as u8;
    let contract_kind = slot(0xf) as u8;
    let flags = slot(0x10) as u8;
    let third = slot(0x11) as i32;
    let _job_slot = slot(0x12) as u8;
    let swaps = slot(0x17) as u8 as i8;
    let someone_else = if seller as i32 != -1 {
        let m = read_usize(club_at(seller as i32 as isize).addr() + club::MANAGER);
        m == 0 || m != hm
    } else {
        false
    };
    let mut counter: u8 = 0x18;
    let mut swap_names = [[0u8; 0x12c]; 3];
    let mut swap_ids = [[0u32; 4]; 3];
    if swaps != 0 {
        let shown = if swaps < 3 { swaps } else { 3 };
        let mut i = 0i8;
        while i < shown {
            let mut ids = [0u32; 4];
            for v in ids.iter_mut() {
                *v = exe::newsitem_get_slot(news, counter as u32);
                counter = counter.wrapping_add(1);
            }
            swap_ids[i as usize] = ids;
            exe::database_format_name_from_ids(ids[1], ids[2], ids[3], swap_names[i as usize].as_mut_ptr(), 0x12c, 1, ids[0]);
            i += 1;
        }
        let pp = players.as_mut_ptr() as usize;
        match swaps {
            1 => players[..0x12c].copy_from_slice(&swap_names[0]),
            2 => { fmt(pp, 0xa91c40, swap_names[0].as_ptr() as usize, swap_names[1].as_ptr() as usize); }
            3 => { fmt(pp, 0xa91bc0, swap_names[0].as_ptr() as usize, swap_names[1].as_ptr() as usize, swap_names[2].as_ptr() as usize); }
            _ => {
                let mut words = [0u8; 0x34];
                exe::utils_number_to_words(swaps as i32, words.as_mut_ptr(), 0x32, 1);
                fmt(pp, 0xa91ba0, words.as_ptr() as usize); // "<number> players"
            }
        }
    }
    exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x12c, 1, s0);
    let job = exe::newsitem_get_slot(news, counter as u32) as u8;
    let c4 = club_at(bidder as i32 as isize).addr();
    let c5 = club_at(seller as i32 as isize).addr();
    let g4 = read_i8(c4 + club::GENDER_NAME) as i32; // the bidding club by its long name
    let n4 = c4 + club::NAME;
    // the selling club is read only when there is one, like the original (a free agent's seller is -1: club -1 is
    // 0x245 bytes before the club table, an unmapped page when the table starts a heap region)
    let g5 = if seller as i32 > -1 { read_i8(c5 + club::SHORT_GENDER_NAME) as i32 } else { 0 };
    let sn5 = c5 + club::SHORT_NAME;
    // the third club (slot 17) by its long name, read only on the paths that use it (it is −1 on the others)
    let c17 = || club_at(third as isize).addr();
    let pl = players.as_ptr() as usize;
    let mut money = [0u8; 0x34];
    let mp = money.as_ptr() as usize;
    if contract != 0 {
        let mut job_gender = flags as i8; // the original writes the gender over the flags' byte
        let r = exe::database_get_job_name(job as u32, 0, 0, &mut job_gender);
        let jg = job_gender as i32;
        if exe::database_is_not_plain_player_job(job as i8) != 0 && r != 0 {
            covered!("gra_14 job offer");
            if seller as i32 > -1 {
                fmt(NEWS_TEXT_BUFFER, 0xa91afc, g4, g4, g5, g5, jg, jg, n4, sn5, np, r);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa91a80, g4, g4, jg, jg, n4, np, r);
            }
        } else {
            let date_text = |when: &mut [u8; 0xc8]| {
                let mut date = [0u8; 8];
                exe::new_date(date.as_mut_ptr() as usize, day, year);
                exe::date_get_long_date_string(date.as_ptr() as usize, when.as_mut_ptr() as usize, 0xc8, 0xff);
            };
            let mut when = [0u8; 0xc8];
            let wp = when.as_ptr() as usize;
            if someone_else {
                if contract_kind == 1 || contract_kind == 3 {
                    fmt(NEWS_TEXT_BUFFER, 0xa91668, g4, g4, g5, g5, n4, sn5, np);
                } else if year as u16 != 0 {
                    date_text(&mut when);
                    match kind {
                        3 => { fmt(NEWS_TEXT_BUFFER, 0xa91980, g4, g4, g5, g5, 100, n4, sn5, np, wp); }
                        5 => { fmt(NEWS_TEXT_BUFFER, 0xa91870, g4, g4, g5, g5, 100, n4, sn5, np, wp); }
                        _ => { fmt(NEWS_TEXT_BUFFER, 0xa91794, g4, g4, g5, g5, n4, sn5, np); }
                    }
                } else {
                    fmt(NEWS_TEXT_BUFFER, 0xa91708, g4, g4, g5, g5, n4, sn5, np);
                }
            } else if contract_kind == 1 || contract_kind == 3 {
                fmt(NEWS_TEXT_BUFFER, 0xa91314, g4, g4, n4, np);
            } else if year as u16 != 0 {
                date_text(&mut when);
                match kind {
                    3 => { fmt(NEWS_TEXT_BUFFER, 0xa91590, g4, g4, 100, n4, np, wp); }
                    5 => { fmt(NEWS_TEXT_BUFFER, 0xa914a8, g4, g4, 100, n4, np, wp); }
                    _ => { fmt(NEWS_TEXT_BUFFER, 0xa913f4, g4, g4, n4, np); }
                }
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa91390, g4, g4, n4, np); // "<club> have offered a contract to <name>"
            }
        }
    } else if total > fee {
        let mut fee_text = [0u8; 0x34];
        news_text_money(total as u32, &mut money);
        news_text_money(fee as u32, &mut fee_text);
        let fp = fee_text.as_ptr() as usize;
        if swaps == 0 {
            if someone_else {
                match kind {
                    1 => { fmt(NEWS_TEXT_BUFFER, 0xa91260, g4, g4, g5, g5, n4, mp, sn5, np); }
                    2 => { fmt(NEWS_TEXT_BUFFER, 0xa911b4, g4, g4, g5, g5, n4, mp, sn5, np); }
                    _ => {
                        if flags & 3 != 0 {
                            if third != -1 {
                                fmt(NEWS_TEXT_BUFFER, 0xa910ec, g4, g4, read_i8(c17() + club::GENDER_NAME) as i32, read_i8(c17() + club::GENDER_NAME) as i32, n4, c17() + club::NAME, np, fp);
                            } else {
                                fmt(NEWS_TEXT_BUFFER, 0xa9101c, g4, g4, g5, g5, n4, fp, sn5, np);
                            }
                        } else {
                            fmt(NEWS_TEXT_BUFFER, 0xa90d98, g4, g4, g5, g5, n4, mp, sn5, np);
                        }
                    }
                }
            } else {
                match kind {
                    1 => { fmt(NEWS_TEXT_BUFFER, 0xa90f8c, g4, g4, n4, mp, np); }
                    2 => { fmt(NEWS_TEXT_BUFFER, 0xa90f08, g4, g4, n4, mp, np); }
                    _ => {
                        if flags & 1 != 0 && flags & 2 != 0 && third != -1 {
                            fmt(NEWS_TEXT_BUFFER, 0xa910ec, g4, g4, read_i8(c17() + club::GENDER_NAME) as i32, read_i8(c17() + club::GENDER_NAME) as i32, n4, c17() + club::NAME, np, fp);
                        } else if flags & 2 != 0 {
                            fmt(NEWS_TEXT_BUFFER, 0xa90e3c, g4, g4, g5, g5, n4, fp, sn5, np);
                        } else {
                            fmt(NEWS_TEXT_BUFFER, 0xa90d98, g4, g4, g5, g5, n4, mp, sn5, np);
                        }
                    }
                }
            }
        } else if someone_else {
            let t = match kind { 1 => 0xa90ca8, 2 => 0xa90bc4, _ => 0xa90ae4 };
            fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, n4, mp, pl, sn5, np);
        } else {
            let t = match kind { 1 => 0xa90a1c, 2 => 0xa9095c, _ => 0xa908a0 };
            fmt(NEWS_TEXT_BUFFER, t, g4, g4, n4, mp, pl, np);
        }
    } else {
        news_text_money(fee as u32, &mut money);
        if swaps == 0 {
            if fee > 0 {
                if someone_else {
                    match kind {
                        1 => { fmt(NEWS_TEXT_BUFFER, 0xa907f0, g4, g4, g5, g5, n4, mp, sn5, np); }
                        2 => { fmt(NEWS_TEXT_BUFFER, 0xa90748, g4, g4, g5, g5, n4, mp, sn5, np); }
                        _ => {
                            if flags & 1 != 0 && flags & 2 != 0 {
                                if third != -1 {
                                    fmt(NEWS_TEXT_BUFFER, 0xa90674, g4, g4, read_i8(c17() + club::GENDER_NAME) as i32, read_i8(c17() + club::GENDER_NAME) as i32, n4, c17() + club::NAME, np, mp);
                                } else {
                                    fmt(NEWS_TEXT_BUFFER, 0xa905b0, g4, g4, g5, g5, n4, mp, sn5, np);
                                }
                            } else if flags & 1 != 0 && third != -1 && fee >= 500000 {
                                fmt(NEWS_TEXT_BUFFER, 0xa910ec, g4, g4, read_i8(c17() + club::GENDER_NAME) as i32, read_i8(c17() + club::GENDER_NAME) as i32, n4, c17() + club::NAME, np, mp);
                            } else if flags & 2 != 0 {
                                fmt(NEWS_TEXT_BUFFER, 0xa905b0, g4, g4, g5, g5, n4, mp, sn5, np);
                            } else {
                                fmt(NEWS_TEXT_BUFFER, 0xa9050c, g4, g4, g5, g5, n4, mp, sn5, np); // gra14: the plain offer for a fee
                            }
                        }
                    }
                } else {
                    let t = match kind { 1 => 0xa90480, 2 => 0xa903fc, _ => 0xa90380 };
                    fmt(NEWS_TEXT_BUFFER, t, g4, g4, n4, mp, np);
                }
            } else if someone_else {
                let t = match kind { 1 => 0xa902f0, 2 => 0xa90268, _ => 0xa901e4 };
                fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, n4, sn5, np);
            } else {
                let t = match kind { 1 => 0xa90178, 2 => 0xa90114, _ => 0xa900b4 };
                fmt(NEWS_TEXT_BUFFER, t, g4, g4, n4, np);
            }
        } else if fee > 0 {
            if someone_else {
                let t = match kind { 1 => 0xa8ffc8, 2 => 0xa8fee4, _ => 0xa8fe08 };
                fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, n4, mp, pl, sn5, np);
            } else {
                let t = match kind { 1 => 0xa8fd40, 2 => 0xa8fc84, _ => 0xa8fbcc };
                fmt(NEWS_TEXT_BUFFER, t, g4, g4, n4, mp, pl, np);
            }
        } else if someone_else {
            let t = match kind { 1 => 0xa8faf4, 2 => 0xa8fa28, _ => 0xa8f960 };
            fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, n4, pl, sn5, np);
        } else {
            let t = match kind { 1 => 0xa8f8b0, 2 => 0xa8f808, _ => 0xa8f764 };
            fmt(NEWS_TEXT_BUFFER, t, g4, g4, n4, pl, np);
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if contract != 0 && fee != 0 {
        covered!("gra_14 compensation due");
        news_text_money(fee as u32, &mut money);
        fmt(NEWS_TEXT_BUFFER, 0xa8f6ec, g5, g5, sn5, mp); // "<club> will be due compensation"
    } else {
        match status {
            1 => { fmt(NEWS_TEXT_BUFFER, 0xa8f6a0, g5, g5, sn5); }
            5 => { fmt(NEWS_TEXT_BUFFER, 0xa8f660, g5, g5, sn5); }
            2 => { fmt(NEWS_TEXT_BUFFER, 0xa8f620, g5, g5, sn5); }
            0x11 => { fmt(NEWS_TEXT_BUFFER, 0xa8f5d4, g5, g5, sn5); }
            _ => write_u8(NEWS_TEXT_BUFFER, 0),
        }
    }
    if read_u8(NEWS_TEXT_BUFFER) != 0 {
        news_text_append(out, NEWS_TEXT_BUFFER);
    }
    exe::text_add_link(out, n4 as *const u8, 0x7d5, c4);
    if seller as i32 != -1 {
        news_text_link_club(out, seller);
    }
    news_text_link_person(out, &name, s0, s1, s2, s3, 0x7d7);
    if swaps > 0 && swaps <= 3 {
        for i in 0..swaps as usize {
            let [id, a, b, c] = swap_ids[i];
            let person = staff_at(id as i32 as isize);
            if exe::database_staff_matches_names(person, a, b, c, 0usize) != 0 {
                exe::text_add_link(out, swap_names[i].as_ptr(), 0x7d7, person);
            }
        }
    }
}

/// Comparer for `write_offer_made_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_made_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_MADE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_made_news_text(this, news, full, t), || format!("write_offer_made_news_text(news {:#x}, full {})", news, full));
}

/// One person (player or staff) moves to his new club `club` through the completed offer `offer`.
///
/// `move_player_to_club(person, club, offer)` (the transfer manager in ecx): a local contract offer
/// (`exe::new_staff_contract`, its date `exe::date_date_54a110`); the club's manager's note on the person removed
/// (`Notes::remove_note`, 0x795660, with notes); the old job and the old club (the main contract's), and whether he was
/// happy there (the contract with that club, `exe::contract_manager_get_contract_for_club`: happiness above 0 and fewer
/// than 5 matches left out). The agreed contract offer (`exe::contract_manager_find_contract_offer` by the person and
/// the club); without one, the local offer gets the desired contract (`exe::staff_contract_set_to_desired_contract`,
/// job 11) with job 11 at +0x61 and no staff record (+0x63 = −1). A national manager leaving for a non-coach job and a
/// club manager or assistant (jobs 5, 12) leave their posts (`exe::manager_manager_remove_club_manager` with 4).
///
/// The past transfer record (`exe::transfer_manager_add_past_transfer`): the person, his three name ids, the buyer, the
/// seller (the main contract's club, not on loan; −1), the fee (the offer's when it is for him), the type (4 a
/// pre-contract with no fee completing at the contract end, 1 with exchange players, 5 a non-player job, else 0) and
/// today. A sale above 2.5 million and above (resources + ambition + 750) × the club's reputation: with the chairman's
/// interference above random(30), the person enters the chairman's favoured staff (`exe::staff_add_favoured_staff` with
/// random(2)).
///
/// At an AI club, the shortlist slot (one of the first 25) that had him as a player target: his rating
/// (`exe::match_man_score_player_for_selection`, 0x5e82) is kept and the slot's replacement, still at the club, loses
/// 50 happiness (at least −100) and goes on the shortlists. On the club's shortlist pairs
/// (`exe::shortlist_manager_is_on_shortlist`) the club's status becomes 2; his old club's (another club) 4; a loan's
/// owner club 4 too. A human buyer's scout shortlist drops him (`SCOUT_MANAGER::remove_from_shortlist`, 0x7f7a20); his
/// transfer record loses bit 0x10.
///
/// With a loan contract (`exe::contract_manager_get_loan_contract`): going to another club than the loan club (or its
/// main club), the loan ends (`end_loan`) and the bans move (`clear_bans_invalid_for_club`); back to the loan's owner,
/// the stats are archived with the fee, the squad number kept, the held bans dropped, the loan contract removed, he
/// leaves the club and takes the main contract's club and squad flags (by the B team, `exe::staff_set_squad_flags`).
/// Without a loan: a loan-type main contract keeps the squad number and he leaves the club with no club job; otherwise
/// the bans move. A player's squad selection (+0x6d) is 8 when he has played (`exe::playerstats_get_stat` 4 above 0);
/// the stats are archived (with the fee, the loan flag of type 1 and the pre-contract mark) unless done already. With a
/// contract club, the five former clubs move down and the newest gets the club and the years there. The old club drops
/// him (shortlist days 100 if he was not listed, the selections and the club), the virtual players
/// (`exe::virtual_staff_remove_virtual_players`) and he joins the new club (`exe::database_add_staff_to_club` with the
/// offer's job and today), taking the offer's staff record. The vacated jobs: a scout (9) or another non-player job at
/// the old and new clubs (`exe::scout_manager_sync_scout_lists`, `exe::training_manager_update_coach_assignments`,
/// `fill_vacated_staff_job`).
///
/// A player: the value (the offer's total `exe::transfer_offer_get_total_value` or `exe::contract_manager_calc_player_value`);
/// the buyer gains world reputation / 100 (at most 10000), the seller loses it; the reputation floor r from the value
/// (above 5 million × 0.0005 + 2500; above 2.5 million × 0.001; else × 0.003 − 5000): a human club max(reputation / 3 −
/// 750, r), an AI club max(reputation / 2 − 1000, r) and, with the shortlist rating, max(that, (current reputation ×
/// (150 − m) + m × rating × 2/9) / 150) with m the manager's and club's reputations / 200 (or the club's / 150); at most
/// 9500. The unsettlement: random(20 − adaptability) + random(20 − leadership) + random(gap / max(20 × pressure, 1)),
/// the gap the reputation above the seller's (or above his own), × (1.5 − fluency × 0.1), at most 100, added to the
/// 79-byte record's +0xa. His reputations: current = (home or world by nation)/2 + current/2, at least the floor; home
/// at least floor − 2000 + 0.15 × the club's reputation; world at least floor − 8000 + 0.6 × the club's.
///
/// Then the contract (transfer status 4, `exe::contract_manager_sign_contract` with his job), the scout requests
/// (`remove_scout_request`), the talks (`remove_talks_records`), the sign-on fee (`exe::finance_pay_sign_on_fee`); a
/// player's value at the new club and the clubs' shortlists suspended (`exe::shortlist_manager_suspend_clubs_shortlisting_player`);
/// the squad number (`exe::squad_manager_set_squad_number`); the squad flags (2 at a human club with a reserve squad
/// and no B team for status 0 or above 4, else 1); the work permit (`exe::transfer_manager_update_work_permit_on_move`);
/// the retirement bits cleared (`STATUS_FLAGS` & 0xcf); the caps in the transfer record; AWOL cleared
/// (`exe::awol_clear_awol`); the squad reactions (`process_transfer_squad_reactions`). The SEH frame only matters for
/// exceptions.
/// Original: `TRANSFER_MANAGER::move_player_to_club` (0x8c9720, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn transfer_manager_move_player_to_club(this: usize, person: usize, club: usize, offer: usize) {
    let mut local = [0u8; 0x80];
    let l = local.as_mut_ptr() as usize;
    exe::new_staff_contract(l);
    exe::date_date_54a110(l + contract_offer::OFFER_DATE);
    let mut record = [0u8; 0x28];
    move_to_club_body(this, Staff(person), Club(club), Offer(offer), l, record.as_mut_ptr() as usize);
}

/// Comparer for `transfer_manager_move_player_to_club`: the original only (it moves the person between clubs, signs
/// the contract, writes the past transfers, draws random numbers and posts news; it cannot run twice).
pub(crate) unsafe extern "thiscall" fn compare_transfer_manager_move_player_to_club(this: usize, person: usize, club: usize, offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize)>(IDX_TRANSFER_MANAGER_MOVE_PLAYER_TO_CLUB)(this, person, club, offer) // simplification: original only
}

/// Writes the headline or the body of the news that a club may discuss a contract with a person, and the state of the
/// talks.
///
/// `write_contract_talks_news_text(news, full, out)`: the talks state is slot 9 of the news item; when it is 0, the
/// offer in slot 7 of the transfer manager's offers (index past the count reads the first) with the serial of slot 8
/// gives it (`TRANSFER_OFFER::get_player_talks_status`, 0x8e7f10, for the person of slot 0) and, when not 0, it is
/// written back into the stored item of the human manager's inbox (`News::set_item_slot`, 0x786d30, slot 9). The body:
/// the person's name (slots 1-3 and 0, mode 1), the template 0xa94c24 with the clubs of slots 4 and 5 (short names and
/// genders), then 0xa94be4 (state 1) or 0xa94b98 / 0xa94b48 (state 4, by slot 10) with the club of slot 5, or nothing;
/// the links to the club of slot 4 (when ≥ 0) and of slot 5, and to the person (0x7d7) when the names still match. The
/// headline: "Offer contract to" (0xa94b0c) with the name (mode 5) and the person's link.
/// Original: `TRANSFER_MANAGER::write_contract_talks_news_text` (0x8d7fb0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_contract_talks_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt = news_text_format();
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let person = slot(0);
    let mut state = slot(9) as u8;
    if state == 0 {
        let index = slot(7) as i32;
        let serial = slot(8);
        let tm = read_usize(G_TRANSFER_MANAGER);
        let arr = read_usize(tm);
        let at = if index < read_i32(tm + 4) { arr.wrapping_add((index as usize).wrapping_mul(4)) } else { arr };
        let o = Offer(read_usize(at));
        if !o.is_null() && (o.serial() as u32) == serial {
            let status: unsafe extern "thiscall" fn(usize, u32) -> u8 = core::mem::transmute(FN_TRANSFER_OFFER_GET_PLAYER_TALKS_STATUS); // TRANSFER_OFFER::get_player_talks_status
            state = status(o.addr(), person);
            if state != 0 {
                covered!("mke_5 talks state stored");
                let hm = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
                let set: unsafe extern "thiscall" fn(usize, usize, u32, u32, i32, usize) = core::mem::transmute(FN_NEWS_SET_ITEM_SLOT); // News::set_item_slot
                set(read_usize(G_NEWS), hm, read_u32(news + news_item::ID), 9, state as i8 as i32, 0);
            }
        }
    }
    let mut name = [0u8; 0x12c];
    if full != 0 {
        let (s1, s2, s3, s4, s5, s10) = (slot(1), slot(2), slot(3), slot(4), slot(5), slot(0xa));
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let c4 = Club(club_at(s4 as i32 as isize).addr());
        let c5 = Club(club_at(s5 as i32 as isize).addr());
        let g4 = (c4.short_gender_name() as i8) as i32;
        let g5 = (c5.short_gender_name() as i8) as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa94c24, g4, g4, g5, g5, c4.addr() + club::SHORT_NAME, c5.addr() + club::SHORT_NAME, name.as_ptr() as usize);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        match state {
            1 => {
                fmt(NEWS_TEXT_BUFFER, 0xa94be4, g5, g5, c5.addr() + club::SHORT_NAME);
            }
            4 => {
                let t = if s10 != 0 { 0xa94b98 } else { 0xa94b48 };
                fmt(NEWS_TEXT_BUFFER, t, g5, g5, c5.addr() + club::SHORT_NAME);
            }
            _ => write_u8(NEWS_TEXT_BUFFER, 0),
        }
        news_text_append(out, NEWS_TEXT_BUFFER);
        if (s4 as i32) > -1 {
            news_text_link_club(out, s4);
        }
        news_text_link_club(out, s5);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    } else {
        let (s1, s2, s3) = (slot(1), slot(2), slot(3));
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa94b0c, name.as_ptr() as usize); // "Offer contract to <name>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    }
}

/// Comparer for `write_contract_talks_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_contract_talks_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CONTRACT_TALKS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_contract_talks_news_text(this, news, full, t), || format!("write_contract_talks_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club accepted an offer, or that a player agreed to talk about a
/// contract.
///
/// `write_offer_accepted_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the body,
/// 5 in the headline), the clubs of slots 4 (−1 none) and 5, slot 6 (a talks agreement), slot 9 (1 a loan). The body:
/// a talks agreement 0xa947d8; no club in slot 4 0xa94aa4 (club 5 and the name); a loan 0xa94a14 when club 5 is the
/// current human manager's club (`G_SCREEN_RECORDS_MANAGER` of the current slot, +0x39), else 0xa94988; a transfer
/// 0xa948fc / 0xa94874 the same way; the others with the two clubs (short names, genders) and the name. The links to
/// club 4 (when ≥ 0) and club 5 (0x7d5) and to the person (0x7d7) when the names still match. The headline: "agrees to
/// contract discussion" (0xa94790) without club 4, "loan offer accepted" (0xa94754) for a loan, else "transfer offer
/// accepted" (0xa94714), and the person's link.
/// Original: `TRANSFER_MANAGER::write_offer_accepted_news_text` (0x8d7870, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_accepted_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let fmt: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full != 0 {
        let hm = Staff(read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize));
        let human_club = if !hm.is_null() { hm.club_job().addr() } else { 0 };
        let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
        let talks = slot(6) != 0;
        let loan = slot(9) as u8 == 1;
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let c5 = Club(club_at(s5 as i32 as isize).addr());
        let g5 = (c5.short_gender_name() as i8) as i32;
        let mine = human_club != 0 && read_u32(human_club) == s5;
        if !talks && s4 as i32 == -1 {
            fmt(NEWS_TEXT_BUFFER, 0xa94aa4, g5, g5, np, c5.addr() + club::SHORT_NAME);
        } else {
            let t = if talks {
                0xa947d8
            } else if loan {
                if mine { 0xa94a14 } else { 0xa94988 }
            } else if mine {
                0xa948fc
            } else {
                0xa94874 // mke6: the transfer accepted body
            };
            let c4 = Club(club_at(s4 as i32 as isize).addr());
            let g4 = (c4.short_gender_name() as i8) as i32;
            covered!("mke_6 offer accepted body");
            fmt(NEWS_TEXT_BUFFER, t, g4, g4, g5, g5, c4.addr() + club::SHORT_NAME, c5.addr() + club::SHORT_NAME, np);
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        if s4 as i32 > -1 {
            news_text_link_club(out, s4);
        }
        news_text_link_club(out, s5);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    } else {
        let (person, s1, s2, s3, s4) = (slot(0), slot(1), slot(2), slot(3), slot(4));
        let loan = slot(9) as u8 == 1;
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        let t = if s4 as i32 == -1 {
            0xa94790 // "<name> agrees to contract discussion"
        } else if loan {
            0xa94754 // "<name> loan offer accepted"
        } else {
            0xa94714 // "<name> transfer offer accepted"
        };
        fmt(NEWS_TEXT_BUFFER, t, np);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    }
}

/// Comparer for `write_offer_accepted_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_accepted_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_ACCEPTED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_accepted_news_text(this, news, full, t), || format!("write_offer_accepted_news_text(news {:#x}, full {})", news, full));
}

/// The AI buyer reviews its bid after the selling club's answer: it values the target from its shortlist slot and,
/// when the price asked (the offer's weighted value plus the asking price of each exchange player kept) is above that
/// value, withdraws (and the target may hear of it); otherwise it tops the fee up with what the dropped exchange
/// players were worth, up to the value, and resubmits the bid if the transfer budget covers it.
///
/// `TRANSFER_MANAGER::review_ai_club_bid(slot, keep_existing)`, from `process_due_offer` (0x8c63a0) for a transfer bid
/// with status `offer_status::ON_HOLD` and an AI buyer (keep_existing 0), from the human manager's holiday answers
/// (0x784100), `handle_player_rejected_terms` (0x8c28c0) and the exchange-player dialog (0x8f2870). With keep_existing
/// 0 the offer reviewed is the seller's counter offer, the negotiation `.negotiation_index()` in
/// `transfer_manager_fields::NEGOTIATIONS` (the first one when the index is not below
/// `transfer_manager_fields::NEGOTIATION_CAPACITY`); with no negotiation (−1) the bid gets status 0x10 and is scheduled
/// (`exe::transfer_manager_schedule_offer` with 1, 0). Otherwise the bid in `slot` itself.
///
/// A local offer (`exe::new_transfer_offer`) takes a copy of it (the due date by `exe::date_operator_3d`; the low
/// nibbles of `offer::COMPLETION_TIMING` and `offer::OFFER_KIND` only), with +0 = 0, `.negotiation_index()` = −1 and
/// its own copy of the exchange players (`exe::new_llist`, `exe::llist_copy_from`). The buyer's shortlist slot for the
/// target (`exe::shortlist_manager_find_club_shortlist_entry` with the bid's `.job_type()` ≠ 11): none, the bid is
/// withdrawn (`exe::transfer_manager_withdraw_transfer_offer` with 0, 2). The value: `exe::shortlist_manager_value_player_for_club`
/// (−1, 1); the price `w`: `exe::transfer_offer_get_weighted_value` (0, 1, 1, 1, 1); each exchange player's asking
/// price (`exe::contract_manager_calc_asking_price` with his contract's club, 0, 1, 1) is added to `w` unless that
/// passes the value, when the player leaves the local offer (`exe::llist_remove`) and his price is counted as dropped;
/// an empty list is freed. The local offer's kind becomes 2 (low byte & 0xf2 | 2).
///
/// `w` above the value: the target's status in the shortlist (`exe::shortlist_manager_update_staff_status` with 1,
/// slot role ≠ 11), the withdrawal and `review_bid_maybe_unsettle`. Otherwise: the fee (`.fee()`) + min(dropped, value −
/// `w`, never negative); the total (`exe::transfer_offer_get_total_value` with 0, 1, 0, 1) above the buyer's transfer
/// budget (`exe::finance_get_transfer_budget` with the target, 0, 0, 1, 0): the status and the withdrawal; within it
/// and keep_existing 0, the local offer is submitted as a new bid (`exe::transfer_manager_add_transfer_offer`). The
/// local offer is destroyed (`exe::drop_transfer_offer`). The original's SEH frame only matters for exceptions.
/// Original: `TRANSFER_MANAGER::review_ai_club_bid` (0x8c0810, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn review_ai_club_bid(this: usize, slot: usize, keep_existing: u32) {
    let mut storage = [0u8; 0x44];
    let local = Offer(storage.as_mut_ptr() as usize);
    exe::new_transfer_offer(local);
    review_ai_club_bid_body(this, slot, keep_existing, local);
    exe::drop_transfer_offer(local);
}

/// Comparer for `review_ai_club_bid`: the original only (it withdraws and submits offers, moves shortlist slots and
/// may unsettle a contract; it cannot run twice).
pub(crate) unsafe extern "thiscall" fn compare_review_ai_club_bid(this: usize, slot: usize, keep_existing: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32)>(IDX_REVIEW_AI_CLUB_BID)(this, slot, keep_existing) // simplification: original only
}

/// `Date::get_date_string_no_weekday` (0x54c3b0; thiscall(date, out, size, time of day), ret 0xc): the date as
/// ordinal day, month name and year (time of day 0xff: none).
pub(crate) unsafe fn date_string_no_weekday(date: usize, out: usize, size: u32, team_of_day: u32) -> i32 {
    exe::date_get_date_string_no_weekday(date, out, size, team_of_day)
}

/// The cash amount `value` as display text (`exe::cash_get_display_amount` and `exe::cash_format_money`, unit 6) into
/// `buf` (0x32 bytes).
pub(crate) unsafe fn news_text_money(value: u32, buf: &mut [u8; 0x34]) {
    let amount = exe::cash_get_display_amount(&value, 6);
    exe::cash_format_money(buf.as_mut_ptr() as usize, 0x32, amount, 6);
}

/// `transfer_manager_build_refusal_reasons_text` (0x8e4ae0; stdcall(selling club, buying club, two unused, reason
/// flags, interest, out), ret 0x20): up to two refusal reasons from the flags into `out`; the reason count.
pub(crate) unsafe fn refusal_reasons_text(seller: u32, buyer: u32, a: u32, b: u32, flags: u32, interest: f64, out: usize) -> u8 {
    exe::transfer_manager_build_refusal_reasons_text(seller, buyer, a, b, flags, interest, out)
}

/// The body of `transfer_manager_move_player_to_club` after the local offer is built; `rec` is the past transfer
/// record (0x25 bytes: person, 3 name ids, buyer, seller, fee, type, date).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn move_to_club_body(this: usize, p: Staff, club: Club, offer: Offer, local: usize, rec: usize) {
    use move_to_club_rdata::*;
    let cm = read_usize(G_CONTRACT_MANAGER);
    let sm = read_usize(this + transfer_manager_fields::SHORTLIST_MANAGER);
    let mut pre_contract: u32 = 0; // [esp+0x30]
    let mut found_slot = false; // [esp+0x20]
    let mut archived = false; // [esp+0x10]
    let mut squad_number: u8 = 0; // [esp+0x2c]
    let mut rating: i32 = 0; // [esp+0x18]
    if read_usize(G_NOTES) != 0 && !club.is_null() && !club.manager().is_null() {
        let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_NOTES_REMOVE_NOTE); // Notes::remove_note
        f(read_usize(G_NOTES), club.manager().addr(), p.addr());
    }
    let old_job = p.job_for_club();
    let old_club = move_contract_club(p, false);
    let mut happy = false;
    let cc = Contract(exe::contract_manager_get_contract_for_club(cm, p, old_club));
    if !cc.is_null() && cc.happiness() > 0 && cc.unhappy_flag() < 5 {
        happy = true;
    }
    let mut oc = exe::contract_manager_find_contract_offer(cm, read_u32(p.addr()), read_u32(club.addr()));
    if oc == 0 {
        exe::staff_contract_set_to_desired_contract(local, p, club, -1, u32::MAX, 0xb, 0, 0);
        write_u8(local + contract_offer::JOB, 0xb);
        write_i32(local + contract_offer::RESERVED_RECORD, -1);
        oc = local;
    }
    let oc = Contract(oc);
    if p.job_for_nation() == 5 && p.national_job().addr() != 0 && offer.job_type() != 9 {
        exe::manager_manager_remove_club_manager(read_usize(G_MANAGER_MANAGER), p.national_job().addr(), 4, 0, 0);
    }
    let job = p.job_for_club();
    if (job == 5 || job == 0xc) && !p.club_job().is_null() {
        exe::manager_manager_remove_club_manager(read_usize(G_MANAGER_MANAGER), p.club_job(), 4, 0, 0);
    }
    // the past transfer record
    exe::date_date_54a110(rec + past_transfer::DATE);
    let seller = move_contract_club(p, true);
    let seller_id: i32 = if seller.is_null() { -1 } else { read_i32(move_contract_club(p, true).addr()) };
    write_i32(rec + past_transfer::TO_CLUB_ID, read_i32(club.addr()));
    write_i32(rec + past_transfer::FROM_CLUB_ID, seller_id);
    let mut t = [0u8; 8];
    exe::date_operator_3d(rec + past_transfer::DATE, t.as_mut_ptr() as usize, G_CURRENT_DATE);
    write_u32(rec, read_u32(p.addr()));
    write_u32(rec + 4, read_u32(p.first_name() + names::ID));
    write_u32(rec + 8, read_u32(p.second_name() + names::ID));
    write_u32(rec + past_transfer::COMMON_NAME_ID, read_u32(p.common_name() + names::ID));
    let kind: u8 = if offer.pre_contract() != 0 && (offer.fee() as i32) == 0 && matches!(offer.completion_timing() & 0xf, 3 | 4) {
        pre_contract = 1;
        4
    } else {
        (offer.exchange_players().addr() != 0) as u8
    };
    write_u8(rec + past_transfer::MOVE_TYPE, if exe::database_is_player_job(offer.job_type() as i8) == 0 { 5 } else { kind });
    let fee = if read_u32(p.addr()) == (offer.target_staff_id() as u32) { offer.fee() as i32 } else { 0 };
    write_i32(rec + past_transfer::FEE, fee);
    let chairman = club.chairman();
    if !chairman.is_null() && !chairman.non_player().is_null() {
        let np = chairman.non_player().addr();
        let paid = offer.fee() as i32;
        if paid > 2_500_000
            && (read_i8(np + non_player::RESOURCES) as i32 + chairman.ambition() as i32 + 0x2ee).wrapping_mul(club.reputation() as i32) < paid
        {
            let r = exe::utils_random(0x1e);
            if read_i8(read_usize(club.chairman().addr() + staff::NON_PLAYER) + non_player::INTERFERENCE) as i32 > r {
                covered!("mke_4 chairman's favourite");
                let r2 = exe::utils_random(2);
                exe::staff_add_favoured_staff(club.chairman().addr(), p, r2 as u32);
            }
        }
    }
    exe::transfer_manager_add_past_transfer(this, rec as *mut u8);
    // the AI buyer's shortlist slot that had him as a target
    let entry = read_usize(sm + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add((read_u32(club.addr()) as usize).wrapping_mul(9));
    if exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0 && entry != 0 {
        let slots = read_usize(entry);
        for k in 0..0x19usize {
            let slot = slots.wrapping_add(k * 0x25);
            if read_u32(slot + shortlist_slot::TARGET_STAFF_ID) == read_u32(p.addr()) && read_u8(slot) == 0xb {
                rating = exe::match_man_score_player_for_selection(p, u32::MAX, 0x5e82, club, -1, 0usize);
                found_slot = true;
                let rid = read_i32(slot + shortlist_slot::REPLACEMENT_STAFF_ID);
                if rid > -1 {
                    let rp = staff_at(rid as isize);
                    if move_contract_club(rp, true) == club {
                        let rc = Contract(exe::contract_manager_get_contract_for_club(cm, staff_at(read_i32(slot + shortlist_slot::REPLACEMENT_STAFF_ID) as isize), club));
                        let h = (rc.happiness() as i16).wrapping_sub(0x32);
                        let v: i8 = if h < -100 {
                            -100
                        } else if (h as i8) > 100 {
                            100
                        } else if (h as i8) < -100 {
                            -100
                        } else {
                            h as i8
                        };
                        rc.set_happiness(v);
                        covered!("mke_4 replaced player unsettled");
                        exe::shortlist_manager_add_player_to_club_shortlists(sm, staff_at(read_i32(slot + shortlist_slot::REPLACEMENT_STAFF_ID) as isize), 0);
                    }
                }
                break;
            }
        }
    }
    if exe::shortlist_manager_is_on_shortlist(sm, p, club) != 0 {
        exe::shortlist_manager_update_staff_status(sm, p, club, 2, (offer.job_type() != 0xb) as u32);
    }
    let cj = p.club_job();
    if !cj.is_null() && cj != club {
        exe::shortlist_manager_update_staff_status(sm, p, cj, 4, 2);
    }
    if p.club_job() != move_contract_club(p, true) && exe::contract_manager_get_loan_contract(cm, p) != 0 && !move_contract_club(p, true).is_null() {
        let owner = move_contract_club(p, true);
        exe::shortlist_manager_update_staff_status(sm, p, owner, 4, 2);
    }
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 && exe::scout_manager_is_player_shortlisted(read_usize(G_SCOUT_MANAGER), p, club.manager()) != 0 {
        let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_SCOUT_MANAGER_REMOVE_FROM_SHORTLIST); // SCOUT_MANAGER::remove_from_shortlist
        f(read_usize(G_SCOUT_MANAGER), p.addr(), club.manager().addr());
    }
    let flags = read_usize(this + transfer_manager_fields::PERSON_FLAGS).wrapping_add((read_u32(p.addr()) as usize).wrapping_mul(8));
    write_u8(flags, read_u8(flags) & 0xef);
    let clear_bans = |p: Staff, from: Club, to: Club| {
        let f: unsafe extern "thiscall" fn(usize, usize, usize, usize) = core::mem::transmute(FN_DISCIPLINE_CLEAR_BANS_INVALID_FOR_CLUB); // clear_bans_invalid_for_club
        f(read_usize(G_DISCIPLINE), p.addr(), from.addr(), to.addr());
    };
    if exe::contract_manager_get_loan_contract(cm, p) != 0 {
        if club != p.club_job() && exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1) != p.club_job().addr() {
            // to another club: the loan ends
            covered!("mke_4 loan ended by the move");
            let f: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_CONTRACT_MANAGER_END_LOAN); // end_loan
            f(cm, p.addr());
            clear_bans(p, move_contract_club(p, false), club);
        } else {
            // back to the loan's owner
            let owner = move_contract_club(p, false);
            exe::playerstats_archive_player_stats(read_usize(G_PLAYER_STATS), p, fee, 0, 0, read_i32(owner.addr()), 0);
            archived = true;
            squad_number = exe::squad_manager_get_squad_number(read_usize(G_SQUAD_MANAGER), p, p.club_job()) as u8;
            let drop: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_DISCIPLINE_DROP_HELD_BANS); // drop_held_bans
            drop(read_usize(G_DISCIPLINE), p.addr());
            let remove: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_CONTRACT_MANAGER_REMOVE_LOAN_CONTRACT); // remove_loan_contract
            remove(cm, p.addr());
            exe::database_remove_staff_from_club(p.club_job(), p, 0usize, 1, 0);
            write_usize(p.addr() + staff::CLUB_JOB, move_contract_club(p, false).addr());
            let main = Contract(exe::contract_manager_get_contract(cm, p));
            if exe::database_club_has_reserve_squad(p.club_job()) != 0 {
                exe::staff_set_squad_flags(p, if main.contract_type() & 0x40 == 0 { 1 } else { 2 });
            } else {
                let b = Club(exe::club_get_linked_b_team(p.club_job(), core::ptr::null_mut(), 1));
                exe::staff_set_squad_flags(p, 1);
                if !b.is_null() {
                    for k in 0..50usize {
                        if b.squad(k) == p.addr() {
                            write_usize(p.addr() + staff::CLUB_JOB, b.addr());
                        }
                    }
                }
            }
        }
    } else {
        let c = Contract(contract_of_staff_cached(p));
        if !c.is_null() && c.contract_type() & 0x3f == 5 {
            squad_number = exe::squad_manager_get_squad_number(read_usize(G_SQUAD_MANAGER), p, p.club_job()) as u8;
            exe::database_remove_staff_from_club(p.club_job(), p, 0usize, 1, 0);
            write_usize(p.addr() + staff::CLUB_JOB, 0);
        } else {
            clear_bans(p, move_contract_club(p, false), club);
        }
    }
    if !p.player().is_null() {
        if p.squad_selected_for() != 0 {
            let played = exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), p.player(), 4, 1, 6.5);
            p.set_squad_selected_for(if played > read_f32(F32_0) as f64 { 8 } else { 0 });
        } else {
            p.set_squad_selected_for(0);
        }
        if !archived {
            exe::playerstats_archive_player_stats(read_usize(G_PLAYER_STATS), p, fee, (read_u8(rec + past_transfer::MOVE_TYPE) == 1) as u32, 0, read_i32(club.addr()), pre_contract);
        }
    }
    // the former clubs
    if !move_contract_club(p, false).is_null() {
        let r = contract_manager_staff_state_record(read_usize(p.addr()));
        for k in 0..4usize {
            write_u32(r + staff_state::FORMER_CLUB_ID + k * 5, read_u32(r + staff_state::FORMER_CLUB_ID + 5 + k * 5));
            write_u8(r + staff_state::FORMER_CLUB_ID + k * 5 + 4, read_u8(r + staff_state::FORMER_CLUB_ID + 5 + k * 5 + 4));
        }
        let now = move_contract_club(p, false);
        write_u32(r + staff_state::FORMER_CLUB_ID + 0x14, read_u32(now.addr()));
        write_u8(r + staff_state::FORMER_CLUB_WEIGHT + 0x14, read_u8(G_CURRENT_DATE + 2).wrapping_sub(read_u8(p.addr() + staff::DATE_JOINED_CLUB + 2)));
    }
    let cj = p.club_job();
    if !cj.is_null() {
        if exe::staff_is_transfer_listed(p, 0usize) == 0 {
            let e = read_usize(sm + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add((read_u32(cj.addr()) as usize).wrapping_mul(9));
            write_u8(e + club_shortlist::DAYS, 100);
        }
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 1, 1);
        exe::tactics_remove_player_from_selection(read_usize(G_TACTICS), p.club_job(), p, 0, 1);
        exe::database_remove_staff_from_club(p.club_job(), p, 0usize, 1, 0);
    }
    exe::virtual_staff_remove_virtual_players(read_usize(G_VIRTUAL_STAFF), club, 0);
    exe::database_add_staff_to_club(club, p, read_u8(oc.addr() + contract_offer::JOB) as u32, G_CURRENT_DATE, 1, 0);
    let np = read_i32(oc.addr() + contract_offer::RESERVED_RECORD);
    if np != -1 {
        if p.non_player().is_null() {
            write_usize(p.addr() + staff::NON_PLAYER, read_usize(G_NON_PLAYER_TABLE).wrapping_add((np as usize).wrapping_mul(0x44)));
        }
        write_i32(oc.addr() + contract_offer::RESERVED_RECORD, -1);
    }
    // the vacated jobs
    let fill: unsafe extern "stdcall" fn(usize, u32) = core::mem::transmute(FN_TRANSFER_MANAGER_FILL_VACATED_STAFF_JOB); // fill_vacated_staff_job
    if old_job == 9 {
        if !old_club.is_null() {
            if exe::human_manager_is_human_club(old_club, 1, 1, 0, 0) != 0 {
                exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), old_club.manager());
            } else {
                fill(old_club.addr(), 9);
            }
        }
    } else if old_job != 0xb && !old_club.is_null() {
        if exe::human_manager_is_human_club(old_club, 1, 1, 0, 0) != 0 {
            exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), old_club, 0);
        } else {
            fill(old_club.addr(), old_job as u32);
        }
    }
    let job = p.job_for_club();
    if job == 9 {
        if exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 {
            exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), club.manager());
        }
    } else if job != 0xb && !p.club_job().is_null() && exe::human_manager_is_human_club(p.club_job(), 1, 1, 0, 0) != 0 {
        exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), p.club_job(), 0);
    }
    if !p.player().is_null() && exe::database_is_player_job(p.job_for_club() as i8) != 0 {
        move_to_club_reputations(p, club, offer, seller_id, found_slot, rating);
    }
    // the contract
    oc.set_transfer_status(4);
    exe::contract_manager_sign_contract(cm, oc, p.job_for_club() as u32);
    let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_SCOUT_MANAGER_REMOVE_SCOUT_REQUEST); // remove_scout_request
    f(read_usize(G_SCOUT_MANAGER), p.addr(), club.addr());
    let f: unsafe extern "thiscall" fn(usize, usize, usize, usize) = core::mem::transmute(FN_CONTRACT_MANAGER_REMOVE_TALKS_RECORDS); // remove_talks_records
    f(cm, p.addr(), 0, 0);
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
    exe::finance_pay_sign_on_fee(fin, oc.unknown());
    if !p.player().is_null() {
        let human = (exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0) as u32;
        let v = exe::contract_manager_calc_player_value(cm, p, club, 0, -1, human);
        p.set_value((v) as usize);
        exe::shortlist_manager_suspend_clubs_shortlisting_player(sm, p, 1);
    }
    if exe::database_is_player_job(p.job_for_club() as i8) != 0 && exe::squad_manager_club_uses_squad_numbers(read_usize(G_SQUAD_MANAGER), club, 0) != 0 {
        exe::squad_manager_set_squad_number(read_usize(G_SQUAD_MANAGER), p, club, squad_number as u32);
    }
    let reserve = exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0
        && exe::club_get_linked_b_team(club, core::ptr::null_mut(), 1) == 0
        && exe::database_club_has_reserve_squad(club) != 0
        && {
            let st = oc.squad_status() >> 4;
            st == 0 || st > 4
        };
    exe::staff_set_squad_flags(p, if reserve { 2 } else { 1 });
    exe::transfer_manager_update_work_permit_on_move(this, p, club);
    let r = contract_manager_staff_state_record(read_usize(p.addr())) + staff_state::STATUS_FLAGS;
    write_u8(r, read_u8(r) & 0xcf);
    let flags = read_usize(this + transfer_manager_fields::PERSON_FLAGS).wrapping_add((read_u32(p.addr()) as usize).wrapping_mul(8));
    write_u8(flags + 7, p.int_apps());
    exe::awol_clear_awol(read_usize(G_AWOL), p);
    covered!("mke_4 moved");
    let f: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32) = core::mem::transmute(FN_MEDIA_PROCESS_TRANSFER_SQUAD_REACTIONS); // process_transfer_squad_reactions
    f(read_usize(G_MEDIA), p.addr(), club.addr(), old_club.addr(), happy as u32);
}

/// `langlib_sprintf` into `NEWS_TEXT_BUFFER` (the game's formatter of the news templates).
pub(crate) unsafe fn news_text_format() -> unsafe extern "C" fn(usize, usize, ...) -> i32 {
    core::mem::transmute(FN_LANGLIB_SPRINTF)
}

/// `Text::append_string` (0x4ae770; thiscall, ret 4): appends a string to a Text object.
pub(crate) unsafe fn news_text_append(out: usize, s: usize) {
    exe::text_append_string(out, s);
}

/// The person's name from the news item's name ids (`exe::database_format_name_from_ids`, 300 bytes, mode `mode`)
/// into `buf`.
pub(crate) unsafe fn news_text_person_name(first: u32, second: u32, common: u32, buf: &mut [u8; 0x12c], mode: u32, id: u32) {
    exe::database_format_name_from_ids(first, second, common, buf.as_mut_ptr(), 0x12c, mode, id);
}

/// Links the person's name to the person (`exe::text_add_link` with `kind`) when the news item's names still match
/// him (`exe::database_staff_matches_names`).
pub(crate) unsafe fn news_text_link_person(out: usize, buf: &[u8; 0x12c], id: u32, first: u32, second: u32, common: u32, kind: u32) {
    let p = staff_at(id as i32 as isize);
    if exe::database_staff_matches_names(p, first, second, common, 0usize) != 0 {
        exe::text_add_link(out, buf.as_ptr(), kind, p);
    }
}

/// Links a club's short name to the club (`exe::text_add_link`, 0x7d5).
pub(crate) unsafe fn news_text_link_club(out: usize, id: u32) {
    let c = club_at(id as i32 as isize);
    exe::text_add_link(out, (c.addr() + club::SHORT_NAME) as *const u8, 0x7d5, c);
}

/// The player at the selling club of a bid his AI buyer walked away from may become unsettled: with a contract
/// (`contract_of_staff_cached`, not of type 5), a selling club, a contract with it (`exe::contract_manager_get_contract_for_club`)
/// and a buyer; at the club for more than (`.loyalty()` + 42) × 5 + `.professionalism()` days since
/// `.date_joined_club()` (`exe::date_days_since`); and the buyer's `.reputation()` above the seller's + 1250, or
/// listed by request (`exe::staff_is_listed_by_request`), or contract flag 8 (`exe::staff_contract_get_flags`), or
/// `.grievances()` bits 0x14. The level is the player's value for the seller (`exe::contract_manager_calc_player_value`
/// with 0, −1, human seller) through `review_bid_unsettle_level`; a bid `w` above 17,500,000, or above 1.5 × the level,
/// or above 250,000 and the level with random(`.temperament()` + 1) = 0, sets the contract's event flag 0x800000
/// (`exe::staff_contract_apply_event_flags` with 0).
pub(crate) unsafe fn review_bid_maybe_unsettle(player: Staff, buyer: Club, w: i32) {
    let c = Contract(contract_of_staff_cached(player));
    if c.is_null() || c.contract_type() & 0x3f == 5 {
        return;
    }
    let seller = transfer_manager_club_by_id(c.club());
    if seller.is_null() {
        return;
    }
    let cs = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), player, seller));
    if cs.is_null() || buyer.is_null() {
        return;
    }
    let days = exe::date_days_since(G_CURRENT_DATE, player.date_joined_club() as u32, player.date_joined_club_leap_year() as u32);
    if days <= (player.loyalty() as i32 + 42) * 5 + player.professionalism() as i32 {
        return;
    }
    if !((seller.reputation() as i32 + 1250) < buyer.reputation() as i32
        || exe::staff_is_listed_by_request(player, 0) != 0
        || exe::staff_contract_get_flags(cs) & 8 != 0
        || cs.grievances() as u8 & 0x14 != 0)
    {
        return;
    }
    let human = exe::human_manager_is_human_club(seller, 0, 1, 0, 0) != 0;
    let v = exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), player, seller, 0, -1, human as u32);
    let level = review_bid_unsettle_level(v, review_bid_unsettle_factor(player, seller, cs.grievances()));
    covered!("mkb_1 player hears of the bid");
    let unsettle = w > 17_500_000 // mkb1: the fee that always unsettles
        || (level as f64 * read_f64(rdata::F64_1_5)) < w as f64
        || (w > 250_000 && w > level && exe::utils_random(player.temperament() as i32 + 1) == 0);
    if unsettle {
        exe::staff_contract_apply_event_flags(cs, 0x800000, 0);
    }
}

/// The body of `review_ai_club_bid` between the construction and the destruction of the local offer.
pub(crate) unsafe fn review_ai_club_bid_body(this: usize, slot: usize, keep_existing: u32, local: Offer) {
    let mut source = slot;
    if keep_existing == 0 {
        let bid = Offer(read_usize(slot));
        let k = bid.negotiation_index() as i32;
        if k == -1 {
            bid.set_status(0x10);
            exe::transfer_manager_schedule_offer(this, bid, 1, 0);
            return;
        }
        let base = read_usize(this + transfer_manager_fields::NEGOTIATIONS);
        source = if k < read_i32(this + transfer_manager_fields::NEGOTIATION_CAPACITY) { base.wrapping_add((k as usize).wrapping_mul(4)) } else { base };
    }
    let src = read_usize(source);
    review_bid_copy_offer(local, src);
    if !local.exchange_players().is_null() {
        let p = exe::crt_operator_new(0xe);
        let list = if p != 0 { exe::new_llist(p) } else { 0 };
        write_usize(local.addr() + offer::EXCHANGE_PLAYERS, list);
        exe::llist_copy_from(list, Offer(read_usize(source)).exchange_players());
    }
    let src = Offer(read_usize(source));
    let player = transfer_manager_staff_by_id(src.target_staff_id());
    let buyer = transfer_manager_club_by_id(src.buyer_club_id());
    let sm = read_usize(this + transfer_manager_fields::SHORTLIST_MANAGER);
    let job_is_player = Offer(read_usize(slot)).job_type() == 0xb;
    let entry = exe::shortlist_manager_find_club_shortlist_entry(sm, buyer, player, (!job_is_player) as u32, 0);
    if entry == 0 {
        exe::transfer_manager_withdraw_transfer_offer(this, slot as *mut usize, 0, 2);
        return;
    }
    let mut scratch: i32 = 0;
    let value = exe::shortlist_manager_value_player_for_club(read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER), buyer, player, entry, &mut scratch, -1, 1);
    let mut w = exe::transfer_offer_get_weighted_value(local, 0, 1, 1, 1, 1);
    let mut dropped: i32 = 0;
    let list = local.exchange_players();
    if !list.is_null() {
        list.set_cursor(list.head());
        let mut item = exe::llist_get_next(list);
        while item != 0 {
            let other = transfer_manager_staff_by_id(read_usize(item));
            let c = Contract(contract_of_staff_cached(other));
            let club = if c.is_null() { 0 } else { transfer_manager_club_by_id(c.club()).addr() };
            let ask = exe::contract_manager_calc_asking_price(read_usize(G_CONTRACT_MANAGER), buyer, club, other, 0, 1, 1);
            if ask.wrapping_add(w) > value {
                covered!("mkb_1 exchange player dropped");
                dropped = dropped.wrapping_add(ask);
                exe::llist_remove(list, item);
            } else {
                w = ask.wrapping_add(w);
            }
            item = exe::llist_get_next(local.exchange_players());
        }
        let list = local.exchange_players();
        if read_i16(list.addr()) == 0 {
            exe::drop_llist(list);
            exe::crt_operator_delete(list);
            write_usize(local.addr() + offer::EXCHANGE_PLAYERS, 0);
        }
    }
    write_u8(local.addr() + offer::OFFER_KIND, ((local.offer_kind() as u8) & 0xf2) | 2);
    let role_not_player = (read_u8(entry) != 0xb) as u32;
    if w > value {
        // mkb1: the price above the buyer's value of the target
        covered!("mkb_1 buyer walks away");
        exe::shortlist_manager_update_staff_status(sm, player, buyer, 1, role_not_player);
        exe::transfer_manager_withdraw_transfer_offer(this, slot as *mut usize, 0, 2);
        review_bid_maybe_unsettle(player, buyer, w);
        return;
    }
    let room = value.wrapping_sub(w);
    if dropped >= room {
        dropped = room;
    }
    if dropped < 0 {
        dropped = 0;
    }
    local.set_fee(((local.fee() as u32).wrapping_add(dropped as u32)) as usize); // mkb1: the fee topped up
    let total = exe::transfer_offer_get_total_value(local, 0, 1, 0, 1);
    let finance = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), buyer);
    let budget = exe::finance_get_transfer_budget(finance, player.addr() as u32, 0, 0usize, 1, 0);
    if budget < total as i64 {
        // mkb1: the total above the transfer budget
        covered!("mkb_1 over budget");
        exe::shortlist_manager_update_staff_status(sm, player, buyer, 1, role_not_player);
        exe::transfer_manager_withdraw_transfer_offer(this, slot as *mut usize, 0, 2);
    } else if keep_existing == 0 {
        covered!("mkb_1 bid resubmitted");
        exe::transfer_manager_add_transfer_offer(this, local.addr() as *mut u8, core::ptr::null_mut());
    }
}

/// The club of the person's contract (`exe::contract_manager_get_contract`, stored in `G_CONTRACT_LOOKUP_RESULT`); with
/// `not_loan`, a loan contract (type 5) gives no club; no contract, no club.
pub(crate) unsafe fn move_contract_club(p: Staff, not_loan: bool) -> Club {
    let c = Contract(contract_of_staff_cached(p));
    if c.is_null() || (not_loan && c.contract_type() & 0x3f == 5) {
        return Club(0);
    }
    transfer_manager_club_by_id(c.club())
}

/// A player's reputations after the move (see `transfer_manager_move_player_to_club`): the clubs' reputations, the floor
/// from the value, the unsettlement and his current, home and world reputations.
pub(crate) unsafe fn move_to_club_reputations(p: Staff, club: Club, offer: Offer, seller_id: i32, found_slot: bool, rating: i32) {
    use move_to_club_rdata::*;
    let cm = read_usize(G_CONTRACT_MANAGER);
    let sheet = p.player();
    let value = if read_u32(p.addr()) == (offer.target_staff_id() as u32) {
        exe::transfer_offer_get_total_value(offer, 0, 0, 0, 1)
    } else {
        exe::contract_manager_calc_player_value(cm, p, club, 0, -1, 0)
    };
    // the clubs' reputations
    let buyer = club_at(read_i32(club.addr()) as isize);
    let world = sheet.world_reputation() as i32;
    buyer.set_reputation(buyer.reputation().wrapping_add((world / 100) as i16));
    if buyer.reputation() > 0x2710 {
        buyer.set_reputation(0x2710);
    }
    if seller_id > -1 {
        let s = club_at(seller_id as isize);
        s.set_reputation(s.reputation().wrapping_add((-world / 100) as i16));
    }
    // the reputation floor from the value
    let v = value as f64;
    let y = ftol(if value > 0x4c4b40 {
        v * read_f64(F64_0_0005) + read_f64(F64_2500)
    } else if value > 0x2625a0 {
        v * read_f64(F64_0_001)
    } else {
        v * read_f64(F64_0_003) - read_f64(F64_5000)
    }) as i16 as i32;
    let rep = buyer.reputation() as i32;
    let mut floor: i32;
    if exe::human_manager_is_human_club(buyer, 0, 1, 0, 0) != 0 {
        let t = rep / 3 - 0x2ee;
        floor = if t > y { t } else { y };
    } else {
        let t = rep / 2 - 1000;
        floor = if t > y { t } else { y };
        if found_slot {
            let m = if !club.manager().is_null() && !club.manager().non_player().is_null() {
                read_i16(club.manager().non_player().addr() + non_player::CURRENT_REPUTATION) as i32 / 200 + club.reputation() as i32 / 200
            } else {
                club.reputation() as i32 / 150
            };
            let q = (sheet.current_reputation() as i32).wrapping_mul(150 - m);
            let r = m.wrapping_mul(rating);
            let z = ftol((q as f64 + r as f64 * read_f64(F64_2_9)) * read_f64(F64_1_150)); // mke4: the shortlist rating lifts the floor
            floor = if floor as i16 as i32 > z { floor as i16 as i32 } else { z };
        }
    }
    if floor as i16 > 0x251c {
        floor = 0x251c;
    }
    // the gap
    let gap = if seller_id != -1 {
        let d = club.reputation() as i32 - read_i16(club_at(seller_id as isize).addr() + club::REPUTATION) as i32;
        if d < 0 { 0 } else { d }
    } else {
        let d = club.reputation() as i32 - sheet.current_reputation() as i32;
        if d < 0 { 0 } else { d }
    };
    let pr = p.pressure() as i32 * 20;
    let div = if pr < 1 { 1 } else { pr };
    let mut u = exe::utils_random(20 - p.adaptability() as i32) as u8;
    u = u.wrapping_add(exe::utils_random(20 - sheet.leadership() as i32) as u8);
    u = u.wrapping_add(exe::utils_random((gap as i16 as i32) / div) as u8);
    let nation = club.nation();
    let lang = if nation.is_null() { 0 } else { nation.first_language() as i32 };
    let fl = exe::playerstats_get_language_fluency(read_usize(G_PLAYER_STATS), p, club, lang as u32, 0) as i8;
    let mut add = ftol((read_f64(F64_1_5) - fl as f64 * read_f64(rdata::F64_0_1)) * u as f64) as u8; // mke4: the unsettlement after a move
    if add > 100 {
        add = 100;
    }
    let r = contract_manager_staff_state_record(read_usize(p.addr())) + staff_state::UNREST_LEVEL;
    write_u8(r, read_u8(r).wrapping_add(add));
    // his reputations
    let a = if club.nation() == p.nation() {
        sheet.home_reputation() as i32
    } else {
        sheet.world_reputation() as i32
    };
    let cur = sheet.current_reputation() as i32;
    sheet.set_current_reputation((a / 2 + cur / 2) as i16);
    let fl16 = floor as i16;
    if sheet.current_reputation() <= fl16 {
        sheet.set_current_reputation(fl16);
    }
    let f = fl16 as i32;
    let mut h = (f - 2000) as f64 + club.reputation() as i32 as f64 * read_f64(rdata::F64_0_15);
    if read_f64(F64_0) > h {
        h = read_f64(F64_0);
    }
    let h = ftol(h) as i16;
    if !(sheet.home_reputation() > h) {
        sheet.set_home_reputation(h);
    }
    let mut w = club.reputation() as i32 as f64 * read_f64(F64_0_6) + (f - 8000) as f64;
    if read_f64(F64_0) > w {
        w = read_f64(F64_0);
    }
    let w = ftol(w) as i16;
    if !(sheet.world_reputation() > w) {
        sheet.set_world_reputation(w);
    }
}

/// The unsettling factor of a player whose AI buyer walked away (the `mood` score of the original, built from the
/// contract's `.grievances()`, `.ambition()`, `.loyalty()`, liking the selling club and `.age()`): above 10 → 0.9,
/// above 8 → 0.95, above 5 → 1.0, above 3 → 1.1, above 1 → 1.25, 1 → 1.5, 0 → 1.75, −2 or −1 → 2.0, below −2 → 2.5
/// (the f32 constants of the original).
pub(crate) unsafe fn review_bid_unsettle_factor(player: Staff, seller: Club, grievances: u32) -> f64 {
    let mut mood: i8 = if grievances != 0 { 5 } else { 0 };
    if grievances & 0x101 != 0 {
        mood = mood.wrapping_add(5);
    }
    let ambition = player.ambition();
    if ambition == 20 {
        mood = mood.wrapping_add(2);
    } else if ambition > 15 {
        mood = mood.wrapping_add(1);
    }
    let loyalty = player.loyalty();
    if loyalty == 1 {
        mood = mood.wrapping_add(3);
    } else if loyalty < 5 {
        mood = mood.wrapping_add(1);
    } else if loyalty == 20 {
        mood = mood.wrapping_sub(3);
    } else if loyalty > 15 {
        mood = mood.wrapping_sub(1);
    }
    if exe::staff_favours_club(player, seller) != 0 {
        mood = mood.wrapping_sub(2);
    } else if exe::staff_dislikes_club(player, seller) != 0 {
        mood = mood.wrapping_add(2);
    }
    let age = player.age() as i8;
    if age < 20 {
        mood = mood.wrapping_sub(4);
    } else if age < 23 {
        mood = mood.wrapping_sub(2);
    }
    let k = if mood > 10 {
        rdata::F32_0_8999999762
    } else if mood > 8 {
        rdata::F32_0_9499999881
    } else if mood > 5 {
        rdata::F32_1
    } else if mood > 3 {
        rdata::F32_1_100000024
    } else if mood > 1 {
        rdata::F32_1_25
    } else if mood == 0 {
        rdata::F32_1_75
    } else if mood < -2 {
        rdata::F32_2_5
    } else if mood < 0 {
        rdata::F32_2
    } else {
        rdata::F32_1_5
    };
    read_f32(k) as f64
}

/// The fee level above which the player hears of the bid: his value `v` for the selling club scaled (v × 8 below
/// 500,000; (v − 500,000) × 2 + 2,000,000 below 2,500,000; (v − 2,500,000) × 1.25 + 6,000,000 above), times the
/// unsettling factor.
pub(crate) unsafe fn review_bid_unsettle_level(v: i32, factor: f64) -> i32 {
    let v_f = v as f64;
    let x = if v < 500_000 {
        v_f * read_f64(rdata::F64_8)
    } else if v < 2_500_000 {
        (v_f - read_f32(rdata::F32_500000) as f64) * 2.0 + read_f64(rdata::F64_2000000) // f32 500,000
    } else {
        (v_f - read_f32(rdata::F32_2500000) as f64) * read_f64(rdata::F64_1_25) + read_f64(rdata::F64_6000000) // f32 2,500,000
    };
    ftol(factor * ftol(x) as f64)
}

/// The local offer takes a copy of `src` as the original copies it (0x8c0896..0x8c0980).
pub(crate) unsafe fn review_bid_copy_offer(local: Offer, src: usize) {
    let src = Offer(src);
    let l = local;
    for k in [0usize, 4, 8, 0xc, 0x1b, 0x20, 0x24, 0x28, 0x35, 0x3a] {
        write_u32(l.addr() + k, read_u32(src.addr() + k));
    }
    for k in [0x10usize, 0x11, 0x1a, 0x1f, 0x2c, 0x2d, 0x2e, 0x2f, 0x39, 0x3e, 0x3f, 0x40] {
        write_u8(l.addr() + k, read_u8(src.addr() + k));
    }
    let mut scratch = [0u32; 2];
    exe::date_operator_3d(l.addr() + offer::DUE_DATE, scratch.as_mut_ptr() as usize, src.addr() + offer::DUE_DATE);
    l.set_completion_timing((l.completion_timing() & 0xf0) | (src.completion_timing() & 0xf));
    l.set_offer_kind((((l.offer_kind() as u32) & !0xf) | ((src.offer_kind() as u32) & 0xf)) as usize);
    write_u32(l.addr(), 0);
    l.set_negotiation_index((0xffff_ffff) as usize);
}

/// Lists the human-managed clubs that should receive news about a player, into `out` (up to `max`), and returns how
/// many.
///
/// - Flag 2: the club of the player's contract (any contract type, `contract_club_any_type`, which stores the lookup in
/// `G_CONTRACT_LOOKUP_RESULT`) when a human manages it (`exe::news_club_has_human_manager` on `G_NEWS`) goes first.
/// - Flag 8: the clubs shortlisting him (`exe::shortlist_manager_collect_interested_clubs` of the manager's
/// `shortlist_manager()`, with 1, 1, 0, into a local list) managed by a human; past `max`, the "Error" box (line 0x3aa4)
/// for each one left out.
/// - Flag 0x10: each of the 16 human manager slots (the last 16 people of the table, from the last one) with a
/// `classification()` and a `club_job()`, when the player's reach (`player_news_reach`) takes him. From his
/// reputations (the player sheet's, otherwise the non-player's; flag 0x200 raises the thresholds): world reputation
/// above 9500 (0x200) or 9200: everyone; above 9000 or 8300: the managers whose nation or club nation is on the
/// continent of the player's nation or of his club job's nation; home or current reputation above 8300 or 7200: the
/// managers whose nation or club nation is the player's nation (by home reputation) or his contract club's nation (by
/// current reputation), England and Scotland reaching each other; otherwise, a player in form (average rating above 9.25
/// - current reputation x 0.00015, or x 0.00025 without 0x200) with current reputation above 3000 and flag 0x80: the
/// contract club's nation; otherwise with flag 0x40: the managers whose club is in the player's contract club's division,
/// when his current reputation is above the division's reputation x 750 (at least 5000; with 0x200) or above the
/// division's reputation x 350 and 2500 (without), or he is in form against 9.0. A full list: the "Error" box (line
/// 0x3b43) and the slots stop.
/// - Then the duplicates are dropped: each later copy of an entry is replaced by the last entry.
///
/// Defect of the original: after a duplicate is replaced by the last entry, the next slot is checked, not the moved
/// entry, so a club listed three times (by flags 2, 8 and 0x10) can stay twice.
/// Original: `transfer_manager_collect_player_news_recipients` (0x8d1da0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn collect_player_news_recipients(this: usize, player: usize, flags: u32, out: *mut usize, max: u32) -> u8 {
    let this = TransferManagerFields(this);
    let player = Staff(player);
    let max = max as u8 as i8;
    let mut n: i8 = 0;
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    if flags & 2 != 0 && contract_club_any_type(player) != 0
        && exe::news_club_has_human_manager(read_usize(G_NEWS), contract_club_any_type(player)) != 0 {
        *out = contract_club_any_type(player);
        n = 1;
    }
    if flags & 8 != 0 {
        exe::shortlist_manager_collect_interested_clubs(this.shortlist_manager(), player, l, 1, 1, 0);
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 {
                break;
            }
            let club = transfer_manager_club_by_id(read_usize(e + 4)); // list entry +4: the club id
            if exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0 {
                if n < max {
                    covered!("sx02_1 shortlisting human club");
                    push_recipient(out, &mut n, club.addr()); // sx02_1: a shortlisting human club
                } else {
                    show_error_box(0xa8d514, 0x3aa4);
                }
            }
        }
    }
    if flags & 0x10 != 0 {
        let reach = player_news_reach(player, flags);
        for k in 0..16 {
            if n == max {
                show_error_box(0xa8d514, 0x3b43);
                break;
            }
            let manager = staff_at((read_i32(G_STAFF_COUNT) - k - 1) as isize);
            if manager.classification() == 0 || manager.club_job().is_null() {
                continue;
            }
            if player_news_reach_takes(&reach, manager, manager.club_job()) {
                push_recipient(out, &mut n, manager.club_job().addr());
            }
        }
    }
    // duplicates: a later copy is replaced by the last entry (the moved entry is not checked again)
    let mut i: i8 = 0;
    if n - 1 > 0 {
        loop {
            let mut j = i + 1;
            while j < n {
                if *out.add(i as usize) == *out.add(j as usize) {
                    n -= 1;
                    *out.add(j as usize) = *out.add(n as usize);
                }
                j += 1;
            }
            i += 1;
            if i >= n - 1 {
                break;
            }
        }
    }
    exe::drop_llist(l);
    n as u8
}

/// Comparer for `collect_player_news_recipients`: side by side from the same state of `G_CONTRACT_LOOKUP_RESULT` and of
/// the output array (`max` entries); checks the count and the list.
pub(crate) unsafe extern "thiscall" fn compare_collect_player_news_recipients(this: usize, player: usize, flags: u32, out: *mut usize, max: u32) -> u8 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, *mut usize, u32) -> u8>(IDX_COLLECT_PLAYER_NEWS_RECIPIENTS);
    let slots = (max as u8 as i8).max(0) as usize;
    let regions = [(G_CONTRACT_LOOKUP_RESULT, 4usize), (out as usize, 4 * slots)];
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side_light(&regions, || o(this, player, flags, out, max),
        || collect_player_news_recipients(this, player, flags, out, max));
    SCOREBOARD.record(equal && r == n, || format!(
        "collect_player_news_recipients(player {:#x}, flags {:#x}): original {} rust {} {:x?} x {:x?}", player, flags, r, n, mo, mr));
    r
}

/// Lists the human-managed clubs that should receive news of an offer, into `out` (up to `max`), and returns how many.
///
/// The target is `target_staff_id()`, the buyer `buyer_club_id()` and the seller the club of the target's contract
/// (not a type-5 contract; the lookup stored in `G_CONTRACT_LOOKUP_RESULT`).
/// - Flag 2: the seller when a human manages it (`exe::news_club_has_human_manager` on `G_NEWS`) goes first.
/// - Flag 1: the buyer when a human manages it.
/// - Flag 4: with a loan contract (`exe::contract_manager_get_loan_contract`) at a club other than the buyer, the club
/// linked to the target's club job (`exe::club_get_linked_b_team` with 1, when its flag comes back 0) or the club job
/// itself, human or not; then the buyers of the rival offers (the slot list at the offer's +0) that are not closed
/// (`offer_is_closed`) and not this offer's slot, when a human manages them; past `max`, the "Error" box (line
/// 0x3936).
/// - Flag 8: with such a loan, the target's club job, human or not; then the human clubs shortlisting the target
/// (`exe::shortlist_manager_collect_interested_clubs` with 1, 1, 1) other than the buyer; past `max`, the box (line
/// 0x3959).
/// - Flag 0x10 (with 0x20, only when `player_aware()`): each of the 16 human manager slots (the last 16 people of the
/// table) with a `classification()` and a `club_job()`, not the buyer without flag 1 nor the seller without flag 2,
/// when the offer's reach (`offer_news_reach`) takes him. The target's reputations (the player sheet's, otherwise the
/// non-player's, a quarter for jobs 8 to 10) against thresholds raised by 3000 - the offer's weighted value
/// (`exe::transfer_offer_get_weighted_value` with 0, 0, 0, 0, 1) x 0.0006 (500 for a `pre_contract()`), each at most
/// 9750: world above 9200 + bonus, everyone; above 8300 + bonus, the managers whose nation or club nation is on the
/// continent of the target's, the seller's or the buyer's nation; home or current above 7200 + bonus, those of the
/// target's nation (home) or the seller's (current), England and Scotland reaching each other, and the buyer's nation
/// unless it is one of those, for a world reputation above the same threshold, a value of at least (the nation's
/// league standard - 10) x 500000 or a target with more than 20 caps for a national side above 5500 reputation;
/// otherwise a target in form (average rating above 9.25 - current reputation x 0.00025) above 3000 with flag 0x80:
/// the seller's nation; otherwise with flag 0x40: the managers in the division of the target's club job (current
/// reputation above its reputation x 350 and 2500, or in form against 9.0) and in the buyer's division (a player job
/// shortlisted by the buyer in a slot of type below 3 for a fee of a million or more, or the reputation a person of the
/// buying club sees, `reputation_seen_by_club`, above the division's reputation x 350 with current reputation above
/// 1500). A full list: the box (line 0x39f3) and the slots stop.
/// - Then the later copies of each entry are zeroed and the zeroes squeezed out, keeping the order.
///
/// Defects of the original: the loan clubs of flags 4 and 8 go in without the human check and without the `max` check.
/// Original: `TRANSFER_MANAGER::collect_offer_news_recipients` (0x8d1130, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn collect_offer_news_recipients(this: usize, o: usize, flags: u32, out: *mut usize, max: u32) -> u8 {
    let this = TransferManagerFields(this);
    let o = Offer(o);
    let max = max as u8 as i8;
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let seller = contract_club_excluding_type5(target.addr());
    let buyer = transfer_manager_club_by_id(o.buyer_club_id());
    let mut n: i8 = 0;
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    let human = |club: usize| exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0;
    if flags & 2 != 0 && seller != 0 && human(seller) {
        *out = seller;
        n = 1;
    }
    if flags & 1 != 0 && human(buyer.addr()) {
        *out.add(n as usize) = buyer.addr();
        n += 1;
    }
    // a loan contract at a club other than the buyer (0x8d1269/0x8d1434: the loan's club id against the buyer's)
    let loan_elsewhere = || {
        exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), target) != 0
            && (buyer.is_null() || Contract(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), target)).club() != read_usize(buyer.addr()))
    };
    if flags & 4 != 0 {
        if target.club_job().is_null() && loan_elsewhere() {
            // fix (CORRECOES 30): the original asks for the second team of no club, and shows the box "Database..cpp 17353" at each bid
            fixed!("0x8d1130", "player {} has a loan and no club: nobody there to be told of the bid", read_i32(target.addr()));
        } else if loan_elsewhere() {
            let mut flag = 0u32;
            let linked = exe::club_get_linked_b_team(target.club_job(), &mut flag, 1);
            *out.add(n as usize) = if linked != 0 && flag == 0 { linked } else { target.club_job().addr() };
            n += 1;
        }
        let rivals = Llist(read_usize(o.addr())); // offer +0: the slot list of the rival offers
        if !rivals.is_null() {
            rivals.set_cursor(rivals.head());
            loop {
                let e = exe::llist_get_next(rivals);
                if e == 0 {
                    break;
                }
                let other = Offer(offer_at(this.addr(), read_usize(e)));
                if offer_is_closed(other) || read_usize(e) == o.slot_index() {
                    continue;
                }
                let club = transfer_manager_club_by_id(other.buyer_club_id());
                if human(club.addr()) {
                    if n < max {
                        covered!("sx02_2 rival bidder");
                        *out.add(n as usize) = club.addr(); // sx02_2: a rival human bidder
                        n += 1;
                    } else {
                        show_error_box(0xa8d514, 0x3936);
                    }
                }
            }
        }
    }
    if flags & 8 != 0 {
        if !target.club_job().is_null() && loan_elsewhere() {
            *out.add(n as usize) = target.club_job().addr();
            n += 1;
        }
        exe::shortlist_manager_collect_interested_clubs(this.shortlist_manager(), target, l, 1, 1, 1);
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 || on(Opt::HidePrivateBids) {
                break;
            }
            let id = read_usize(e + 4); // list entry +4: the club id
            if id == read_usize(buyer.addr()) {
                continue;
            }
            let club = transfer_manager_club_by_id(id);
            if human(club.addr()) {
                if n < max {
                    covered!("sx02_2 shortlisting human club");
                    *out.add(n as usize) = club.addr(); // sx02_2: a shortlisting human club
                    n += 1;
                } else {
                    show_error_box(0xa8d514, 0x3959);
                }
            }
        }
    }
    if flags & 0x10 != 0 && (flags & 0x20 == 0 || o.player_aware() != 0) {
        let reach = offer_news_reach(this, o, target, seller, buyer, flags);
        for k in 0..16 {
            if n == max {
                show_error_box(0xa8d514, 0x39f3);
                break;
            }
            let manager = staff_at((read_i32(G_STAFF_COUNT) - k - 1) as isize);
            let club = manager.club_job();
            if manager.classification() == 0 || club.is_null()
                || flags & 1 == 0 && club == buyer || flags & 2 == 0 && club.addr() == seller {
                continue;
            }
            if offer_news_reach_takes(&reach, manager, club) {
                *out.add(n as usize) = club.addr();
                n += 1;
            }
        }
    }
    // duplicates: the later copies are zeroed, then the zeroes squeezed out
    let count = n as i32;
    let mut i = 0i32;
    while i < count - 1 {
        if *out.add(i as usize) != 0 {
            for j in i + 1..count {
                if *out.add(j as usize) == *out.add(i as usize) {
                    *out.add(j as usize) = 0;
                }
            }
        }
        i += 1;
    }
    let mut kept: i8 = 0;
    for j in 0..count.max(0) {
        let club = *out.add(j as usize);
        if club != 0 {
            *out.add(kept as usize) = club;
            kept += 1;
        }
    }
    exe::drop_llist(l);
    kept as u8
}

/// Comparer for `collect_offer_news_recipients`: side by side from the same state of `G_CONTRACT_LOOKUP_RESULT` and of
/// the output array (`max` entries); checks the count and the list.
pub(crate) unsafe extern "thiscall" fn compare_collect_offer_news_recipients(this: usize, o: usize, flags: u32, out: *mut usize, max: u32) -> u8 {
    let f = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, *mut usize, u32) -> u8>(IDX_COLLECT_OFFER_NEWS_RECIPIENTS);
    let slots = (max as u8 as i8).max(0) as usize;
    let regions = [(G_CONTRACT_LOOKUP_RESULT, 4usize), (out as usize, 4 * slots)];
    let (r, n, equal, mo, mr) = crate::comparison::side_by_side_light(&regions, || f(this, o, flags, out, max),
        || collect_offer_news_recipients(this, o, flags, out, max));
    SCOREBOARD.record(equal && r == n, || format!(
        "collect_offer_news_recipients(offer {:#x}, flags {:#x}): original {} rust {} {:x?} x {:x?}", o, flags, r, n, mo, mr));
    r
}

/// Cancels every offer and every exchange offer for a released player, removes their contract offers and posts the
/// release news (0xfb1) to the clubs involved.
///
/// - The offers for him (`exe::transfer_manager_get_offers_for_player` with 0, into a local list): a future transfer
/// (`offer_status::FUTURE_TRANSFER`) loses its record (`exe::transfer_manager_remove_future_transfer`); each one becomes
/// `offer_status::CANCELLED`, is due again in 10 days (`exe::transfer_manager_schedule_offer` with 10, 0), loses its
/// contract offers (`exe::transfer_manager_close_offer_contract_offers` and `exe::contract_manager_remove_contract_offer`
/// for the target and the buyer), `terms_state()` = 0, and each exchange player loses the contract offer of the offer's
/// slot (`exe::contract_manager_remove_contract_offer_for_transfer`) and his "terms offered" byte (+4 of the list item).
/// A human buyer (`exe::news_club_has_human_manager` on `G_NEWS`) gets news 0xfb1: 0..3 the player and his names, 4 the
/// buyer, 5 the club of his contract (not type 5; 0 without one), 0xc = 0.
/// - The offers he is an exchange player in (`exe::transfer_manager_get_exchange_offers_for_player`, into the same list
/// cleared): a human seller (the club of the target's contract) gets news 0xfb1: 0..3 the player, 4 the seller, 5 the
/// club of the player's contract, 6 the fee, 7 the player's `value()` + the fee, 8..0xb the target and his names, 0xc =
/// 1; then he leaves the offer's exchange (`FN_TRANSFER_OFFER_REMOVE_EXCHANGE_PLAYER`).
/// - The human clubs with news of him (`collect_player_news_recipients` with 0xa, up to 20) not already told get news
/// 0xfb1: 0..3 the player, 5 the club of his contract, 0xc = 2.
///
/// Defect of the original: news slot 5 reads the id of the contract club through a null pointer when the second
/// contract lookup finds none (the exchange and the last news read it with no check at all); a released player always
/// still has his contract here, so it never shows.
/// Original: `TRANSFER_MANAGER::cancel_offers_for_released_player` (0x8df9b0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn cancel_offers_for_released_player(this: usize, player: usize) {
    let this = TransferManagerFields(this);
    let player = Staff(player);
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    let mut told = [0usize; 0x28]; // the original's stack array (0x158..0x1f8)
    let mut k = 0usize;
    let mut news = [0u32; 0x38];
    let n = news.as_mut_ptr() as usize;
    // the id of the club of the player's contract (not type 5), as the original reads it
    let contract_club_id = || read_usize(contract_club_excluding_type5(player.addr())) as u32;
    if exe::transfer_manager_get_offers_for_player(this, player, l, 0) != 0 {
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 {
                break;
            }
            let o = Offer(offer_at(this.addr(), read_usize(e)));
            covered!("sx02_3 released player offers");
            if o.status() == offer_status::FUTURE_TRANSFER {
                exe::transfer_manager_remove_future_transfer(this, o);
            }
            o.set_status(offer_status::CANCELLED); // sx02_3: the offer cancelled
            exe::transfer_manager_schedule_offer(this, o, 10, 0);
            exe::transfer_manager_close_offer_contract_offers(this, o);
            let buyer = transfer_manager_club_by_id(o.buyer_club_id());
            exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), transfer_manager_staff_by_id(o.target_staff_id()), buyer);
            o.set_terms_state(0);
            let exchange = o.exchange_players();
            if !exchange.is_null() {
                exchange.set_cursor(exchange.head());
                loop {
                    let x = exe::llist_get_next(exchange);
                    if x == 0 {
                        break;
                    }
                    exe::contract_manager_remove_contract_offer_for_transfer(read_usize(G_CONTRACT_MANAGER), transfer_manager_staff_by_id(read_usize(x)), o.slot_index());
                    write_u8(x + 4, 0); // exchange item +4: terms offered
                }
            }
            if exe::news_club_has_human_manager(read_usize(G_NEWS), buyer) != 0 {
                exe::new_newsitem(n, 0xfb1, 0);
                set_news_person_slots(n, 0, player);
                set_news_slot(n, 4, o.buyer_club_id() as u32);
                let club = if contract_club_excluding_type5(player.addr()) != 0 { contract_club_id() } else { 0 };
                set_news_slot(n, 5, club);
                set_news_slot(n, 0xc, 0);
                exe::news_send_to_club_manager(read_usize(G_NEWS), n, buyer);
                told[k] = buyer.addr();
                k += 1;
            }
        }
    }
    exe::llist_clear(l);
    if exe::transfer_manager_get_exchange_offers_for_player(this, player, l) != 0 {
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 {
                break;
            }
            let o = Offer(offer_at(this.addr(), read_usize(e)));
            let target = transfer_manager_staff_by_id(o.target_staff_id());
            let seller = contract_club_excluding_type5(target.addr());
            if exe::news_club_has_human_manager(read_usize(G_NEWS), seller) != 0 {
                exe::new_newsitem(n, 0xfb1, 0);
                set_news_person_slots(n, 0, player);
                set_news_slot(n, 4, read_u32(seller));
                set_news_slot(n, 5, contract_club_id());
                set_news_slot(n, 6, o.fee() as u32);
                set_news_slot(n, 7, (player.value() as u32).wrapping_add(o.fee() as u32));
                set_news_person_slots(n, 8, target);
                set_news_slot(n, 0xc, 1);
                exe::news_send_to_club_manager(read_usize(G_NEWS), n, seller);
                told[k] = seller;
                k += 1;
            }
            let remove: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_TRANSFER_OFFER_REMOVE_EXCHANGE_PLAYER);
            remove(o.addr(), player.addr()); // sx02_3: the player leaves the exchange
        }
    }
    let mut clubs = [0usize; 0x14];
    let count = exe::transfer_manager_collect_player_news_recipients(this, player, 0xa, clubs.as_mut_ptr(), 0x14) as i8;
    if count != 0 {
        exe::new_newsitem(n, 0xfb1, 0);
        set_news_person_slots(n, 0, player);
        set_news_slot(n, 5, contract_club_id());
        set_news_slot(n, 0xc, 2);
        for &club in clubs.iter().take(count.max(0) as usize) {
            if !told[..k].contains(&club) {
                exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
            }
        }
    }
    exe::drop_llist(l);
}

/// Comparer for `cancel_offers_for_released_player`: only the original runs (it schedules, removes contract offers
/// and posts news, none of which can run twice).
pub(crate) unsafe extern "thiscall" fn compare_cancel_offers_for_released_player(this: usize, player: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_CANCEL_OFFERS_FOR_RELEASED_PLAYER)(this, player) // simplification: original only
}

/// Posts news 0xfa4, a player's answer to a contract offer from `club`, to the human clubs of the offer and, on a
/// refusal of all of them (`answer` 2), to the best-known clubs he turned down.
///
/// The recipients (`exe::transfer_manager_collect_offer_news_recipients`, up to 30): flags 0x2f; with a `contract`,
/// 0x2d; for answer 3 without one, 0x2d if `club` is the buyer, otherwise 0x2e. None: nothing. With answer 2, the
/// `refused` list (club ids) gives up to three clubs (`keep_three_refused_clubs`). News 0xfa4: 0..3 the person and his
/// names, 4 `other` (-1 without), 5 `club`, 6 the answer, 7 `slot_index()`, 8 `serial()`, 9 `offer_type()`, 0xa
/// `value`, 0xb `fee()`, 0xc..0xf the target and his names, 0x10 the contract's club (-1) and 0x11 its type (6 signed
/// bits; 0), 0x12..0x15 the manager of `other` and his names (-1 each), 0x16..0x19 the manager of `club`, 0x1a and 0x1b
/// the interest flags and the interest x 1000 (`interest_slots`, by the `contract` or the contract offer of the person
/// at `club`, `exe::contract_manager_find_contract_offer`; neither: 0, 0), 0x1c the length of `refused` (0), 0x1d.. the
/// kept clubs. Sent to each recipient (a recipient on answer 2 is struck from the kept clubs) and then to each kept club
/// left.
/// Original: `TRANSFER_MANAGER::post_contract_response_news` (0x8d8e90, transfer_manager.cpp, thiscall, ret 0x20).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn post_contract_response_news(this: usize, person: usize, club: usize, other: usize, answer: u32, o: usize,
                                                                   contract: usize, refused: usize, value: u32) {
    let this = TransferManagerFields(this);
    let (person, club, other, o, contract, refused) = (Staff(person), Club(club), Club(other), Offer(o), Contract(contract), Llist(refused));
    let answer = answer as u8;
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let mut kept = [0usize; 3];
    let mut k = 0usize;
    let mut flags = 0x2f;
    if answer == 2 {
        k = keep_three_refused_clubs(refused, &mut kept);
    } else if !contract.is_null() {
        flags = 0x2d;
    } else if answer == 3 {
        flags = 0x2d + (read_usize(club.addr()) != o.buyer_club_id()) as u32; // sx02_3: an answer to the buyer
    }
    let mut recipients = [0usize; 0x1e];
    let count = exe::transfer_manager_collect_offer_news_recipients(this, o, flags, recipients.as_mut_ptr(), 0x1e) as i8;
    if count == 0 {
        return;
    }
    covered!("sx02_3 contract response news");
    let mut news = [0u32; 0x38];
    let n = news.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfa4, 0);
    set_news_person_slots(n, 0, person);
    set_news_slot(n, 4, if other.is_null() { u32::MAX } else { read_u32(other.addr()) });
    set_news_slot(n, 5, read_u32(club.addr()));
    set_news_slot(n, 6, answer as i8 as i32 as u32);
    set_news_slot(n, 7, o.slot_index() as u32);
    set_news_slot(n, 8, o.serial() as u32);
    set_news_slot(n, 9, o.offer_type() as i8 as i32 as u32);
    set_news_slot(n, 0xa, value);
    set_news_slot(n, 0xb, o.fee() as u32);
    set_news_person_slots(n, 0xc, target);
    if !contract.is_null() {
        set_news_slot(n, 0x10, contract.club() as u32);
        set_news_slot(n, 0x11, (((contract.contract_type() << 2) as i8) >> 2) as i32 as u32);
    } else {
        set_news_slot(n, 0x10, u32::MAX);
        set_news_slot(n, 0x11, 0);
    }
    // the managers of the other club and of the club
    for (base, c) in [(0x12i8, other), (0x16, club)] {
        let manager = if c.is_null() { Staff(0) } else { c.manager() };
        if manager.is_null() {
            for i in 0..4 {
                set_news_slot(n, base + i, u32::MAX);
            }
        } else {
            set_news_person_slots(n, base, manager);
        }
    }
    let (interest_flags, interest) = if !contract.is_null() {
        interest_slots(this, person, club, o, contract)
    } else {
        let offered = Contract(exe::contract_manager_find_contract_offer(read_usize(G_CONTRACT_MANAGER), read_u32(person.addr()), read_u32(club.addr())));
        if offered.is_null() { (0, 0) } else { interest_slots(this, person, club, o, offered) }
    };
    set_news_slot(n, 0x1a, interest_flags);
    set_news_slot(n, 0x1b, interest);
    set_news_slot(n, 0x1c, if refused.is_null() { 0 } else { refused.count() as i32 as u32 });
    for (i, &c) in kept.iter().take(k).enumerate() {
        set_news_slot(n, 0x1d + i as i8, read_u32(c));
    }
    for &r in recipients.iter().take(count.max(0) as usize) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, r);
        if answer == 2 {
            if let Some(i) = kept[..k].iter().position(|&c| c == r) {
                kept[i] = 0;
            }
        }
    }
    for &c in kept.iter().take(k) {
        if c != 0 {
            exe::news_send_to_club_manager(read_usize(G_NEWS), n, c);
        }
    }
}

/// Comparer for `post_contract_response_news`: only the original runs (the news goes to the managers' inboxes).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn compare_post_contract_response_news(this: usize, person: usize, club: usize, other: usize, answer: u32, o: usize,
                                                                           contract: usize, refused: usize, value: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, usize, usize, usize, u32)>(IDX_POST_CONTRACT_RESPONSE_NEWS)(this, person, club, other, answer, o, contract, refused, value) // simplification: original only
}

/// Collects the past transfers from the first day of `start_month`/`start_year` to `end_month`/`end_year` into the
/// caller's growable array `*list`, whose `*count` is the capacity on entry and the number collected on exit.
///
/// - The caller's array already covering the range (start after its first record's date and the 28th of the end month
/// before its last one, the dates through `exe::date_date_549f70`): nothing, `*count` unchanged. With no array,
/// `*count` = 0.
/// - The records in memory (`past_transfers()`, `past_transfer_count()`, 37 bytes each, in date order): up to the first
/// one past the end month; those from the start month on are copied (`append_past_transfer`, box line 0x291f).
/// - Then each year from the start year to the end year: the file `transfers_<year>.tmp` in CM3_TEMP
/// (`exe::utils_build_file_path`, the name written into 0xde1f64), read record by record (`exe::crt_fread` of 37
/// bytes) up to the first one past the end month, copying those from the start month on (box line 0x295f); closed.
/// Original: `TRANSFER_MANAGER::get_past_transfers` (0x8cc030, transfer_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn get_past_transfers(this: usize, start_month: u32, start_year: u32, end_month: u32, end_year: u32,
                                                          list: *mut usize, count: *mut i32) {
    let this = TransferManagerFields(this);
    let (start, end) = ((start_month, start_year), (end_month, end_year));
    let mut n = 0i32;
    if *list == 0 {
        *count = 0;
    }
    if *list != 0 && *count > 0 {
        // the dates compared by year (unsigned) and day of the year (signed)
        let after = |d: usize, r: usize| {
            let (y, ry) = (read_u16(d + cm_date::YEAR), read_u16(r + cm_date::YEAR));
            y > ry || y == ry && read_i16(d) > read_i16(r)
        };
        let mut date = [0u16; 4];
        let first = *list + past_transfer::DATE;
        if after(exe::date_date_549f70(&mut date, 1, start_month, start_year, u32::MAX), first) {
            let last = *list + (*count as usize - 1) * PAST_TRANSFER_SIZE + past_transfer::DATE;
            if after(last, exe::date_date_549f70(&mut date, 0x1c, end_month, end_year, u32::MAX)) {
                covered!("sx02_4 already covered");
                return;
            }
        }
    }
    for i in 0..this.past_transfer_count() as i32 {
        let r = this.past_transfers() + i as usize * PAST_TRANSFER_SIZE;
        let (past_end, inside) = past_transfer_in_range(r, start, end);
        if past_end {
            break;
        }
        if inside {
            append_past_transfer(list, count, &mut n, r, 0x291f); // sx02_4: a record in memory
        }
    }
    if start_year as u16 <= end_year as u16 {
        let mut record = [0u8; PAST_TRANSFER_SIZE];
        let r = record.as_mut_ptr() as usize;
        exe::date_date_54a110(r + past_transfer::DATE);
        let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        for year in start_year as u16..=end_year as u16 {
            format(0xde1f64, 0xa8ea38, year as u32); // "transfers_%d.tmp"
            let file = exe::crt_fopen(exe::utils_build_file_path(0x987da0, 0xde1f64), 0x98f928); // "CM3_TEMP", "rb"
            if file == 0 {
                continue;
            }
            covered!("sx02_4 yearly file");
            while exe::crt_fread(r, PAST_TRANSFER_SIZE as u32, 1, file) == 1 {
                let (past_end, inside) = past_transfer_in_range(r, start, end);
                if past_end {
                    break;
                }
                if inside {
                    append_past_transfer(list, count, &mut n, r, 0x295f); // sx02_4: a record from the file
                }
            }
            exe::crt_fclose(file);
        }
    }
    *count = n;
}

/// Comparer for `get_past_transfers`: the copy runs first on a copy of the caller's array (allocated with the game's
/// `exe::crt_malloc`, freed afterwards), then the original on the real one; checks the count and the records.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn compare_get_past_transfers(this: usize, start_month: u32, start_year: u32, end_month: u32, end_year: u32,
                                                                  list: *mut usize, count: *mut i32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, *mut usize, *mut i32)>(IDX_GET_PAST_TRANSFERS);
    let (mut copy, mut copy_count) = (0usize, *count);
    if *list != 0 {
        let bytes = (*count).max(0) as usize * PAST_TRANSFER_SIZE;
        copy = exe::crt_malloc(bytes.max(1) as u32);
        core::ptr::copy_nonoverlapping(*list as *const u8, copy as *mut u8, bytes);
    }
    crate::rng::pause_trace(|| get_past_transfers(this, start_month, start_year, end_month, end_year, &mut copy, &mut copy_count));
    o(this, start_month, start_year, end_month, end_year, list, count);
    let n = (*count).max(0) as usize * PAST_TRANSFER_SIZE;
    let same = copy_count == *count && (n == 0 || core::slice::from_raw_parts(*list as *const u8, n) == core::slice::from_raw_parts(copy as *const u8, n));
    SCOREBOARD.record(same, || format!("get_past_transfers({}/{} .. {}/{}): original {} rust {}", start_month, start_year, end_month, end_year, *count, copy_count));
    if copy != 0 {
        exe::crt_free(copy);
    }
}

/// The reach of news about `player` (see `collect_player_news_recipients`, flag 0x10).
pub(crate) unsafe fn player_news_reach(player: Staff, flags: u32) -> PlayerNewsReach {
    let mut r = PlayerNewsReach::default();
    if contract_club_excluding_type5(player.addr()) != 0 {
        r.league = Club(contract_club_excluding_type5(player.addr())).division().addr();
    }
    let sheet = player.player();
    let non_player = player.non_player();
    let (current, home, world) = if !sheet.is_null() {
        (sheet.current_reputation(), sheet.home_reputation(), sheet.world_reputation())
    } else if !non_player.is_null() {
        (non_player.current_reputation(), non_player.home_reputation(), non_player.world_reputation())
    } else {
        (0, 0, 0)
    };
    // flag 0x200: the higher thresholds (everyone, continent, nation) and the gentler form slope
    let wide = flags & 0x200 != 0;
    let (everyone, continent, nation, slope) = if wide {
        (0x251c, 0x2328, 0x206c, read_f64(rdata::F64_0_00015)) // f64 0.00015
    } else {
        (0x23f0, 0x206c, 0x1c20, read_f64(rdata::F64_0_00025))
    };
    // in form: the average rating (PlayerStats category 2, field 0x12) above `base` - current reputation x slope
    let in_form = |base: f64| {
        !sheet.is_null() && exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), sheet, 2, 0x12, 6.5) > base - current as i32 as f64 * slope
    };
    if world > everyone {
        r.everyone = true;
    } else if world > continent {
        r.continental = true;
        let n = player.nation();
        if !n.is_null() {
            r.continents[0] = n.continent();
        }
        let club = player.club_job();
        if !club.is_null() && !club.nation().is_null() {
            r.continents[1] = club.nation().continent();
        }
    } else if home > nation || current > nation {
        covered!("sx02_1 national reach");
        r.national = true; // sx02_1: national by reputation
        if home > nation {
            r.nations[0] = player.nation().addr();
        }
        if current > nation {
            r.nations[1] = player_contract_club_nation(player);
        }
    } else if in_form(read_f64(rdata::F64_9_25)) && sheet.current_reputation() > 3000 && flags & 0x80 != 0 {
        // f64 9.25: a player in form with some reputation reaches his club's nation
        r.national = true;
        r.nations[1] = player_contract_club_nation(player);
    } else if flags & 0x40 != 0 && r.league != 0 {
        let reputation = Competition(r.league).reputation() as i32;
        let current = current as i32;
        // f64 9.0 for the form
        r.division = if wide {
            current > (reputation * 750).max(5000) || in_form(read_f64(rdata::F64_9)) // sx02_1: division by reputation
        } else {
            (current > reputation * 350 && current > 2500) || in_form(read_f64(rdata::F64_9)) // sx02_1: division form
        };
    }
    r
}

/// Whether the reach takes the human `manager` of `club`.
pub(crate) unsafe fn player_news_reach_takes(r: &PlayerNewsReach, manager: Staff, club: Club) -> bool {
    let (nation, club_nation) = (manager.nation(), club.nation());
    if r.everyone {
        return true;
    }
    if r.continental {
        let a = if nation.is_null() { 0 } else { nation.continent() };
        let b = if club_nation.is_null() { 0 } else { club_nation.continent() };
        return a != 0 && r.continents.contains(&a) || b != 0 && r.continents.contains(&b);
    }
    if r.national {
        let (n, c) = (nation.addr(), club_nation.addr());
        if n != 0 && r.nations.contains(&n) || c != 0 && r.nations.contains(&c) {
            return true;
        }
        if n == 0 {
            return false;
        }
        // England and Scotland reach each other through the manager's own nation
        let (id, england, scotland) = (read_usize(n), read_usize(KEY_NATION_ENGLAND), read_usize(KEY_NATION_SCOTLAND));
        let any_is = |key: usize| r.nations.iter().any(|&x| x != 0 && read_usize(x) == key);
        return id == england && any_is(scotland) || id == scotland && any_is(england);
    }
    r.division && club.division().addr() == r.league
}

/// Appends `club` to the recipients array `out` at `n` and counts it.
pub(crate) unsafe fn push_recipient(out: *mut usize, n: &mut i8, club: usize) {
    *out.add(*n as usize) = club;
    *n += 1;
}

/// The reputation of `target` as a fake person of the buying club sees it (`exe::database_get_staff_reputation_for_viewer`
/// with a person record on the stack: id 0, the buyer as club job, the buyer's nation, no second nation, no player or
/// non-player sheet, the five dates constructed; the rest is left uninitialised by the original and is not read).
pub(crate) unsafe fn reputation_seen_by_club(target: Staff, buyer: Club) -> i32 {
    let mut viewer = [0u8; staff::SIZE];
    let v = Staff(viewer.as_mut_ptr() as usize);
    // +0x31: the date after DATE_JOINED_NATION [inference: the nation contract end]
    for date in [staff::DATE_OF_BIRTH, staff::DATE_JOINED_NATION, 0x31, staff::DATE_JOINED_CLUB, staff::DATE_EXPIRES_CLUB] {
        exe::date_date_54a110(v.addr() + date);
    }
    write_usize(v.addr() + staff::CLUB_JOB, buyer.addr());
    write_usize(v.addr() + staff::NATION, buyer.nation().addr());
    write_usize(v.addr() + staff::NON_PLAYER, 0);
    write_usize(v.addr() + staff::PLAYER, 0);
    write_usize(v.addr() + staff::SECOND_NATION, 0);
    write_usize(v.addr(), 0);
    exe::database_get_staff_reputation_for_viewer(target, v, target.player().is_null() as u32) as i32
}

/// The reach of news about offer `o` (see `collect_offer_news_recipients`, flag 0x10).
pub(crate) unsafe fn offer_news_reach(this: TransferManagerFields, o: Offer, target: Staff, seller: usize, buyer: Club, flags: u32) -> OfferNewsReach {
    let mut r = OfferNewsReach::default();
    // a player job, the buyer shortlisting him in a first-team slot (slot type below 3) and a fee of a million or more
    let entry = exe::shortlist_manager_find_club_shortlist_entry(this.shortlist_manager(), buyer, target, 0, 0);
    r.buyer_division = exe::database_is_player_job(o.job_type() as i8) != 0 && entry != 0
        && read_u8(entry + shortlist_slot::FLAGS) & 0x1e < 6 && o.fee() as i32 >= 1_000_000;
    if !target.club_job().is_null() {
        r.target_league = target.club_job().division().addr();
    }
    r.buyer_league = buyer.division().addr();
    let sheet = target.player();
    let non_player = target.non_player();
    let (mut current, mut home, mut world) = (0i16, 0i16, 0i16);
    if !sheet.is_null() {
        (current, home, world) = (sheet.current_reputation(), sheet.home_reputation(), sheet.world_reputation());
    } else if !non_player.is_null() {
        (current, home, world) = (non_player.current_reputation(), non_player.home_reputation(), non_player.world_reputation());
        if matches!(o.job_type(), 8..=10) {
            // jobs 8 to 10: a quarter of the reputations
            let quarter = |x: i16| ftol_x87(x as i32 as f64 * read_f64(rdata::F64_0_25)) as i16;
            (current, home, world) = (quarter(current), quarter(home), quarter(world));
        }
    }
    // the bonus: 3000 - offer value x 0.0006 (500 for a pre-contract); each threshold is at most 9750
    let bonus = if o.pre_contract() == 0 {
        let value = exe::transfer_offer_get_weighted_value(o, 0, 0, 0, 0, 1);
        ftol_x87(read_f64(rdata::F64_3000) - value as f64 * read_f64(rdata::F64_0_0006)) as i16 as i32 // f64 3000.0, 0.0006
    } else {
        500
    };
    let cap = |t: i32| t.min(0x2616);
    let (current, home, world) = (current as i32, home as i32, world as i32);
    let national = cap(bonus + 0x1c20);
    let in_form = |base: f64| {
        !sheet.is_null() && exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), sheet, 2, 0x12, 6.5) > base - current as f64 * read_f64(rdata::F64_0_00025)
    };
    if world > cap(bonus + 0x23f0) {
        r.everyone = true;
    } else if world > cap(bonus + 0x206c) {
        r.continental = true;
        if !target.nation().is_null() {
            r.continents[0] = target.nation().continent();
        }
        if seller != 0 && !Club(seller).nation().is_null() {
            r.continents[1] = Club(seller).nation().continent();
        }
        if !buyer.nation().is_null() {
            r.continents[2] = buyer.nation().continent();
        }
    } else if home > national || current > national {
        covered!("sx02_2 national reach");
        r.national = true; // sx02_2: national by reputation
        if home > national {
            r.nations[0] = target.nation().addr();
        }
        if current > national && seller != 0 {
            r.nations[1] = Club(seller).nation().addr();
        }
        let buyer_nation = buyer.nation();
        if buyer_nation.addr() != r.nations[0] && buyer_nation.addr() != r.nations[1]
            && (world > national
                || exe::transfer_offer_get_weighted_value(o, 0, 0, 0, 0, 1) >= (buyer_nation.league_standard() as i8 as i32 - 10) * 500_000
                || !target.national_job().is_null() && target.int_apps() > 20 && target.national_job().reputation() as i16 > 5500) {
            // sx02_2: the buyer's nation for a big name, a big fee for its league or a capped international
            r.nations[2] = buyer_nation.addr();
        }
    } else if in_form(read_f64(rdata::F64_9_25)) && current > 3000 && flags & 0x80 != 0 {
        // f64 9.25: a player in form with some reputation reaches the seller's nation
        r.national = true;
        if seller != 0 {
            r.nations[1] = Club(seller).nation().addr();
        }
    } else if flags & 0x40 != 0 {
        if r.target_league != 0 {
            let limit = Competition(r.target_league).reputation() as i32 * 350;
            // f64 9.0 for the form
            if current > limit && current > 2500 || in_form(read_f64(rdata::F64_9)) {
                r.target_division = true; // sx02_2: the target's division
            }
        }
        if r.buyer_league != 0 && reputation_seen_by_club(target, buyer) > Competition(r.buyer_league).reputation() as i32 * 350 && current > 1500 {
            r.buyer_division = true;
        }
    }
    r
}

/// Whether the offer's reach takes the human `manager` of `club`.
pub(crate) unsafe fn offer_news_reach_takes(r: &OfferNewsReach, manager: Staff, club: Club) -> bool {
    let (nation, club_nation) = (manager.nation(), club.nation());
    if r.everyone {
        return true;
    }
    if r.continental {
        let a = if nation.is_null() { 0 } else { nation.continent() };
        let b = if club_nation.is_null() { 0 } else { club_nation.continent() };
        return a != 0 && r.continents.contains(&a) || b != 0 && r.continents.contains(&b);
    }
    if r.national {
        let (n, c) = (nation.addr(), club_nation.addr());
        if n != 0 && r.nations.contains(&n) || c != 0 && r.nations.contains(&c) {
            return true;
        }
        if n == 0 {
            return false;
        }
        // England and Scotland reach each other through the manager's own nation
        let (id, england, scotland) = (read_usize(n), read_usize(KEY_NATION_ENGLAND), read_usize(KEY_NATION_SCOTLAND));
        let any_is = |key: usize| r.nations.iter().any(|&x| x != 0 && read_usize(x) == key);
        return id == england && any_is(scotland) || id == scotland && any_is(england);
    }
    let league = club.division().addr();
    r.target_division && league == r.target_league || r.buyer_division && league == r.buyer_league
}

/// The clubs of the `refused` list (club ids) kept for the news of a player's answer: the first three, then each later
/// one replaces the lowest-reputation kept club (the first of equals) when its reputation is higher.
pub(crate) unsafe fn keep_three_refused_clubs(refused: Llist, kept: &mut [usize; 3]) -> usize {
    let mut k = 0usize;
    if refused.is_null() || refused.count() == 0 {
        return 0;
    }
    refused.set_cursor(refused.head());
    loop {
        let e = exe::llist_get_next(refused);
        if e == 0 {
            return k;
        }
        let club = transfer_manager_club_by_id(read_usize(e));
        if k < 3 {
            kept[k] = club.addr();
            k += 1;
            continue;
        }
        let (mut lowest, mut at) = (0x2711i16, None);
        for (i, &c) in kept.iter().enumerate() {
            let reputation = Club(c).reputation() as i16;
            if reputation < lowest {
                (lowest, at) = (reputation, Some(i));
            }
        }
        if club.reputation() as i16 > lowest {
            if let Some(i) = at {
                kept[i] = club.addr(); // sx02_3: a better-known refused club
            }
        }
    }
}

/// The player's interest in joining `club` (`exe::shortlist_manager_staff_interest_in_joining_club` with 0, the loan
/// flag and the squad status of `contract`, the high nibble of `contract::SQUAD_STATUS`): (its out flags, interest x
/// 1000 truncated).
pub(crate) unsafe fn interest_slots(this: TransferManagerFields, person: Staff, club: Club, o: Offer, contract: Contract) -> (u32, u32) {
    let mut flags = 0u32;
    let interest = exe::shortlist_manager_staff_interest_in_joining_club(this.shortlist_manager(), person, club, 0,
        (o.offer_type() == 1) as u32, (contract.squad_status() >> 4) as u32, &mut flags as *mut u32 as u32) as f32;
    (flags, ftol_x87(interest as f64 * read_f64(rdata::F64_1000)) as u32)
}

/// Whether the past transfer record `r` is due within the months asked: (past the end: stop, inside the range).
/// The year of its date (unsigned) against the end year, then the month (`exe::date_get_month`, signed) when equal;
/// then the same against the start.
pub(crate) unsafe fn past_transfer_in_range(r: usize, start: (u32, u32), end: (u32, u32)) -> (bool, bool) {
    let year = read_u16(r + past_transfer::DATE + cm_date::YEAR);
    if year > end.1 as u16 || year == end.1 as u16 && exe::date_get_month(r + past_transfer::DATE) as i8 > end.0 as i8 {
        return (true, false);
    }
    let inside = year > start.1 as u16 || year == start.1 as u16 && exe::date_get_month(r + past_transfer::DATE) as i8 >= start.0 as i8;
    (false, inside)
}

/// Appends record `r` to the caller's array `*list` (`*capacity` entries; it grows by 100 through the game's
/// `exe::crt_realloc`/`exe::crt_malloc`, the "Memory Allocation Error" box at `row` when it fails) at index `n`.
pub(crate) unsafe fn append_past_transfer(list: *mut usize, capacity: *mut i32, n: &mut i32, r: usize, row: u32) {
    if *n == *capacity {
        *capacity += 100;
        let bytes = (*capacity as usize * PAST_TRANSFER_SIZE) as u32;
        *list = if *list != 0 { exe::crt_realloc(*list, bytes) } else { exe::crt_malloc(bytes) };
        if *list == 0 {
            show_out_of_memory_box(row, 0xa8ecb8); // "TRANSFER_MANAGER::get_past_transfers() : cannot malloc transfers"
        }
    }
    let to = *list + *n as usize * PAST_TRANSFER_SIZE;
    *n += 1;
    core::ptr::copy_nonoverlapping(r as *const u8, to as *mut u8, past_transfer::DATE);
    let mut tmp = [0u8; 8];
    exe::date_operator_3d(to + past_transfer::DATE, tmp.as_mut_ptr() as usize, r + past_transfer::DATE);
}

/// The nation of the player's contract club (not a type-5 contract), 0 without one; two contract lookups, as the
/// original does (the first only checks that there is a club).
pub(crate) unsafe fn player_contract_club_nation(player: Staff) -> usize {
    if contract_club_excluding_type5(player.addr()) == 0 {
        return 0;
    }
    Club(contract_club_excluding_type5(player.addr())).nation().addr()
}

/// How far news about a player reaches the human managers (flag 0x10 of `collect_player_news_recipients`), worked out
/// from his reputations: every human manager, those of the same continent, of the same nation (England and Scotland
/// count as one), or those whose club plays in the player's club's division.
#[derive(Default)]
pub(crate) struct PlayerNewsReach {
    pub(crate) everyone: bool,
    pub(crate) continental: bool,
    pub(crate) national: bool,
    pub(crate) division: bool,
    /// The continent of the player's nation and of his club job's nation.
    pub(crate) continents: [usize; 2],
    /// The player's nation (by home reputation) and his contract club's nation (by current reputation or form).
    pub(crate) nations: [usize; 2],
    /// The division of the player's contract club (not a type-5 contract).
    pub(crate) league: usize,
}

/// How far news about an offer reaches the human managers (flag 0x10 of `collect_offer_news_recipients`), worked out
/// from the target's reputations and the offer's value.
#[derive(Default)]
pub(crate) struct OfferNewsReach {
    pub(crate) everyone: bool,
    pub(crate) continental: bool,
    pub(crate) national: bool,
    pub(crate) target_division: bool,
    pub(crate) buyer_division: bool,
    /// The continent of the target's nation, of the seller's nation and of the buyer's nation.
    pub(crate) continents: [usize; 3],
    /// The target's nation (by home reputation), the seller's nation (by current reputation or form) and the buyer's
    /// nation (a big name, a big fee or a capped international).
    pub(crate) nations: [usize; 3],
    /// The division of the target's club job.
    pub(crate) target_league: usize,
    /// The division of the buying club.
    pub(crate) buyer_league: usize,
}

pub(crate) const FN_TRANSFER_OFFER_REMOVE_EXCHANGE_PLAYER: usize = 0x8e81a0;

/// Builds the transfer manager, for a new game (`stream` 0) or from the saved game.
///
/// - The 150 day buckets at +0x18 (LLISTs of 14 bytes, `exe::crt_vector_constructor_iterator`), the date
/// `current_date()` (`exe::date_date_54a110`) and the inline lists `INSTALMENTS` and `FREE_TRANSFER_QUEUE`
/// (`exe::new_llist`).
/// - The CD check (`find_game_cd`, the no-CD patch read at 0x8bbaf2 and 0x8bbb34).
/// - The offers and negotiations (+0..+0x14), the past transfers, the next-sale percentages, both appearance money
/// arrays, the future transfers, the work permits (pointers, capacities and counts) and the loan negotiations zeroed;
/// `day_cursor()` 0; `current_date()` = a date built with 0, 0 (`exe::new_date`, `exe::date_operator_3d`);
/// `current_slice()` 0.
/// - The transfer rules (`setup_transfer_rules`).
/// - `person_flags()` = calloc(`G_STAFF_COUNT`, 8) and `season_loan_counts()` = calloc(`G_CLUB_COUNT`, 16); either
/// failing: the "Memory Allocation Error" box (lines 0xa3 and 0xab) and the construction stops there.
/// - `lowest_free_slot()` = −1.
/// - With a `stream`, the manager is read from the saved game (`FN_TRANSFER_MANAGER_LOAD_FROM_DISK`); when that
/// works, nothing else. Otherwise a new Shortlist_Manager (`exe::crt_operator_new` of 0xe0 bytes, its constructor with
/// 0) in `shortlist_manager()`; none: the box (line 0xc0) and stop; then the work permits (`init_work_permits`).
///
/// Returns this.
/// Original: `TRANSFER_MANAGER::TRANSFER_MANAGER` (0x8bba30, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn construct_transfer_manager(this: usize, stream: usize) -> usize {
    let tm = TransferManagerFields(this);
    exe::crt_vector_constructor_iterator(this + transfer_manager_fields::SCHEDULE_BUCKETS, 0xe, 0x96, FN_LLIST_LLIST, FN_LLIST_DESTRUCTOR_LLIST); // the day buckets
    exe::date_date_54a110(this + transfer_manager_fields::CURRENT_DATE);
    exe::new_llist(this + transfer_manager_fields::INSTALMENTS);
    exe::new_llist(this + transfer_manager_fields::FREE_TRANSFER_QUEUE);
    find_game_cd(0x8bbaf2, 0x8bbb34);
    for field in [0x0usize, 0x8, 0x4, 0xc, 0x14, 0x10, // the offer and negotiation arrays
                  transfer_manager_fields::PAST_TRANSFERS, transfer_manager_fields::PAST_TRANSFER_COUNT, 0x866, // 0x866: past transfer capacity
                  transfer_manager_fields::NEXT_SALE_PERCENTAGES, transfer_manager_fields::NEXT_SALE_PERCENTAGE_COUNT, 0x884, // 0x884: their capacity
                  transfer_manager_fields::APPEARANCE_MONEY, transfer_manager_fields::APPEARANCE_MONEY_COUNT, 0x890, // 0x890: their capacity
                  transfer_manager_fields::INTERNATIONAL_APPEARANCE_MONEY, transfer_manager_fields::INTERNATIONAL_APPEARANCE_MONEY_COUNT, 0x89c, // 0x89c: their capacity
                  transfer_manager_fields::FUTURE_TRANSFERS, transfer_manager_fields::FUTURE_TRANSFER_COUNT, 0x924, // 0x924: their capacity
                  transfer_manager_fields::WORK_PERMITS, transfer_manager_fields::WORK_PERMIT_COUNT, 0x942, // 0x942: their capacity
                  transfer_manager_fields::LOAN_NEGOTIATIONS] {
        write_u32(this + field, 0);
    }
    tm.set_day_cursor(0);
    let (mut start, mut result) = ([0u8; 8], [0u8; 8]);
    let d = exe::new_date(start.as_mut_ptr() as usize, 0, 0);
    exe::date_operator_3d(this + transfer_manager_fields::CURRENT_DATE, result.as_mut_ptr() as usize, d);
    tm.set_current_slice(0);
    setup_transfer_rules(this);
    let flags = exe::crt_calloc(read_u32(G_STAFF_COUNT), 8);
    write_usize(this + transfer_manager_fields::PERSON_FLAGS, flags);
    if flags == 0 {
        show_out_of_memory_box(0xa3, 0xa8d4cc); // "TRANSFER_MANAGER::constructor() : cannot malloc staff information array"
        return this;
    }
    let loans = exe::crt_calloc(read_u32(G_CLUB_COUNT), 0x10);
    write_usize(this + transfer_manager_fields::SEASON_LOAN_COUNTS, loans);
    if loans == 0 {
        show_out_of_memory_box(0xab, 0xa8d484); // "TRANSFER_MANAGER::constructor() : cannot malloc club information array"
        return this;
    }
    write_i32(this + transfer_manager_fields::LOWEST_FREE_SLOT, -1);
    if stream != 0 {
        let load: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_TRANSFER_MANAGER_LOAD_FROM_DISK);
        if load(this, stream) != 0 {
            covered!("sx02b_1 loaded from the saved game");
            return this;
        }
    }
    covered!("sx02b_1 new transfer manager");
    let mut shortlist = exe::crt_operator_new(0xe0);
    if shortlist != 0 {
        let construct: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_SHORTLIST_MANAGER_CONSTRUCTOR);
        shortlist = construct(shortlist, 0);
    }
    write_usize(this + transfer_manager_fields::SHORTLIST_MANAGER, shortlist);
    if shortlist == 0 {
        show_out_of_memory_box(0xc0, 0xa8d440); // "TRANSFER_MANAGER::constructor() : cannot create shortlist manager"
        return this;
    }
    init_work_permits(this); // sx02b_1: the work permits of a new manager
    this
}

/// Comparer for `construct_transfer_manager`: only the original runs (it builds the rules objects and the shortlist
/// manager, which cannot be built twice).
pub(crate) unsafe extern "thiscall" fn compare_construct_transfer_manager(this: usize, stream: usize) -> usize {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> usize>(IDX_CONSTRUCT_TRANSFER_MANAGER)(this, stream) // simplification: original only
}

/// Builds the 28 transfer rules objects and the sorted table of all their window dates.
///
/// - Each object (`exe::crt_operator_new` of 0x19 bytes; when it fails the slot stays 0 and nothing is built): slot 0
/// the European rules (`FN_EUROPEAN_TRANSFER_RULES_CONSTRUCTOR` with 0, −1, `KEY_CONTINENT_EUROPE`, 2, 0), then the
/// 27 national ones of `NATIONAL_TRANSFER_RULES` (id, the nation, −1, 1, 0), in that order.
/// - `transfer_window_count()` = the sum of 2 × the window count (signed byte +8) of each object; `transfer_windows()`
/// = malloc of 4 × that (none: the "Memory Allocation Error" box, line 0x3bdf, and nothing more), filled with the
/// opening and closing date of each window (`collect_transfer_window_dates`) and sorted by month, then day
/// (`exe::crt_qsort` with 0x8e5590).
/// Original: `TRANSFER_MANAGER::setup_transfer_rules` (0x8d26b0, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn setup_transfer_rules(this: usize) {
    let slot = |k: usize| this + transfer_manager_fields::TRANSFER_RULES + 4 * k;
    let mut rules = exe::crt_operator_new(TRANSFER_RULES_OBJECT_SIZE);
    if rules != 0 {
        let construct: unsafe extern "thiscall" fn(usize, u32, i32, usize, u32, u32) -> usize = core::mem::transmute(FN_EUROPEAN_TRANSFER_RULES_CONSTRUCTOR);
        rules = construct(rules, 0, -1, read_usize(KEY_CONTINENT_EUROPE), 2, 0);
    }
    write_usize(slot(0), rules);
    for &(k, id, constructor, nation) in NATIONAL_TRANSFER_RULES.iter() {
        let mut rules = exe::crt_operator_new(TRANSFER_RULES_OBJECT_SIZE);
        if rules != 0 {
            let construct: unsafe extern "thiscall" fn(usize, u32, usize, i32, u32, u32) -> usize = core::mem::transmute(constructor);
            rules = construct(rules, id, read_usize(nation), -1, 1, 0); // sx02b_1: a national rules object
        }
        write_usize(slot(k), rules);
    }
    let dates = collect_transfer_window_dates(this);
    write_usize(this + transfer_manager_fields::TRANSFER_WINDOW_COUNT, dates.len());
    let table = exe::crt_malloc((dates.len() * 4) as u32);
    write_usize(this + transfer_manager_fields::TRANSFER_WINDOWS, table);
    if table == 0 {
        show_out_of_memory_box(0x3bdf, 0xa8f530); // "TRANSFER_MANAGER::setup_transfer_rules() : cannot malloc deadline dates"
        return;
    }
    core::ptr::copy_nonoverlapping(dates.as_ptr(), table as *mut usize, dates.len());
    exe::crt_qsort(table, dates.len() as u32, 4, 0x8e5590usize);
}

/// Comparer for `setup_transfer_rules`: only the original runs (it allocates the rules objects); then the window
/// table is rebuilt from its objects (`collect_transfer_window_dates`, sorted with the same qsort) and checked against
/// the original's, and each national object's nation (`transfer_rules::NATION_ID`, the nation's record: the base
/// constructor 0x8e84a0 stores `G_NATION_TABLE + id × nation::SIZE` for the id its key holds) against its key.
pub(crate) unsafe extern "thiscall" fn compare_setup_transfer_rules(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_SETUP_TRANSFER_RULES)(this);
    let tm = TransferManagerFields(this);
    let mut plan = collect_transfer_window_dates(this);
    if !plan.is_empty() {
        exe::crt_qsort(plan.as_mut_ptr() as usize, plan.len() as u32, 4, 0x8e5590usize);
    }
    let n = tm.transfer_window_count();
    let same_table = n == plan.len() && tm.transfer_windows() != 0
        && core::slice::from_raw_parts(tm.transfer_windows() as *const usize, n) == plan.as_slice();
    let wrong_nation = NATIONAL_TRANSFER_RULES.iter().find(|&&(k, _, _, nation)| {
        let rules = transfer_rules_at(tm, k);
        rules != 0 && read_usize(rules + transfer_rules::NATION_ID) != read_usize(G_NATION_TABLE) + read_usize(nation) * nation::SIZE
    });
    SCOREBOARD.record(same_table && wrong_nation.is_none(), || format!(
        "setup_transfer_rules: {} window dates (plan {}), table equal {}, rules slot with another nation {:?}",
        n, plan.len(), same_table, wrong_nation.map(|r| {
            let rules = transfer_rules_at(tm, r.0);
            (r.0, read_usize(rules + transfer_rules::NATION_ID), read_usize(r.3), read_usize(G_NATION_TABLE))
        })));
}

/// Moves the past transfers older than a year to the yearly files and shrinks the array.
///
/// - The cut-off is today (`G_CURRENT_DATE`) less 52 weeks (`exe::date_sub_weeks`). The records in front dated before
/// it (`count_past_transfers_before`) are appended (`exe::crt_fwrite` of 37 bytes) to `transfers_<year>.tmp` in
/// CM3_TEMP (the name sprintf'ed into 0xde1f64, `exe::utils_build_file_path`, `exe::crt_fopen` "ab"), one file open at
/// a time, closed when the year changes and at the end.
/// - A file that does not open: the "Error" box (line 0x1332); a write that fails: the "Error" box (line 0x133c).
/// - With records moved: a new array (malloc of 37 × (left + 100); none: the "Memory Allocation Error" box, line
/// 0x135d, and the array stays as it was) gets the records left, the old one is freed; count = left, capacity = left +
/// 100.
///
/// Defects of the original: after a file fails to open, the other records of that year count as moved without being
/// written anywhere (they are lost); a record whose write fails is not counted, so the array keeps as many of the
/// last written ones (they show twice later) and the failed one is lost; when the new array cannot be allocated, the
/// records already appended to the files also stay in memory (they show twice later).
/// Original: `TRANSFER_MANAGER::clear_old_past_transfers` (0x8c3eb0, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn clear_old_past_transfers(this: usize) {
    let tm = TransferManagerFields(this);
    covered!("sx02b_2 clear old transfers");
    let mut cutoff = [0u8; 8];
    exe::date_sub_weeks(G_CURRENT_DATE, &mut cutoff, 0x34);
    let old = count_past_transfers_before(tm, cutoff.as_ptr() as usize);
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let (mut file, mut year_open, mut moved) = (0usize, 0u16, 0usize);
    for i in 0..old {
        let r = tm.past_transfers() + i * PAST_TRANSFER_SIZE;
        let year = read_u16(r + past_transfer::DATE + cm_date::YEAR);
        if year != year_open {
            if file != 0 {
                exe::crt_fclose(file);
            }
            year_open = year;
            format(0xde1f64, 0xa8ea38, year as u32); // "transfers_%d.tmp"
            file = exe::crt_fopen(exe::utils_build_file_path(0x987da0, 0xde1f64), 0x9c79b0); // "CM3_TEMP", "ab"
            if file == 0 {
                show_error_box(0xa8d514, 0x1332);
                continue;
            }
            covered!("sx02b_2 yearly file");
        } else if file == 0 {
            moved += 1; // the original counts it without a file
            continue;
        }
        if exe::crt_fwrite(r, PAST_TRANSFER_SIZE as u32, 1, file) == 1 {
            moved += 1; // sx02b_2: a record moved to its year's file
        } else {
            show_error_box(0xa8d514, 0x133c);
        }
    }
    if file != 0 {
        exe::crt_fclose(file);
    }
    if moved == 0 {
        return;
    }
    let left = tm.past_transfer_count() - moved;
    let capacity = left + 100;
    let array = exe::crt_malloc((capacity * PAST_TRANSFER_SIZE) as u32);
    if array == 0 {
        show_out_of_memory_box(0x135d, 0xa8e9dc); // "TRANSFER_MANAGER::clear old_past_transfers() : could not malloc new past transfers array"
        return;
    }
    core::ptr::copy_nonoverlapping((tm.past_transfers() + moved * PAST_TRANSFER_SIZE) as *const u8, array as *mut u8, left * PAST_TRANSFER_SIZE);
    exe::crt_free(tm.past_transfers());
    write_usize(this + transfer_manager_fields::PAST_TRANSFERS, array);
    write_usize(this + transfer_manager_fields::PAST_TRANSFER_COUNT, left);
    write_usize(this + transfer_manager_fields::PAST_TRANSFER_CAPACITY, capacity); // 0x866: past transfer capacity
}

/// Comparer for `clear_old_past_transfers`: only the original runs (it appends to the yearly files). The plan is made
/// beforehand (the records before the cut-off, `count_past_transfers_before`, and a copy of the array); afterwards the
/// count must have dropped by that much, the capacity be the count + 100 (when something moved) and the array hold the
/// records that were after them.
pub(crate) unsafe extern "thiscall" fn compare_clear_old_past_transfers(this: usize) {
    let tm = TransferManagerFields(this);
    let mut cutoff = [0u8; 8];
    exe::date_sub_weeks(G_CURRENT_DATE, &mut cutoff, 0x34);
    let old = count_past_transfers_before(tm, cutoff.as_ptr() as usize);
    let records = || {
        let n = tm.past_transfer_count();
        if n == 0 { Vec::new() } else { core::slice::from_raw_parts(tm.past_transfers() as *const u8, n * PAST_TRANSFER_SIZE).to_vec() }
    };
    let (n, before) = (tm.past_transfer_count(), records());
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_CLEAR_OLD_PAST_TRANSFERS)(this);
    let (m, after) = (tm.past_transfer_count(), records());
    let same = m + old == n && (old == 0 || read_usize(this + transfer_manager_fields::PAST_TRANSFER_CAPACITY) == m + 100) && after[..] == before[old * PAST_TRANSFER_SIZE..];
    SCOREBOARD.record(same, || format!("clear_old_past_transfers: {} records, {} left (plan {} moved)", n, m, old));
}

/// Cancels the offers of a club whose manager leaves, and those for its players.
///
/// - A national team (`exe::database_is_national_team`): nothing.
/// - Each open offer (not `offer_is_closed`) the club made (`buyer_club_id()` = the club's id), by slot up to
/// `offer_capacity()`: unless it is a future transfer (`offer_status::FUTURE_TRANSFER`), it is cancelled
/// (`cancel_offer_of_departed_manager`).
/// - Then each person in the club's squad (`exe::database_collect_club_squad`, 50 slots; empty slots and ids from
/// `G_STAFF_COUNT` up skipped): his open offers (`exe::transfer_manager_get_offers_for_player` with 0) are appended to
/// one list, and every offer in that list that is not a future transfer nor a pre-contract (`pre_contract()`) is
/// cancelled.
///
/// Defect of the original: the list of the squad's offers is never emptied between players, so a player with open
/// offers makes the offers of the players before him go through again: cancelled once more, scheduled again and their
/// collapse news posted again.
/// Original: `TRANSFER_MANAGER::cancel_club_offers` (0x8c4950, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn cancel_club_offers(this: usize, club: usize) {
    let tm = TransferManagerFields(this);
    if exe::database_is_national_team(club) != 0 {
        return;
    }
    let mut list = [0u8; 0x10];
    let l = Llist(list.as_mut_ptr() as usize);
    exe::new_llist(l);
    let id = read_usize(club); // the club's id
    let mut found = 0;
    for k in 0..tm.offer_capacity() as i32 {
        let o = Offer(offer_at(this, k as usize));
        if !o.is_null() && !offer_is_closed(o) && o.buyer_club_id() == id {
            exe::llist_add_tail(l, &k as *const i32 as usize, 4);
            found += 1;
        }
    }
    if found != 0 {
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 {
                break;
            }
            let o = Offer(offer_at(this, read_usize(e)));
            if o.status() != offer_status::FUTURE_TRANSFER {
                covered!("sx02b_2 the club's own offer");
                cancel_offer_of_departed_manager(tm, o, club); // sx02b_2: the club's own offer
            }
        }
    }
    exe::llist_clear(l);
    let mut squad = [0usize; 50];
    exe::database_collect_club_squad(club, squad.as_mut_ptr(), 0);
    for &person in squad.iter() {
        if person == 0 || read_i32(person) >= read_i32(G_STAFF_COUNT) {
            continue;
        }
        if exe::transfer_manager_get_offers_for_player(this, person, l, 0) == 0 {
            continue;
        }
        l.set_cursor(l.head());
        loop {
            let e = exe::llist_get_next(l);
            if e == 0 {
                break;
            }
            let o = Offer(offer_at(this, read_usize(e)));
            if o.status() != offer_status::FUTURE_TRANSFER && o.pre_contract() == 0 {
                covered!("sx02b_2 an offer for a squad player");
                cancel_offer_of_departed_manager(tm, o, club); // sx02b_2: an offer for a squad player
            }
        }
    }
    exe::drop_llist(l);
}

/// Comparer for `cancel_club_offers`: only the original runs (it schedules offers, removes contract offers and posts
/// news, none of which can run twice).
pub(crate) unsafe extern "thiscall" fn compare_cancel_club_offers(this: usize, club: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_CANCEL_CLUB_OFFERS)(this, club) // simplification: original only
}

/// Orders two 13-byte next-sale percentage entries (`next_sale_percentages()`) for qsort and bsearch: by the person id
/// at +9, then by the club id at +1 (each as the difference of the two ints, wrapping).
/// Original: `transfer_manager_compare_next_sale_entries` (0x8e54d0, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_next_sale_entries(a: usize, b: usize) -> i32 {
    let d = read_i32(a + 9).wrapping_sub(read_i32(b + 9)); // sx02b_3: +9, the person id
    if d != 0 {
        return d;
    }
    read_i32(a + 1).wrapping_sub(read_i32(b + 1)) // +1: the club id
}

/// Comparer for `compare_next_sale_entries`: both run side by side (they only read).
pub(crate) unsafe extern "C" fn compare_compare_next_sale_entries(a: usize, b: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_COMPARE_NEXT_SALE_ENTRIES)(a, b);
    let n = compare_next_sale_entries(a, b);
    SCOREBOARD.record(r == n, || format!("compare_next_sale_entries original={} rust={}", r, n));
    r
}

/// Orders two transfer window dates through pointers to them (the table `transfer_windows()`): by the month byte
/// (`transfer_window::MONTH`), then the day byte (+3), each as the difference of the two signed bytes.
/// Original: `transfer_manager_compare_window_dates` (0x8e5590, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_window_dates(a: usize, b: usize) -> i32 {
    let (a, b) = (read_usize(a), read_usize(b));
    let (ma, mb) = (read_i8(a + transfer_window::MONTH), read_i8(b + transfer_window::MONTH));
    if ma != mb {
        return ma as i32 - mb as i32; // sx02b_3: by month
    }
    read_i8(a + 3) as i32 - read_i8(b + 3) as i32 // +3: the day
}

/// Comparer for `compare_window_dates`: both run side by side (they only read).
pub(crate) unsafe extern "C" fn compare_compare_window_dates(a: usize, b: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_COMPARE_WINDOW_DATES)(a, b);
    let n = compare_window_dates(a, b);
    SCOREBOARD.record(r == n, || format!("compare_window_dates original={} rust={}", r, n));
    r
}

/// Orders two 14-byte work permit entries (`work_permits()`) by the person id at +0, with the empty key −1 last: both
/// −1, 0; only the first, 1; only the second, −1; otherwise the difference (wrapping).
/// Original: `transfer_manager_compare_work_permit_entries` (0x8e55c0, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn compare_work_permit_entries(a: usize, b: usize) -> i32 {
    let (ka, kb) = (read_i32(a), read_i32(b));
    match (ka == -1, kb == -1) {
        (true, true) => 0,
        (true, false) => 1, // sx02b_3: the empty key last
        (false, true) => -1,
        (false, false) => ka.wrapping_sub(kb),
    }
}

/// Comparer for `compare_work_permit_entries`: both run side by side (they only read).
pub(crate) unsafe extern "C" fn compare_compare_work_permit_entries(a: usize, b: usize) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(usize, usize) -> i32>(IDX_COMPARE_WORK_PERMIT_ENTRIES)(a, b);
    let n = compare_work_permit_entries(a, b);
    SCOREBOARD.record(r == n, || format!("compare_work_permit_entries original={} rust={}", r, n));
    r
}

/// The CD search of a constructor: among the drives (GetLogicalDriveStringsA, 200 bytes) the first CD drive
/// (GetDriveTypeA = 5, always asked) holding "<root>cm0102.exe" (`exe::file_find_first`; on the others the search is
/// closed, `exe::file_find_close`); none: the "Insert CD" box (langlib_sprintf of 0x987df4 and 0x987dc4, the box with
/// 1) and again, forever, in the original. Corrected (Lucas, 15/12/2026): the Rust version never asks for the CD, so
/// every copy takes the path of the portable copy (cm0102-1080), where the drive type's `jne` is a `nop` and the found
/// test a `xor`: the first drive counts and is "found". The two addresses are kept for the comparers.
pub(crate) unsafe fn find_game_cd(drive_type_jump: usize, found_test: usize) {
    let drives: unsafe extern "system" fn(u32, *mut u8) -> u32 = core::mem::transmute(read_usize(0x9670f8)); // GetLogicalDriveStringsA
    let kind: unsafe extern "system" fn(usize) -> u32 = core::mem::transmute(read_usize(0x967100)); // GetDriveTypeA
    let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
    let text: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF);
    // correction decided by Lucas on 15/12/2026: the Rust version never asks for the CD; every copy takes the portable path
    let _ = (drive_type_jump, found_test);
    let (any_drive, always_found) = (true, true);
    loop {
        // simplification: the buffer starts zeroed; the original would only read garbage with more than 200 bytes of drives
        let mut list = [0u8; 0x100];
        if drives(200, list.as_mut_ptr()) != 0 && list[0] != 0 {
            let mut i = 0usize;
            loop {
                let root = list.as_ptr() as usize + i;
                let t = kind(root);
                if any_drive || t == 5 {
                    let (mut name, mut found) = ([0u8; 0x104], [0u8; 0x114]);
                    let nm = name.as_mut_ptr() as usize;
                    format(nm, 0x987e00, root, 0x63u32, 0x6du32, 0x30u32, 0x31u32, 0x30u32, 0x32u32, 0x2eu32, 0x65u32, 0x78u32, 0x65u32);
                    let f = found.as_mut_ptr() as usize;
                    if exe::file_find_first(nm, f, 0) == 0 || always_found {
                        return;
                    }
                    exe::file_find_close(f);
                }
                // simplification: the original walks with an i8 (steps of 4): it would only pass 127 with more than 32 drives
                i += 4;
                if list[i] == 0 {
                    break;
                }
            }
        }
        let (mut title, mut msg) = ([0u8; 0x100], [0u8; 0x100]);
        text(title.as_mut_ptr() as usize, 0x987df4); // "Insert CD"
        text(msg.as_mut_ptr() as usize, 0x987dc4); // "Please insert the CM01/02 CD and click on OK"
        exe::gui_show_message_box(title.as_ptr() as usize, msg.as_ptr() as usize, 1);
    }
}

/// The transfer window dates of the manager's rules objects, in rules order: for each of the 28 objects (a null one
/// skipped) and each of its windows (signed byte +8; 12-byte entries at the pointer +4), the opening date (entry +0)
/// and the closing one (entry +6).
pub(crate) unsafe fn collect_transfer_window_dates(this: usize) -> Vec<usize> {
    let mut dates = Vec::new();
    for k in 0..0x1c {
        let rules = transfer_rules_at(TransferManagerFields(this), k);
        if rules == 0 {
            continue;
        }
        // simplification: a negative count (never in the data) would lower the original's total and add no date
        for c in 0..read_i8(rules + 8).max(0) as usize { // +8: window count
            let window = read_usize(rules + 4) + c * 0xc; // +4: the window entries
            dates.push(window);
            dates.push(window + 6); // sx02b_1: the closing date
        }
    }
    dates
}

/// How many past transfer records the manager has before `cutoff`: they are in date order, so the count of the leading
/// records dated before it (`transfer_manager_date_before`: year unsigned, then day signed).
pub(crate) unsafe fn count_past_transfers_before(this: TransferManagerFields, cutoff: usize) -> usize {
    (0..this.past_transfer_count())
        .take_while(|&i| transfer_manager_date_before(this.past_transfers() + i * PAST_TRANSFER_SIZE + past_transfer::DATE, cutoff))
        .count()
}

/// Cancels offer `o` because the manager of `club` left: status `offer_status::CANCELLED`, its contract offers closed
/// (`exe::transfer_manager_close_offer_contract_offers`), the bid markers cleared (the buyer's on the target and the
/// seller's, the club of the target's contract through `club_of_staff_contract`, on each exchange player:
/// `exe::shortlist_manager_clear_bid_markers_for_player`), the target's contract offer from the buyer removed
/// (`exe::contract_manager_remove_contract_offer`), `terms_state()` 0, each exchange player's contract offer for the
/// offer's slot removed (`exe::contract_manager_remove_contract_offer_for_transfer`) and his "terms offered" byte
/// cleared; due again in 10 days (`exe::transfer_manager_schedule_offer`) and the collapse news with reason 0xb
/// (`exe::transfer_manager_post_offer_collapsed_news`).
pub(crate) unsafe fn cancel_offer_of_departed_manager(this: TransferManagerFields, o: Offer, club: usize) {
    o.set_status(offer_status::CANCELLED); // sx02b_2: an offer cancelled
    exe::transfer_manager_close_offer_contract_offers(this, o);
    let target = transfer_manager_staff_by_id(o.target_staff_id());
    let seller = club_of_staff_contract(target);
    let buyer = transfer_manager_club_by_id(o.buyer_club_id());
    exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), buyer, target);
    let exchange = o.exchange_players();
    if !exchange.is_null() {
        exchange.set_cursor(exchange.head());
        loop {
            let x = exe::llist_get_next(exchange);
            if x == 0 {
                break;
            }
            exe::shortlist_manager_clear_bid_markers_for_player(this.shortlist_manager(), seller, transfer_manager_staff_by_id(read_usize(x)));
        }
    }
    exe::contract_manager_remove_contract_offer(read_usize(G_CONTRACT_MANAGER), target, buyer);
    o.set_terms_state(0);
    let exchange = o.exchange_players();
    if !exchange.is_null() {
        exchange.set_cursor(exchange.head());
        loop {
            let x = exe::llist_get_next(exchange);
            if x == 0 {
                break;
            }
            exe::contract_manager_remove_contract_offer_for_transfer(read_usize(G_CONTRACT_MANAGER), transfer_manager_staff_by_id(read_usize(x)), o.slot_index());
            write_u8(x + 4, 0); // exchange item +4: terms offered
        }
    }
    exe::transfer_manager_schedule_offer(this, o, 10, 0);
    exe::transfer_manager_post_offer_collapsed_news(this, o, club, 0xb);
}

pub(crate) const FN_SHORTLIST_MANAGER_CONSTRUCTOR: usize = 0x839a80;

pub(crate) const FN_TRANSFER_MANAGER_LOAD_FROM_DISK: usize = 0x8bc020;

/// The 27 national transfer rules objects after the European one, in the order the original builds them: (slot in
/// `transfer_manager_fields::TRANSFER_RULES`, rules id, constructor, nation key). Slots 0x10 and 0x11 are built in
/// the opposite order (Norway before Northern Ireland). Each constructor is thiscall(this, id, nation, −1, 1, 0), ret
/// 0x14.
pub(crate) const NATIONAL_TRANSFER_RULES: [(usize, u32, usize, usize); 27] = [
    (1, 0x1, 0x40a580, KEY_NATION_ARGENTINA),
    (2, 0x2, 0x412c80, KEY_NATION_AUSTRALIA),
    (3, 0x3, 0x424b90, KEY_NATION_BELGIUM),
    (4, 0x4, 0x43f0e0, KEY_NATION_BRAZIL),
    (5, 0x5, 0x518500, KEY_NATION_CROATIA),
    (6, 0x6, 0x555460, KEY_NATION_DENMARK),
    (7, 0x7, 0x579b30, KEY_NATION_ENGLAND),
    (8, 0x8, 0x5a9950, KEY_NATION_FINLAND),
    (9, 0x9, 0x5c1570, KEY_NATION_FRANCE),
    (10, 0xa, 0x5dff70, KEY_NATION_GERMANY),
    (11, 0xb, 0x5eceb0, KEY_NATION_GREECE),
    (12, 0xc, 0x5f9690, KEY_NATION_HOLLAND),
    (13, 0xd, 0x63c210, KEY_NATION_REPUBLIC_OF_IRELAND),
    (14, 0xe, 0x661380, KEY_NATION_ITALY),
    (15, 0xf, 0x666bd0, KEY_NATION_JAPAN),
    (17, 0x11, 0x7944f0, KEY_NATION_NORWAY),
    (16, 0x10, 0x7936d0, KEY_NATION_NORTHERN_IRELAND),
    (18, 0x12, 0x7cd830, KEY_NATION_POLAND),
    (19, 0x13, 0x7d3d80, KEY_NATION_PORTUGAL),
    (20, 0x14, 0x7ec770, KEY_NATION_RUSSIA),
    (21, 0x15, 0x7f6390, KEY_NATION_SCOTLAND),
    (22, 0x16, 0x859400, KEY_NATION_SPAIN),
    (23, 0x17, 0x893d80, KEY_NATION_SWEDEN),
    (24, 0x18, 0x9020a0, KEY_NATION_TURKEY),
    (25, 0x19, 0x90b940, KEY_NATION_UNITED_STATES),
    (26, 0x1a, 0x90f080, KEY_NATION_WALES),
    (27, 0x1b, 0x66e630, KEY_NATION_SOUTH_KOREA),
];

/// The European rules constructor (slot 0): thiscall(this, 0, −1, continent, 2, 0), ret 0x14.
pub(crate) const FN_EUROPEAN_TRANSFER_RULES_CONSTRUCTOR: usize = 0x583280;

/// Size of a transfer rules object (`operator new` of each one).
pub(crate) const TRANSFER_RULES_OBJECT_SIZE: u32 = 0x19;

/// Writes the text of a bid rejection reason flag into `out`: none (0xa8eaa4 with the empty string), "The offer is
/// totally unacceptable" (0xa), "This player is indispensable to the club" (0x200), "... an important first team
/// player" (0x400), "Do not want to sell to a rival club" (0x800), "... to a club in the same division" (0x1000) or
/// "This player is a hot prospect for the future" (0x2000), through `langlib_sprintf`; any other reason leaves `out`
/// as it is. With `size` below 50 nothing is written: the transfer_manager.cpp "Error" box (line 0x163d,
/// `show_error_box`). The reason is compared as a signed word; `this` is not read.
/// Original: `transfer_manager_get_rejection_reason_text` (0x8c5690, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn get_rejection_reason_text(_this: usize, reason: u32, out: usize, size: u32) {
    if (size as i32) < 0x32 {
        show_error_box(0xa8d514, 0x163d);
        return;
    }
    let fmt = news_text_format();
    let template = match reason as i16 {
        0 => {
            fmt(out, 0xa8eaa4, 0xad9c64); // "None" (the empty comment)
            return;
        }
        0xa => 0xa8eae0, // rx05_10: unacceptable
        0x200 => 0xa8275c,
        0x400 => 0xa8272c,
        0x800 => 0xa8ea4c,
        0x1000 => 0xa8ea70,
        0x2000 => 0xa826a0,
        _ => return,
    };
    covered!("rx05_10 rejection reason text");
    fmt(out, template);
}

/// Comparer for `get_rejection_reason_text`: side by side over the text (the copy writes into a local buffer of the
/// same size, up to 0x400 bytes, the original into `out`); with `size` below 50 the original only (the error box).
pub(crate) unsafe extern "thiscall" fn compare_get_rejection_reason_text(this: usize, reason: u32, out: usize, size: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, usize, u32)>(IDX_GET_REJECTION_REASON_TEXT);
    if (size as i32) < 0x32 || size > 0x400 {
        return o(this, reason, out, size); // simplification: original only
    }
    let mut mine = [0u8; 0x400];
    let n = size as usize;
    mine[..n].copy_from_slice(core::slice::from_raw_parts(out as *const u8, n));
    o(this, reason, out, size);
    get_rejection_reason_text(this, reason, mine.as_mut_ptr() as usize, size);
    let theirs = core::slice::from_raw_parts(out as *const u8, n);
    SCOREBOARD.record(theirs == &mine[..n], || {
        format!("get_rejection_reason_text(reason {:#x}): original {:?} rust {:?}", reason as i16,
            String::from_utf8_lossy(theirs.split(|&b| b == 0).next().unwrap_or(&[])),
            String::from_utf8_lossy(mine[..n].split(|&b| b == 0).next().unwrap_or(&[])))
    });
}

/// Orders two 37-byte past transfer rows by their fee (int at +0x18), the highest first; with equal fees a row of
/// type 2 (byte at +0x1c) goes after the other, otherwise they tie.
///
/// `transfer_manager_compare_past_transfers_by_fee(a, b)`, the qsort comparer of the transfer screens (0x8f5957).
/// Original: `transfer_manager_compare_past_transfers_by_fee` (0x8e54f0, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn transfer_manager_compare_past_transfers_by_fee(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    let (fa, fb) = (read_i32(a + past_transfer::FEE), read_i32(b + past_transfer::FEE)); // the fees
    if fa > fb {
        return -1;
    }
    if fa < fb {
        return 1;
    }
    let (ta, tb) = (read_u8(a + past_transfer::MOVE_TYPE), read_u8(b + past_transfer::MOVE_TYPE)); // the types
    if ta == tb {
        0
    } else if ta == 2 {
        1
    } else if tb == 2 {
        -1
    } else {
        0
    }
}

/// Orders two pointers to past transfer records by their date (+0x1d), the earliest first (`exe::date_operator_3c`
/// then `exe::date_operator_3e`).
///
/// `transfer_manager_compare_past_transfers_by_date(a, b)`, the qsort comparer of the club's transfer history screen
/// (club_screens, 0x455fa0).
/// Original: `transfer_manager_compare_past_transfers_by_date` (0x8e5540, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn transfer_manager_compare_past_transfers_by_date(a: *const usize, b: *const usize) -> i32 {
    let (ra, rb) = (read_usize(a as usize), read_usize(b as usize));
    let other = (read_u32(rb + past_transfer::DATE), read_u32(rb + past_transfer::DATE + 4)); // the record's date, by value
    if exe::date_operator_3c(ra + past_transfer::DATE, other.0, other.1) != 0 {
        return -1;
    }
    (exe::date_operator_3e(ra + past_transfer::DATE, other.0, other.1) != 0) as i32
}

/// Orders two 27-byte rows of a club's future transfer list: by the kind (signed byte at +0x19, ascending), then the
/// date at +0 (the earliest first), then the person's full name (the staff id at +8, `database_compare_staff_by_full_name`).
///
/// `transfer_manager_compare_future_transfer_rows(a, b)`, the qsort comparer of `get_club_future_transfer_list`
/// (0x8ccb80).
/// Original: `transfer_manager_compare_future_transfer_rows` (0x8e55f0, transfer_manager.cpp, cdecl).
pub(crate) unsafe extern "C" fn transfer_manager_compare_future_transfer_rows(a: *const usize, b: *const usize) -> i32 {
    let (a, b) = (a as usize, b as usize);
    let kind = read_i8(a + budget_list_rows::FUTURE_STAGE) as i32 - read_i8(b + budget_list_rows::FUTURE_STAGE) as i32;
    if kind != 0 {
        return kind;
    }
    let other = (read_u32(b), read_u32(b + 4)); // b's date, by value
    if exe::date_operator_3c(a, other.0, other.1) != 0 {
        return -1;
    }
    if exe::date_operator_3e(a, other.0, other.1) != 0 {
        return 1;
    }
    covered!("rxs1_8 future transfer rows by name");
    let mut pa = staff_at(read_i32(a + 8) as isize).addr(); // rxs1_8: the people by name
    let mut pb = staff_at(read_i32(b + 8) as isize).addr();
    database_compare_staff_by_full_name(&mut pa as *mut usize as usize, &mut pb as *mut usize as usize)
}

/// Builds the list of a club's future transfers for the club and finance screens: one row per open offer the club made or
/// received (loans aside), and one per exchange player in it, sorted by stage and date; returns the number of rows and
/// the array (the caller frees it) through `out`.
///
/// `TRANSFER_MANAGER::get_club_future_transfer_list(club, out)`, from the club screen (0x455945) and the transfer budget
/// (0x5988d8, a human club with `pending`). A local LLIST (`exe::new_llist`) gets the index of every offer of the club as
/// buyer (`offer::BUYER_CLUB_ID`) still open: not rejected, withdrawn, lapsed, cancelled or completed (statuses 2, 3, 4,
/// 0x10, 0x14), and a collapsed one (0xf) only while `offer::RESPONSE_ROUND` is below 3; then the offers for the club's
/// players (TRANSFER_MANAGER::get_open_offers_for_club_players 0x8c6100). For each listed offer that is not a loan
/// (`offer::OFFER_TYPE` 1): the seller is the club of the target's contract (`exe::contract_manager_get_contract`, kept
/// in `G_CONTRACT_LOOKUP_RESULT`; none for a loan contract, type 5), the stage `future_list_stage`, and the date the
/// one of the future transfer of the offer's slot (`transfer_manager_fields::FUTURE_TRANSFERS`, `future_transfer::OFFER_SLOT`),
/// else the offer's `offer::DUE_DATE`. The row: date, stage, the target, `offer::PLAYER_AWARE`, the fee, and as buyer the
/// seller's id (−1 without) with outgoing 0, as seller the buyer's id with outgoing 1; kind 4 for a pre-contract
/// (`offer::PRE_CONTRACT`) without a fee completing at the contract end (timing 3 or 4), else 1 with exchange players,
/// else 0. Each exchange player (`offer::EXCHANGE_PLAYERS`) adds a row with the same date and stage, his id, the same
/// clubs with outgoing reversed, fee 0 and kind 1. The rows (0x1b bytes, grown 20 at a time by `exe::crt_realloc`) are
/// sorted with `exe::crt_qsort` and the comparer 0x8e55f0 (stage, then date). Out of memory: the "Memory Allocation
/// Error" box (lines 0x2b2c and 0x2b63), `out` = 0 and 0 rows.
///
/// Defect of the original: an exchange player's row never gets +0x1a (`future_list_row::PLAYER_AWARE`): it keeps what
/// the reallocated memory held. Kept (the copy does not write it either).
/// Original: `TRANSFER_MANAGER::get_club_future_transfer_list` (0x8ccb80, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn get_club_future_transfer_list(this: usize, club: usize, out: *mut usize) -> u32 {
    const GET_OPEN_OFFERS_FOR_CLUB_PLAYERS: usize = 0x8c6100; // TRANSFER_MANAGER::get_open_offers_for_club_players, thiscall, ret 8
    const COMPARE_FUTURE_ROWS: usize = 0x8e55f0; // the rows' qsort comparer (stage, then date)
    let tm = TransferManagerFields(this);
    let mut list_buf = [0u8; 0xe];
    let list = Llist(list_buf.as_mut_ptr() as usize);
    exe::new_llist(list);
    let (mut rows, mut capacity, mut n) = (0usize, 0u32, 0u32);
    let mut date = [0u32; 2];
    exe::date_date_54a110(date.as_mut_ptr() as usize);
    let club_id = read_u32(club);
    let offer_at = |k: usize| Offer(read_usize(read_usize(this).wrapping_add(k.wrapping_mul(4))));
    let mut k: i32 = 0;
    while k < tm.offer_capacity() as i32 {
        let o = offer_at(k as usize);
        if !o.is_null() {
            let open = match o.status() {
                2 | 3 | 4 | 0x10 | 0x14 => false,
                0xf => o.response_round() < 3, // r7_08_2: a collapsed offer still open
                _ => true,
            };
            if open && o.buyer_club_id() as u32 == club_id {
                exe::llist_add_tail(list, (&k) as *const i32 as usize, 4);
            }
        }
        k += 1;
    }
    let open_offers: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(GET_OPEN_OFFERS_FOR_CLUB_PLAYERS);
    open_offers(this, club, list.addr());
    list.set_cursor(list.head());
    let mut e = exe::llist_get_next(list);
    while e != 0 {
        let o = offer_at(read_usize(e));
        if o.offer_type() != 1 {
            let c = Contract(transfer_manager_get_contract_stored(staff_records_staff_by_id(o.target_staff_id()).addr()));
            let seller = if c.is_null() || c.contract_type() & 0x3f == 5 { Club(0) } else { transfer_manager_club_by_id(c.club()) };
            let stage = future_list_stage(o.status());
            let mut source = o.addr() + offer::DUE_DATE;
            for i in 0..tm.future_transfer_count() as i32 {
                let f = tm.future_transfers().wrapping_add((i as usize).wrapping_mul(0xc));
                if read_usize(f + future_transfer::OFFER_SLOT) == o.slot_index() {
                    source = f; // r7_08_2: the date of the future transfer
                    break;
                }
            }
            transfer_manager_assign_date(date.as_mut_ptr() as usize, source);
            if !future_list_room(&mut rows, &mut capacity, n, 0x2b2c) {
                return future_list_failed(list, out);
            }
            let buying = o.buyer_club_id() as u32 == club_id;
            let other = if buying { if seller.is_null() { u32::MAX } else { read_u32(seller.addr()) } } else { o.buyer_club_id() as u32 };
            let row = rows.wrapping_add((n as usize).wrapping_mul(0x1b));
            write_u8(row + budget_list_rows::FUTURE_STAGE, stage);
            transfer_manager_assign_date(row + future_list_row::DATE, date.as_ptr() as usize);
            write_usize(row + budget_list_rows::FUTURE_PERSON_ID, o.target_staff_id());
            write_u8(row + future_list_row::PLAYER_AWARE, o.player_aware());
            write_u32(row + future_list_row::OTHER_CLUB_ID, other);
            write_u32(row + budget_list_rows::FUTURE_OUTGOING, !buying as u32);
            write_usize(row + budget_list_rows::FUTURE_FEE, o.fee());
            let kind = if o.pre_contract() != 0 && o.fee() == 0 && matches!(o.completion_timing() & 0xf, 3 | 4) {
                4
            } else {
                !o.exchange_players().is_null() as u8
            };
            write_u8(row + future_list_row::KIND, kind);
            n += 1;
            let l = o.exchange_players();
            if !l.is_null() {
                l.set_cursor(l.head());
                let mut item = exe::llist_get_next(l);
                while item != 0 {
                    if !future_list_room(&mut rows, &mut capacity, n, 0x2b63) {
                        return future_list_failed(list, out);
                    }
                    covered!("r7_08_2 exchange player row");
                    let row = rows.wrapping_add((n as usize).wrapping_mul(0x1b));
                    write_u8(row + budget_list_rows::FUTURE_STAGE, stage);
                    transfer_manager_assign_date(row + future_list_row::DATE, date.as_ptr() as usize);
                    write_u32(row + budget_list_rows::FUTURE_PERSON_ID, read_u32(item));
                    write_u32(row + future_list_row::OTHER_CLUB_ID, other);
                    write_u32(row + budget_list_rows::FUTURE_OUTGOING, buying as u32); // r7_08_2: the exchange player moves the other way
                    write_u32(row + budget_list_rows::FUTURE_FEE, 0);
                    write_u8(row + future_list_row::KIND, 1);
                    n += 1;
                    item = exe::llist_get_next(l);
                }
            }
        }
        e = exe::llist_get_next(list);
    }
    exe::crt_qsort(rows, n, 0x1b, COMPARE_FUTURE_ROWS);
    *out = rows;
    exe::drop_llist(list);
    n
}

/// Comparer for `get_club_future_transfer_list`: the original and the copy side by side; the count and the rows must
/// match (+0x1a only in rows of kind 0 and 4: an exchange player's row leaves it unwritten), and the cached contract.
/// The copy's array is freed; the caller gets the original's.
pub(crate) unsafe extern "thiscall" fn compare_get_club_future_transfer_list(this: usize, club: usize, out: *mut usize) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, *mut usize) -> u32>(IDX_GET_CLUB_FUTURE_TRANSFER_LIST);
    let mut mine = 0usize;
    let regions = [(G_CONTRACT_LOOKUP_RESULT, 4usize)];
    let (n_orig, n_rust, same_cache, _, _) = crate::comparison::side_by_side_light(&regions, || o(this, club, out), || get_club_future_transfer_list(this, club, &mut mine));
    let theirs = *out;
    let row_same = |k: usize| {
        let (a, b) = (theirs + k * 0x1b, mine + k * 0x1b);
        let kind = read_u8(a + future_list_row::KIND);
        (0..0x1b).all(|i| i == future_list_row::PLAYER_AWARE && kind == 1 || read_u8(a + i) == read_u8(b + i))
    };
    let same = same_cache && n_orig == n_rust && (theirs == 0) == (mine == 0) && (theirs == 0 || (0..n_orig as usize).all(row_same));
    SCOREBOARD.record(same, || format!("get_club_future_transfer_list(club {:#x}) rows original={} rust={}", read_u32(club), n_orig, n_rust));
    if mine != 0 {
        exe::crt_free(mine);
    }
    n_orig
}

/// Sets a player's squad status at his club from the transfer screens, with his asking price, and moves his happiness
/// and morale; a dropped key player may be upset or post an "unhappy with his role" story; then the AI shortlists are
/// refreshed for him.
///
/// `TRANSFER_MANAGER::set_player_squad_status(p, club, value, out, status, flags, unlist)`, from the transfer screens
/// (0x8efc88, 0x8f08b5, 0x8f0902, 0x8f0af6, 0x8f7fbc). A club in crisis (`finance::CRISIS_STATE` 1 of
/// `exe::financetable_get_club_finance`) is noted. The player's contract at the club
/// (`exe::contract_manager_get_contract_for_club`); without one, the "Error" box (transfer_manager.cpp line 0x2f0c) and
/// nothing else. A player (`.player()`) under a type 2 contract gets `value` as his `.value()`, at a club in crisis only
/// when it is at most what the human club on screen would pay (`exe::contract_manager_calc_player_value` for the
/// manager's club, 0, −1, 1).
///
/// Status −1 changes nothing but the end. Status 7 (not wanted) takes 100 off the contract's happiness unless he already
/// had it. Then the morale (`squad_status_morale`), and once the game is a week old
/// (`exe::date_days_since` from `G_GAME_START_DATE` ≥ 7) the reaction (`squad_status_reaction`); the high nibble of
/// `contract::SQUAD_STATUS` becomes the status. At the end, `unlist` outside a club in crisis clears bit 2 of
/// `contract::TRANSFER_STATUS`, and the shortlists stop and restart (`exe::shortlist_manager_suspend_clubs_shortlisting_player`,
/// `exe::shortlist_manager_add_player_to_club_shortlists`, both with 0).
/// Original: `TRANSFER_MANAGER::set_player_squad_status` (0x8ce0e0, transfer_manager.cpp, thiscall, ret 0x1c).
pub(crate) unsafe extern "thiscall" fn set_player_squad_status(this: usize, p: usize, club: usize, value: i32, out: *mut u32, status: u32, flags: u32, unlist: u32) {
    let p = Staff(p);
    let club = Club(club);
    let crisis = !club.is_null() && read_u8(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club) + finance::CRISIS_STATE) == 1;
    let c = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, club));
    if c.is_null() {
        show_error_box(0xa8d514, 0x2f0c);
        return;
    }
    if c.contract_type() & 0x3f == 2 && !p.player().is_null() {
        if !crisis || value <= exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), p, current_screen_manager().club_job(), 0, -1, 1) {
            p.set_value(value as usize);
        }
    }
    let status = status as i8;
    if status != -1 {
        if status == 7 && c.squad_status() & 0xf0 != 0x70 {
            c.set_happiness(squad_mood(c.happiness(), -100)); // r7_08_3: not wanted
        }
        squad_status_morale(c, status, flags, out);
        if exe::date_days_since(G_CURRENT_DATE, read_u32(G_GAME_START_DATE), read_u32(G_GAME_START_DATE_FLAGS)) >= 7 {
            squad_status_reaction(p, club, c, status);
        }
        c.set_squad_status(((status as u8) << 4) | (c.squad_status() & 0xf));
    }
    if unlist != 0 && !crisis {
        c.set_transfer_status(c.transfer_status() & 0xfb);
    }
    let sm = read_usize(this + transfer_manager_fields::SHORTLIST_MANAGER);
    exe::shortlist_manager_suspend_clubs_shortlisting_player(sm, p, 0);
    exe::shortlist_manager_add_player_to_club_shortlists(sm, p, 0);
}

/// Comparer for `set_player_squad_status`: the original only (it draws random numbers, posts news, flags the contract and
/// redoes the shortlists: it cannot run twice); the plan is checked on exit: with a contract and a status other than
/// −1, the high nibble of `contract::SQUAD_STATUS` is the status.
pub(crate) unsafe extern "thiscall" fn compare_set_player_squad_status(this: usize, p: usize, club: usize, value: i32, out: *mut u32, status: u32, flags: u32, unlist: u32) {
    let c = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, club));
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, i32, *mut u32, u32, u32, u32)>(IDX_SET_PLAYER_SQUAD_STATUS)(this, p, club, value, out, status, flags, unlist);
    if c.is_null() || status as u8 == 0xff {
        return;
    }
    let got = c.squad_status() & 0xf0;
    SCOREBOARD.record(got == (status as u8) << 4, || format!("set_player_squad_status(person {:#x}) status {} squad status after {:#x}", read_u32(p), status as u8, got));
}

/// The stage of a future transfer row by the offer's status (the original's jump table): 1 on hold; 2 accepted, pre-contract
/// or awaiting the player; 3 awaiting the work permit; 4 the clubs' confirmations; 5 refused at the approval stage; 6
/// both confirmed or completing later; 0 the rest.
pub(crate) fn future_list_stage(status: u8) -> u8 {
    match status {
        1 => 1,
        5..=8 => 2,
        0xa => 3, // r7_08_2: awaiting the work permit
        0xb..=0xd => 4,
        0x11 | 0x12 => 5,
        0xe | 0x13 => 6,
        _ => 0,
    }
}

/// Grows the rows by 20 when full (`exe::crt_realloc`); false when the memory runs out (the box for `line` is shown).
pub(crate) unsafe fn future_list_room(rows: &mut usize, capacity: &mut u32, count: u32, line: u32) -> bool {
    if count != *capacity {
        return true;
    }
    *capacity = capacity.wrapping_add(20);
    *rows = exe::crt_realloc(*rows, capacity.wrapping_mul(0x1b));
    if *rows == 0 {
        show_transfer_memory_error(line, 0xa8ecfc); // "TRANSFER_MANAGER::get_club_future_transfer_list() : cannot allocate memory"
        return false;
    }
    true
}

/// The out-of-memory exit of `get_club_future_transfer_list`: `out` = 0, the local list destroyed, 0 rows.
pub(crate) unsafe fn future_list_failed(list: Llist, out: *mut usize) -> u32 {
    *out = 0;
    exe::drop_llist(list);
    0
}

/// A contract's happiness or morale moved by `d` within −100..100 (the original's byte arithmetic).
pub(crate) fn squad_mood(v: i8, d: i32) -> i8 {
    let s = v as i32 + d;
    if s > 100 {
        100
    } else if s < -100 {
        -100
    } else {
        s as i8
    }
}

/// The morale change of a new squad status (0x8ce232..0x8ce52a). From no status (high nibble 0): 1 +100, 2 +50, 3 +25,
/// or with `flags` & 3 −100 and `out` = 1; 4 nothing, or with `flags` & 3 −100 and `out` = 1; 5 nothing, or with
/// `flags` & 1 −50 and `out` = 1; 6 −20; 7 −100. From a better status (a lower number): (old − new) × 25, at least
/// −125, or −50 from 3 to 4.
pub(crate) unsafe fn squad_status_morale(c: Contract, status: i8, flags: u32, out: *mut u32) {
    let old = c.squad_status();
    let add = |d: i32| c.set_morale(squad_mood(c.morale(), d));
    let refuse = |d: i32| {
        add(d);
        *out = 1;
    };
    if old & 0xf0 == 0 {
        let asked = flags & 3 != 0;
        match status {
            1 => if asked { refuse(-100) } else { add(100) },
            2 => if asked { refuse(-100) } else { add(50) },
            3 => if asked { refuse(-100) } else { add(25) }, // r7_08_3: rotation from no status
            4 => if asked { refuse(-100) },
            5 => if flags & 1 != 0 { refuse(-50) },
            6 => add(-20),
            7 => add(-100),
            _ => {}
        }
        return;
    }
    let was = (old >> 4) as i8;
    if was >= status {
        return;
    }
    let d = if old & 0xf0 == 0x30 && status == 4 { -50 } else { ((was as i16 - status as i16) * 25).max(-125) as i32 }; // r7_08_3: 25 per place
    add(d);
}

/// The player's reaction to the new status once the game is a week old (0x8ce54a..0x8ce896). "Upset" is
/// `exe::staff_contract_apply_event_flags` 0x200; "by character" means random(professionalism) or random(loyalty) gives 0.
pub(crate) unsafe fn squad_status_reaction(p: Staff, club: Club, c: Contract, status: i8) {
    let draw = |n: i32| exe::utils_random(n);
    let upset = || exe::staff_contract_apply_event_flags(c, 0x200, 0);
    let by_character = || draw(p.professionalism() as i32) == 0 || draw(p.loyalty() as i32) == 0;
    if status == 1 {
        if c.grievances() & 0x4000 != 0 {
            exe::staff_contract_clear_grievances(c, 0x4000);
            if by_character() {
                upset();
            }
        }
        return;
    }
    let old = c.squad_status();
    if old & 0xf0 == 0 || (old >> 4) as i8 >= status {
        return;
    }
    let limit = squad_status_age_limit(p);
    if old & 0xf0 == 0x10 && (p.age() as i8) < limit {
        if status != 2 && (by_character() || draw(5) == 0) {
            covered!("r7_08_3 key player unhappy with his role");
            const NEWS_PLAYER_UNHAPPY_WITH_ROLE: usize = 0x5882d0; // news_post_player_unhappy_with_role, cdecl(player, club)
            let news: unsafe extern "C" fn(usize, usize) = core::mem::transmute(NEWS_PLAYER_UNHAPPY_WITH_ROLE);
            news(p.addr(), club.addr());
            exe::staff_contract_apply_event_flags(c, 0x4000, 0);
            c.set_morale(squad_mood(c.morale(), -5));
            return;
        }
        // status 2, or a player who keeps quiet, falls into the same test (the original's code is shared)
        if draw(5) == 0 && draw(p.ambition() as i32) != 0 {
            upset();
        }
        return;
    }
    if status == 3 && old & 0xf0 == 0x20 && club.reputation() >= 0x1676 {
        return;
    }
    let days = exe::date_days_since(G_CURRENT_DATE, c.date_started() as u32 , c.date_started_leap_year());
    if days < (p.ambition() as i32 + 6) * 5 {
        upset(); // r7_08_3: a recent signing dropped
        return;
    }
    match exe::contract_manager_get_deserved_squad_status(read_usize(G_CONTRACT_MANAGER), p, c) as i8 {
        1 => {
            if by_character() || draw(3) == 0 {
                upset();
                c.set_morale(squad_mood(c.morale(), -10));
            }
        }
        2 => {
            if draw(10) != 0 && by_character() {
                upset();
            }
        }
        3 | 4 => {
            if (p.age() as i8) < limit && draw(5) != 0 && p.ambition() > 10 && by_character() {
                upset();
            }
        }
        5 => {
            if p.ambition() > 15 && draw(3) != 0 && by_character() {
                upset();
            }
        }
        _ => {}
    }
}

/// The age under which a squad member resents being dropped (0x8ce5b3..0x8ce667): 32, 31 for a loyalty above
/// random(3) + 15 or 33 below random(3) + 5; one less for a professionalism above random(3) + 15, one more below
/// random(3) + 5; one more for a goalkeeping rating above 15, one less for an attacking one above 15; an injury of more
/// than 180 days −10, more than 90 days −7 (professionalism above 5) and more than 30 days −2.
pub(crate) unsafe fn squad_status_age_limit(p: Staff) -> i8 {
    let draw = |n: i32| exe::utils_random(n);
    let mut limit: u8 = 0x20;
    if p.loyalty() as i32 > draw(3) + 15 {
        limit = 0x1f;
    } else if (p.loyalty() as i32) < draw(3) + 5 {
        limit = 0x21;
    }
    if p.professionalism() as i32 > draw(3) + 15 {
        limit = limit.wrapping_sub(1);
    } else if (p.professionalism() as i32) < draw(3) + 5 {
        limit = limit.wrapping_add(1);
    }
    let sheet = p.player();
    if !sheet.is_null() {
        if sheet.goalkeeper() > 15 {
            limit = limit.wrapping_add(1);
        }
        if sheet.attacker() > 15 {
            limit = limit.wrapping_sub(1);
        }
    }
    let injury = exe::injury_get_player_injury(read_usize(G_INJURY), p);
    if injury != 0 {
        let days = read_i16(injury + injury_entry::DAYS_LEFT); // the injury's days left
        if days > 180 {
            limit = limit.wrapping_sub(8);
        } else if days > 90 && p.professionalism() > 5 {
            limit = limit.wrapping_sub(5);
        }
        if days > 30 {
            limit = limit.wrapping_sub(2);
        }
    }
    limit as i8
}

/// Posts the news that the selling club answered a transfer bid with a counter demand, to the bidding club.
///
/// `post_offer_negotiation_news(negotiation, offer)`, from `add_transfer_negotiation` (0x8be9d0) when the buyer is
/// human and the offer is not a loan. The recipients come from the offer
/// (`exe::transfer_manager_collect_offer_news_recipients` with 1, up to 30); the news 0xfa2 is built even with none.
/// Slots: 0..3 the player (the negotiation's `target_staff_id()`, `write_person_news_slots`), 4 the negotiation's
/// `buyer_club_id()`, 5 the club of the player's main contract (`news_contract_club_id`), 6 and 7 the offer's
/// `slot_index()` and `serial()`, 8 and 9 the negotiation's, 10 the negotiation's `fee()`, 11 the offer's `status()`
/// (signed), 12 the negotiation's total value (`exe::transfer_offer_get_total_value` with 0, 1, 0, 1); from 14, four
/// slots for each of the first three exchange players of the negotiation (`exchange_players()`, rewound), and 13 the
/// count of all of them. Then the item goes to each recipient.
/// Original: `TRANSFER_MANAGER::post_offer_negotiation_news` (0x8d6bf0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_offer_negotiation_news(this: usize, negotiation: usize, offer: usize) {
    let negotiation = Offer(negotiation);
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(negotiation.target_staff_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 1, clubs.as_mut_ptr(), 0x1e) as i8;
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfa2, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, negotiation.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 5, news_contract_club_id(p));
    exe::newsitem_set_slot(n, 6, offer.slot_index() as u32);
    exe::newsitem_set_slot(n, 7, offer.serial() as u32);
    exe::newsitem_set_slot(n, 8, negotiation.slot_index() as u32);
    exe::newsitem_set_slot(n, 9, negotiation.serial() as u32);
    exe::newsitem_set_slot(n, 10, negotiation.fee() as u32);
    exe::newsitem_set_slot(n, 11, offer.status() as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 12, exe::transfer_offer_get_total_value(negotiation, 0, 1, 0, 1) as u32);
    let mut count: i8 = 0;
    let list = negotiation.exchange_players();
    if !list.is_null() {
        transfer_manager_llist_rewind(list);
        let mut x = exe::llist_get_next(list);
        while x != 0 {
            let e = staff_records_staff_by_id(read_usize(x));
            if count < 3 {
                covered!("rx05_1 exchange player in the negotiation news");
                write_person_news_slots(n, 0xe + 4 * count, e);
            }
            count += 1;
            x = exe::llist_get_next(negotiation.exchange_players());
        }
    }
    exe::newsitem_set_slot(n, 0xd, count as i32 as u32);
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_offer_negotiation_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_offer_negotiation_news(this: usize, negotiation: usize, offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_OFFER_NEGOTIATION_NEWS)(this, negotiation, offer) // simplification: original only
}

/// Posts the news that the player's club wants to negotiate over a loan offer, to the bidding club.
///
/// `post_loan_negotiation_news(negotiation, offer)`, from `add_transfer_negotiation` (0x8be9d0) when the buyer is human
/// and the offer is a loan. News 0xfc0: 0..3 the player (the offer's `target_staff_id()`), 4 the negotiation's
/// `buyer_club_id()`, 5 the club of the player's main contract (`news_contract_club_id`), 6 and 7 the offer's
/// `slot_index()` and `serial()`, 8 and 9 the negotiation's, 10 the offer's `status()` (signed); it goes to the club
/// of the offer's `buyer_club_id()`.
/// Original: `TRANSFER_MANAGER::post_loan_negotiation_news` (0x8e4610, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_loan_negotiation_news(_this: usize, negotiation: usize, offer: usize) {
    let negotiation = Offer(negotiation);
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfc0, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, negotiation.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 5, news_contract_club_id(p));
    exe::newsitem_set_slot(n, 6, offer.slot_index() as u32);
    exe::newsitem_set_slot(n, 7, offer.serial() as u32);
    exe::newsitem_set_slot(n, 8, negotiation.slot_index() as u32);
    exe::newsitem_set_slot(n, 9, negotiation.serial() as u32);
    exe::newsitem_set_slot(n, 10, offer.status() as i8 as i32 as u32);
    covered!("rx05_1 loan negotiation news");
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, friendly_club_by_id(offer.buyer_club_id()));
}

/// Comparer for `post_loan_negotiation_news`: the original only (the item goes to the manager's inbox).
pub(crate) unsafe extern "thiscall" fn compare_post_loan_negotiation_news(this: usize, negotiation: usize, offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_LOAN_NEGOTIATION_NEWS)(this, negotiation, offer) // simplification: original only
}

/// Posts the news that a player offered in a part exchange refused the move and left the deal.
///
/// `post_swap_player_rejects_news(offer, person, reason)`, from `accept_transfer_bid` (0x8c0080). The recipients come
/// from the offer (`exe::transfer_manager_collect_offer_news_recipients` with 3, up to 2); with none, nothing. News
/// 0xfaf: 0 the id of the club of the target's main contract (`news_contract_club_id`; none reads address 0), 1 the
/// offer's `buyer_club_id()`, 2..5 the target (`target_staff_id()`), 6..9 the exchange player `person`, 10 `reason`,
/// 11 the offer's `fee()`.
/// Original: `TRANSFER_MANAGER::post_swap_player_rejects_news` (0x8d8910, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn post_swap_player_rejects_news(this: usize, offer: usize, person: usize, reason: u32) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let seller = offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let mut clubs = [0usize; 2];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 3, clubs.as_mut_ptr(), 2) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_1 swap player rejects news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfaf, 0);
    exe::newsitem_set_slot(n, 0, read_u32(seller));
    exe::newsitem_set_slot(n, 1, read_u32(buyer.addr()));
    write_person_news_slots(n, 2, p);
    write_person_news_slots(n, 6, Staff(person));
    exe::newsitem_set_slot(n, 10, reason);
    exe::newsitem_set_slot(n, 11, offer.fee() as u32);
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_swap_player_rejects_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_swap_player_rejects_news(this: usize, offer: usize, person: usize, reason: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32)>(IDX_POST_SWAP_PLAYER_REJECTS_NEWS)(this, offer, person, reason) // simplification: original only
}

/// Posts the news that a player left a part exchange deal, to the buying club when a human manages it.
///
/// `post_exchange_player_removed_news(offer, person, value, reason)`, from `remove_exchange_player` (0x8c41c0) and the
/// release of the exchange players (0x8c6ae0). The selling club is the club of the target's main contract (not of
/// type 5; none reads address 0 below, as the original); the buyer is the offer's `buyer_club_id()`. Without a human
/// manager at the buyer (`exe::news_club_has_human_manager`), nothing. News 0xfad: 0 the seller's id, 1 the buyer's,
/// 2..5 the target (`target_staff_id()`), 6..9 the exchange player `person`, 10 `value`, 11 the offer's `fee()`, 12
/// `reason` (signed word); it goes to the buyer.
/// Original: `TRANSFER_MANAGER::post_exchange_player_removed_news` (0x8de150, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn post_exchange_player_removed_news(_this: usize, offer: usize, person: usize, value: u32, reason: u32) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let seller = offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    if exe::news_club_has_human_manager(read_usize(G_NEWS), buyer) == 0 {
        return;
    }
    covered!("rx05_2 exchange player removed news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfad, 0);
    exe::newsitem_set_slot(n, 0, read_u32(seller));
    exe::newsitem_set_slot(n, 1, read_u32(buyer.addr()));
    write_person_news_slots(n, 2, p);
    write_person_news_slots(n, 6, Staff(person));
    exe::newsitem_set_slot(n, 10, value);
    exe::newsitem_set_slot(n, 11, offer.fee() as u32);
    exe::newsitem_set_slot(n, 12, reason as i16 as i32 as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, buyer);
}

/// Comparer for `post_exchange_player_removed_news`: the original only (the item goes to the manager's inbox).
pub(crate) unsafe extern "thiscall" fn compare_post_exchange_player_removed_news(this: usize, offer: usize, person: usize, value: u32, reason: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32, u32)>(IDX_POST_EXCHANGE_PLAYER_REMOVED_NEWS)(this, offer, person, value, reason) // simplification: original only
}

/// Posts the news that a transfer is put on hold by a nation's transfer deadline, to the human clubs involved.
///
/// `post_offer_on_hold_news(offer, nation)`, from `hold_offers_at_window_close` (0x8c4e10) when the transfer window of
/// the buyer's or the seller's nation shuts. The recipients: `exe::transfer_manager_collect_offer_news_recipients` with
/// 0xf, up to 30; with none, nothing. News 0xfb4: 0..3 the target (`target_staff_id()`), 4 the offer's
/// `buyer_club_id()`, 5 the club of his main contract or −1 (`news_contract_club_id_or_none`), 6 the `fee()`, 7
/// `pre_contract()` (signed), 8 the total value (`exe::transfer_offer_get_total_value` with 0, 0, 0, 1), 9 the
/// nation's id, 10 the `status()`, 11 `slot_index()`, 12 `serial()`, 13 `offer_type()` (signed bytes).
/// Original: `TRANSFER_MANAGER::post_offer_on_hold_news` (0x8e1150, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_offer_on_hold_news(this: usize, offer: usize, nation: usize) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0xf, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_2 offer on hold news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb4, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, offer.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 5, news_contract_club_id_or_none(p));
    exe::newsitem_set_slot(n, 6, offer.fee() as u32);
    exe::newsitem_set_slot(n, 7, offer.pre_contract() as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 8, exe::transfer_offer_get_total_value(offer, 0, 0, 0, 1) as u32);
    exe::newsitem_set_slot(n, 9, read_u32(nation));
    exe::newsitem_set_slot(n, 10, offer.status() as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 11, offer.slot_index() as u32);
    exe::newsitem_set_slot(n, 12, offer.serial() as u32);
    exe::newsitem_set_slot(n, 13, offer.offer_type() as i8 as i32 as u32);
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_offer_on_hold_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_offer_on_hold_news(this: usize, offer: usize, nation: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_OFFER_ON_HOLD_NEWS)(this, offer, nation) // simplification: original only
}

/// Posts the news that a player accepted a loan move until a date, to the human clubs involved.
///
/// `post_loan_accepted_news(offer, terms)`, from `handle_player_accepted_terms` (0x8c2180) when the loan completes at
/// once. The recipients: `exe::transfer_manager_collect_offer_news_recipients` with 0x5f, up to 30; with none,
/// nothing. News 0xfb6: 0..3 the player (`target_staff_id()`), 4 the offer's `buyer_club_id()`, 5 the club of his
/// main contract (`news_contract_club_id`; none reads address 0, as the original), 7 = 0 (slot 6 stays unset), 8 and 9
/// the loan's end (`contract_expires()` signed, `contract_expires_year()` unsigned) from `terms`.
/// Original: `TRANSFER_MANAGER::post_loan_accepted_news` (0x8e1f10, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_loan_accepted_news(this: usize, offer: usize, terms: usize) {
    let offer = Offer(offer);
    let terms = Contract(terms);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0x5f, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_2 loan accepted news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb6, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, offer.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 5, news_contract_club_id(p));
    exe::newsitem_set_slot(n, 7, 0);
    exe::newsitem_set_slot(n, 8, terms.contract_expires() as i32 as u32);
    exe::newsitem_set_slot(n, 9, terms.contract_expires_year() as u16 as u32);
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_loan_accepted_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_loan_accepted_news(this: usize, offer: usize, terms: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_LOAN_ACCEPTED_NEWS)(this, offer, terms) // simplification: original only
}

/// The id of the club of the person's main contract (`transfer_manager_main_contract_stored`, not of type 5), or −1.
/// The original looks the contract up twice (both lookups land in `G_CONTRACT_LOOKUP_RESULT`); a contract that
/// vanished between them would read address 0, as the copy does.
pub(crate) unsafe fn news_contract_club_id_or_none(p: Staff) -> u32 {
    let c = transfer_manager_main_contract_stored(p.addr());
    if c.is_null() || c.contract_type() & 0x3f == 5 || friendly_club_by_id(c.club()).is_null() {
        return u32::MAX;
    }
    read_u32(offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true))
}

/// The id of the club of the person's main contract (not of type 5) for a news slot; without one the original reads
/// address 0 (and crashes), as the copy does.
pub(crate) unsafe fn news_contract_club_id(p: Staff) -> u32 {
    read_u32(offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true))
}

/// Sends the local news item to the first `count` clubs of `clubs` (`exe::news_send_to_club_manager`).
pub(crate) unsafe fn send_news_to_clubs(n: usize, clubs: &[usize], count: i8) {
    for &c in clubs.iter().take(if count > 0 { count as usize } else { 0 }) {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, c);
    }
}

/// Posts the news that a proposed loan was cancelled, with the reason, to the human clubs involved.
///
/// `post_loan_cancelled_news(offer, reason)`, from `handle_player_accepted_terms` (0x8c2180) when the squad is full or
/// the buyer nation's rule refuses the loan. The recipients: `exe::transfer_manager_collect_offer_news_recipients`
/// with 0xf, up to 30; with none, nothing. News 0xfb7: 0..3 the player (`target_staff_id()`), 4 the offer's
/// `buyer_club_id()`, 5 the club of his main contract (`news_contract_club_id`; none reads address 0, as the
/// original), 6 `reason` (signed word), 7 the id of the buyer's `.division()` or −1.
/// Original: `TRANSFER_MANAGER::post_loan_cancelled_news` (0x8e23d0, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_loan_cancelled_news(this: usize, offer: usize, reason: u32) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0xf, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_3 loan cancelled news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb7, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, offer.buyer_club_id() as u32);
    exe::newsitem_set_slot(n, 5, news_contract_club_id(p));
    exe::newsitem_set_slot(n, 6, reason as i16 as i32 as u32);
    let division = buyer.division();
    exe::newsitem_set_slot(n, 7, if division.is_null() { u32::MAX } else { read_u32(division.addr()) });
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_loan_cancelled_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_loan_cancelled_news(this: usize, offer: usize, reason: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, u32)>(IDX_POST_LOAN_CANCELLED_NEWS)(this, offer, reason) // simplification: original only
}

/// Posts the news that a transfer waits a few weeks for work permit decisions, to the human clubs involved.
///
/// `post_work_permit_delay_news(offer)`, from `advance_offer_to_club_approval` (0x8c2f50) before the offer waits for
/// the permits. The selling club is the club of the target's main contract (not of type 5, else none); the buyer the
/// offer's `buyer_club_id()`. The recipients: `exe::transfer_manager_collect_offer_news_recipients` with 0xf, up to
/// 30; with none, nothing. News 0xfb9: 0..3 the target, 4 the buyer's id, 5 the club of his main contract or −1
/// (`news_contract_club_id_or_none`), 6 whether the target needs a permit at the buyer
/// (`exe::transfer_manager_player_needs_work_permit` with 0), 7 how many exchange players (`exchange_players()`,
/// rewound) need one at the seller, and 8..11 the first of them, when there is one.
/// Original: `TRANSFER_MANAGER::post_work_permit_delay_news` (0x8e2a00, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn post_work_permit_delay_news(this: usize, offer: usize) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let seller = offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 0xf, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfb9, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, read_u32(buyer.addr()));
    exe::newsitem_set_slot(n, 5, news_contract_club_id_or_none(p));
    exe::newsitem_set_slot(n, 6, exe::transfer_manager_player_needs_work_permit(this, p, buyer, 0));
    let mut count: i8 = 0;
    let mut first = Staff(0);
    let list = offer.exchange_players();
    if !list.is_null() {
        transfer_manager_llist_rewind(list);
        let mut x = exe::llist_get_next(list);
        while x != 0 {
            let e = staff_records_staff_by_id(read_usize(x));
            if exe::transfer_manager_player_needs_work_permit(this, e, seller, 0) != 0 {
                if first.is_null() {
                    first = e;
                }
                count += 1;
            }
            x = exe::llist_get_next(offer.exchange_players());
        }
    }
    exe::newsitem_set_slot(n, 7, count as i32 as u32);
    if !first.is_null() {
        covered!("rx05_3 exchange player needs a permit");
        write_person_news_slots(n, 8, first);
    }
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_work_permit_delay_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_work_permit_delay_news(this: usize, offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_POST_WORK_PERMIT_DELAY_NEWS)(this, offer) // simplification: original only
}

/// Posts the news that a player received a work permit for his move to a club, to the human clubs of the offer.
///
/// `post_work_permit_granted_news(person, club, offer)`, from `check_offer_work_permits` (0x8c7690) for the target
/// and for each exchange player. The recipients: `exe::transfer_manager_collect_offer_news_recipients` with 3, up to
/// 30; with none, nothing. News 0xfba: 0..3 the person, 4 the club's id, 5 the club of his main contract or −1
/// (`news_contract_club_id_or_none`).
/// Original: `TRANSFER_MANAGER::post_work_permit_granted_news` (0x8e3130, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn post_work_permit_granted_news(this: usize, person: usize, club: usize, offer: usize) {
    let mut clubs = [0usize; 30];
    let q = exe::transfer_manager_collect_offer_news_recipients(this, offer, 3, clubs.as_mut_ptr(), 0x1e) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_3 work permit granted news");
    let p = Staff(person);
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfba, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, read_u32(club));
    exe::newsitem_set_slot(n, 5, news_contract_club_id_or_none(p));
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_work_permit_granted_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_work_permit_granted_news(this: usize, person: usize, club: usize, offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize)>(IDX_POST_WORK_PERMIT_GRANTED_NEWS)(this, person, club, offer) // simplification: original only
}

/// Posts the news that an exchange player failed to get a work permit and left the offer, to the human buying and
/// selling clubs.
///
/// `post_exchange_player_permit_refused_news(offer, person, value)`, from `check_offer_work_permits` (0x8c7690). The
/// selling club is the club of the target's main contract (not of type 5, else none); the buyer the offer's
/// `buyer_club_id()`. Without a human manager at the buyer nor at the seller (`exe::news_club_has_human_manager`),
/// nothing. News 0xfbb: 0 the seller's id (none reads address 0, as the original), 1 the buyer's, 2..5 the target
/// (`target_staff_id()`), 6..9 the exchange player `person`, 10 `value`, 11 the offer's `fee()`; it goes to the buyer
/// and, when there is one, to the seller.
/// Original: `TRANSFER_MANAGER::post_exchange_player_permit_refused_news` (0x8e35a0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn post_exchange_player_permit_refused_news(_this: usize, offer: usize, person: usize, value: u32) {
    let offer = Offer(offer);
    let p = staff_records_staff_by_id(offer.target_staff_id());
    let seller = offer_contract_club(transfer_manager_main_contract_stored(p.addr()), true);
    let buyer = friendly_club_by_id(offer.buyer_club_id());
    let news = read_usize(G_NEWS);
    if exe::news_club_has_human_manager(news, buyer) == 0 && (seller == 0 || exe::news_club_has_human_manager(read_usize(G_NEWS), seller) == 0) {
        return;
    }
    covered!("rx05_4 exchange player permit refused news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfbb, 0);
    exe::newsitem_set_slot(n, 0, read_u32(seller));
    exe::newsitem_set_slot(n, 1, read_u32(buyer.addr()));
    write_person_news_slots(n, 2, p);
    write_person_news_slots(n, 6, Staff(person));
    exe::newsitem_set_slot(n, 10, value);
    exe::newsitem_set_slot(n, 11, offer.fee() as u32);
    exe::news_send_to_club_manager(read_usize(G_NEWS), n, buyer);
    if seller != 0 {
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, seller);
    }
}

/// Comparer for `post_exchange_player_permit_refused_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_exchange_player_permit_refused_news(this: usize, offer: usize, person: usize, value: u32) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32)>(IDX_POST_EXCHANGE_PLAYER_PERMIT_REFUSED_NEWS)(this, offer, person, value) // simplification: original only
}

/// Posts the news that a player's relegation or non-promotion release clause became active.
///
/// `post_release_clause_activated_news(person, competition, kind, contract)`, from the contract manager's clause
/// triggers (0x4cced0, with kind 3). Nothing without a person or a competition, without a main contract
/// (`transfer_manager_main_contract_stored`) or its club, for a retiring player (`exe::player_regen_get_retirement_status`
/// = 1) or one with a future transfer (`exe::transfer_manager_get_future_transfer` with 0). The recipients:
/// `exe::transfer_manager_collect_player_news_recipients` with 0xa, up to 20; with none, nothing. News 0xfbf: 0..3 the
/// person, 4 the id of his contract's club (any contract type; looked up again), 5 the competition's id, 6 `kind`
/// (signed byte), 7 the clause's `release_fee()` from `contract`.
/// Original: `TRANSFER_MANAGER::post_release_clause_activated_news` (0x8e3db0, transfer_manager.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn post_release_clause_activated_news(this: usize, person: usize, competition: usize, kind: u32, contract: usize) {
    if person == 0 || competition == 0 {
        return;
    }
    let p = Staff(person);
    let c = transfer_manager_main_contract_stored(person);
    if c.is_null() || friendly_club_by_id(c.club()).is_null() {
        return;
    }
    if exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) == 1 {
        return;
    }
    if exe::transfer_manager_get_future_transfer(this, p, 0) != 0 {
        return;
    }
    let mut clubs = [0usize; 20];
    let q = exe::transfer_manager_collect_player_news_recipients(this, p, 0xa, clubs.as_mut_ptr(), 0x14) as i8;
    if q == 0 {
        return;
    }
    covered!("rx05_4 release clause news");
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xfbf, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, read_u32(offer_contract_club(transfer_manager_main_contract_stored(person), false)));
    exe::newsitem_set_slot(n, 5, read_u32(competition));
    exe::newsitem_set_slot(n, 6, kind as i8 as i32 as u32);
    exe::newsitem_set_slot(n, 7, Contract(contract).release_fee() as u32);
    send_news_to_clubs(n, &clubs, q);
}

/// Comparer for `post_release_clause_activated_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_release_clause_activated_news(this: usize, person: usize, competition: usize, kind: u32, contract: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, u32, usize)>(IDX_POST_RELEASE_CLAUSE_ACTIVATED_NEWS)(this, person, competition, kind, contract) // simplification: original only
}

/// Posts the news that a contract offer is cancelled because the revised work permit was refused.
///
/// `post_contract_permit_refused_news(person, contract_offer)`, from `complete_accepted_contract_offer` (0x8c38b0).
/// News 0xbcc: 0..3 the person, 4 the offering club's id (`contract_offer`'s `.club()`). It goes to the club of the
/// person's main contract (any type; 0 without one) when the contract and its club exist; then, when that club is not
/// the offering one, to the same club again.
///
/// Defect of the original: the second delivery was meant for the offering club (it is tested against it), but it
/// sends to the person's own club again, so the offering club never gets the news and the player's club gets it
/// twice. The copy keeps it.
/// Original: `TRANSFER_MANAGER::post_contract_permit_refused_news` (0x8e4290, transfer_manager.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn post_contract_permit_refused_news(_this: usize, person: usize, contract_offer: usize) {
    let p = Staff(person);
    let offer = Contract(contract_offer);
    let mut local = [0u32; 0x38]; // the local news item (0xe0 bytes)
    let n = local.as_mut_ptr() as usize;
    exe::new_newsitem(n, 0xbcc, 0);
    write_person_news_slots(n, 0, p);
    exe::newsitem_set_slot(n, 4, offer.club() as u32);
    let has_club = || {
        let c = transfer_manager_main_contract_stored(person);
        !c.is_null() && !friendly_club_by_id(c.club()).is_null()
    };
    if has_club() {
        let club = offer_contract_club(transfer_manager_main_contract_stored(person), false);
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
    }
    if has_club() && read_u32(offer_contract_club(transfer_manager_main_contract_stored(person), false)) != offer.club() as u32 {
        covered!("rx05_4 contract permit refused news sent again");
        let club = offer_contract_club(transfer_manager_main_contract_stored(person), false);
        exe::news_send_to_club_manager(read_usize(G_NEWS), n, club);
    }
}

/// Comparer for `post_contract_permit_refused_news`: the original only (the item goes to the managers' inboxes).
pub(crate) unsafe extern "thiscall" fn compare_post_contract_permit_refused_news(this: usize, person: usize, contract_offer: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize)>(IDX_POST_CONTRACT_PERMIT_REFUSED_NEWS)(this, person, contract_offer) // simplification: original only
}

/// Writes the headline or the body of the news that a transfer or a player swap was agreed, with the date it goes
/// through.
///
/// `write_transfer_agreed_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the body,
/// 5 in the headline), the buying club of slot 4, the selling club of slot 5 (−1 none), the cash part of slot 6 and
/// the total value of slot 8 (both read as floats), the date in slots 10 (day) and 11 (year), and the exchange players
/// from slot 13 (`NewsPlayerList`, count in slot 12).
///
/// The body: when the value is above the cash, the "in a deal worth <value>" templates (0xa9c0c0, or 0xa9bfc4 "plus
/// <players>"); otherwise, with cash above 0, "for <cash>" (0xa9bf10, or 0xa9bd20 with the players); without cash, the
/// swap template 0xa9bc3c with players, else 0xa9be7c (both clubs) or 0xa9be10 (no selling club). The sums go through
/// `news_text_money`; the club names are the short names with their gender, and the person's name follows the grammar
/// marker 0x64. Then "The transfer will go through on <date>" (0xa9bbec, `exe::date_get_long_date_string`) and the
/// links: the buyer, the seller when there is one, the person and the named exchange players (0x7d7).
/// The headline: "<buyer> to sign <name>" (0xa9bb9c) with the links to the buyer and the person.
///
/// Defect of the original: the "deal worth" templates read the selling club without checking slot 5, so a value
/// above the cash with no selling club (−1) would print the record before the club table; it does not happen in the
/// transfers that post this news. The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_transfer_agreed_news_text` (0x8e08e0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_agreed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (person, s1, s2, s3, s4) = (slot(0), slot(1), slot(2), slot(3), slot(4));
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        let buyer = club_at(s4 as i32 as isize);
        let g = buyer.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa9bb9c, g, g, buyer.addr() + club::SHORT_NAME, np); // "<club> to sign <name>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s4);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let cash = slot(6) as i32 as f32;
    let value = slot(8) as i32 as f32;
    let (day, year) = (slot(10), slot(11));
    let players = NewsPlayerList::read(news, 0xd, slot(12) as i8);
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let mut date = [0u8; 8];
    exe::new_date(date.as_mut_ptr() as usize, day, year);
    let mut when = [0u8; 0xc8];
    exe::date_get_long_date_string(date.as_ptr() as usize, when.as_mut_ptr() as usize, 0xc8, 0xff);
    let buyer = club_at(s4 as i32 as isize);
    let seller = club_at(s5 as i32 as isize);
    let g4 = buyer.short_gender_name() as i8 as i32;
    let g5 = seller.short_gender_name() as i8 as i32;
    let (n4, n5) = (buyer.addr() + club::SHORT_NAME, seller.addr() + club::SHORT_NAME);
    let list = players.text.as_ptr() as usize;
    let mut money = [0u8; 0x34];
    let mp = money.as_ptr() as usize;
    if value > cash {
        news_text_money(value as i32 as u32, &mut money);
        if players.count == 0 {
            covered!("rx05_5 deal worth");
            fmt(NEWS_TEXT_BUFFER, 0xa9c0c0, 0x64, g4, g4, g5, g5, np, n4, n5, mp); // rx05_5: in a deal worth
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa9bfc4, 0x64, g4, g4, g5, g5, np, n4, n5, mp, list);
        }
    } else {
        news_text_money(cash as i32 as u32, &mut money);
        let paid = cash > read_f32(rdata::F32_0);
        if players.count == 0 {
            if paid {
                fmt(NEWS_TEXT_BUFFER, 0xa9bf10, 0x64, g4, g4, g5, g5, np, n4, n5, mp);
            } else if s5 as i32 != -1 {
                fmt(NEWS_TEXT_BUFFER, 0xa9be7c, 0x64, g4, g4, g5, g5, np, n4, n5);
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa9be10, 0x64, g4, g4, np, n4);
            }
        } else if paid {
            fmt(NEWS_TEXT_BUFFER, 0xa9bd20, 0x64, g4, g4, g5, g5, np, n4, n5, mp, list);
        } else {
            covered!("rx05_5 player swap agreed");
            fmt(NEWS_TEXT_BUFFER, 0xa9bc3c, 0x64, g4, g4, g5, g5, np, n4, n5, list);
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    fmt(NEWS_TEXT_BUFFER, 0xa9bbec, 0x64, when.as_ptr() as usize); // "The transfer will go through on <date>."
    news_text_append(out, NEWS_TEXT_BUFFER);
    news_text_link_club(out, s4);
    if s5 as i32 != -1 {
        news_text_link_club(out, s5);
    }
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    players.link(out);
}

/// Comparer for `write_transfer_agreed_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_agreed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_AGREED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_agreed_news_text(this, news, full, t), || format!("write_transfer_agreed_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club rejected, dismissed or cancelled an offer, or that the
/// bidder withdrew it, with the reasons.
///
/// `write_offer_rejected_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the body,
/// 5 in the headline), the selling club of slot 4 (−1 none), the bidding club of slot 5, slot 6 a part exchange, slot
/// 7 the outcome (2 rejected by the seller, 3 withdrawn by the bidder), slot 8 the kind and the reason flags (low
/// word), slot 9 a loan (1), slot 10 the cash of the bid (as money text when not 0, `exe::cash_format_money` with 200
/// bytes), slot 11 a competition (−1 none), slot 12 "the" rather than "a".
///
/// The body (`offer_rejected_template`, `offer_withdrawn_template`) in `NEWS_TEXT_BUFFER`, the reasons
/// (`offer_rejected_reasons`) for the rejected kinds without their own text; then the links: the seller when there is
/// one, the bidder, the person (0x7d7) and the competition of slot 11 (0x7d0). The headline for a rejection: "transfer
/// cancelled" (0xa91c98, kind 6), "loan bid rejected" (0xa91de4) or "transfer bid rejected" (0xa91da4); for a
/// withdrawal: "loan bid withdrawn" (0xa91d68) or "transfer bid withdrawn" (0xa91d28) for kind 0, "<bidder> give up on
/// <name>" (0xa91cd4) with flag 2, else "transfer cancelled"; and the person's link.
///
/// Defects of the original: for a rejected delay of a withdrawn bid (kind 6) and for the part exchange delay the
/// clubs are printed swapped while their genders keep the slot order (`Swapped`, `DelaySwapped`); an outcome other
/// than 2 or 3 in the headline, or a withdrawal kind without a text, writes no text and sets whatever the shared
/// buffer still holds. The copy keeps them.
/// Original: `TRANSFER_MANAGER::write_offer_rejected_news_text` (0x8d5420, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_rejected_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (person, s1, s2, s3, s5) = (slot(0), slot(1), slot(2), slot(3), slot(5));
        let outcome = slot(7) as u8;
        let kind = slot(8);
        let loan = slot(9) as u8 == 1;
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        let cancelled = || fmt(NEWS_TEXT_BUFFER, 0xa91c98, 0x64, np); // "<name> transfer cancelled"
        if outcome == 2 {
            if kind as u16 == 6 {
                cancelled();
            } else if loan {
                fmt(NEWS_TEXT_BUFFER, 0xa91de4, np); // "<name> loan bid rejected"
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa91da4, np); // "<name> transfer bid rejected"
            }
        } else if outcome == 3 {
            if kind as u16 == 0 {
                let t = if loan { 0xa91d68 } else { 0xa91d28 }; // "<name> loan / transfer bid withdrawn"
                fmt(NEWS_TEXT_BUFFER, t, np);
            } else if kind & 2 != 0 {
                let bidder = club_at(s5 as i32 as isize);
                let g = bidder.short_gender_name() as i8 as i32;
                fmt(NEWS_TEXT_BUFFER, 0xa91cd4, g, g, bidder.addr() + club::SHORT_NAME, np); // "<club> give up on <name>"
            } else {
                cancelled();
            }
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let exchange = slot(6) != 0;
    let outcome = slot(7) as u8;
    let flags = slot(8);
    let loan = slot(9) as u8 == 1;
    let cash = slot(10);
    let competition = slot(11);
    let the = slot(12) != 0;
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let mut money = [0u8; 0xc8];
    if cash != 0 {
        let amount = exe::cash_get_display_amount(&cash, 6);
        exe::cash_format_money(money.as_mut_ptr() as usize, 0xc8, amount, 6);
    }
    let seller = s4 as i32 != -1;
    let mut reasons = [0u8; 0x418];
    let chosen = if outcome == 2 {
        offer_rejected_reasons(flags, competition, &mut reasons);
        Some(offer_rejected_template(exchange, flags as u16, loan, cash != 0, the, seller))
    } else {
        offer_withdrawn_template(exchange, flags as u16, seller)
    };
    if let Some((template, args)) = chosen {
        covered!("rx05_6 offer rejected body");
        // the seller (slot 4) is only read by the templates that name him: −1 would point before the club table
        let c4 = || club_at(s4 as i32 as isize);
        let c5 = club_at(s5 as i32 as isize);
        let g4 = || c4().short_gender_name() as i8 as i32;
        let n4 = || c4().addr() + club::SHORT_NAME;
        let (g5, n5) = (c5.short_gender_name() as i8 as i32, c5.addr() + club::SHORT_NAME);
        let (mp, rp) = (money.as_ptr() as usize, reasons.as_ptr() as usize);
        let b = NEWS_TEXT_BUFFER;
        use RejectedArgs::*;
        match args {
            Std => fmt(b, template, g4(), g4(), g5, g5, n4(), n5, np),
            Money => fmt(b, template, g4(), g4(), g5, g5, n4(), mp, n5, np),
            StdReasons => fmt(b, template, g4(), g4(), g5, g5, n4(), n5, np, rp),
            MoneyReasons => fmt(b, template, g4(), g4(), g5, g5, n4(), mp, n5, np, rp),
            Cancelled => fmt(b, template, g4(), g4(), g5, g5, n4(), np, n5),
            CancelledMoney => fmt(b, template, g4(), g4(), g5, g5, n4(), mp, np, n5),
            Swapped => fmt(b, template, g4(), g4(), g5, g5, n5, n4(), np),
            Withdrawn => fmt(b, template, g5, g5, g4(), g4(), n5, n4(), np),
            Delay => fmt(b, template, g4(), g4(), g5, g5, 0x64, n4(), n5, np), // rx05_6: the delay refused
            DelaySwapped => fmt(b, template, g4(), g4(), g5, g5, 0x64, n5, n4(), np),
            OneClub => fmt(b, template, g5, g5, n5, np),
            OneClubNameFirst => fmt(b, template, g5, g5, np, n5),
        };
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if seller {
        news_text_link_club(out, s4);
    }
    news_text_link_club(out, s5);
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    if competition as i32 != -1 {
        let comp = read_usize(G_CLUB_COMP_TABLE).wrapping_add((competition as usize).wrapping_mul(0x6b));
        exe::text_add_link(out, (comp + competition::SHORT_NAME) as *const u8, 0x7d0, comp);
    }
}

/// Comparer for `write_offer_rejected_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_rejected_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_REJECTED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_rejected_news_text(this, news, full, t), || format!("write_offer_rejected_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player's contract cannot be extended because a revised work
/// permit is refused.
///
/// `write_contract_permit_refused_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in
/// the body, 5 in the headline) and the club of slot 4. The body: "<name>'s contract with <club> may not be extended
/// ..." (0xa9db94, the grammar marker 0x64 after the name, the club's short name and gender), the person's link
/// (0x7d7) and the club's (0x7d5). The headline: "<name> contract offer cancelled" (0xa9db58) and the person's link.
/// Original: `TRANSFER_MANAGER::write_contract_permit_refused_news_text` (0x8e4460, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_contract_permit_refused_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, s1, s2, s3, s4) = (slot(0), slot(1), slot(2), slot(3), slot(4));
    if full != 0 {
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let club = club_at(s4 as i32 as isize);
        let g = club.short_gender_name() as i8 as i32;
        covered!("rx05_7 contract not extended body");
        fmt(NEWS_TEXT_BUFFER, 0xa9db94, 0x64, g, g, np, club.addr() + club::SHORT_NAME); // rx05_7: contract not extended
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        news_text_link_club(out, s4);
    } else {
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9db58, 0x64, np); // "<name> contract offer cancelled"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    }
}

/// Comparer for `write_contract_permit_refused_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_contract_permit_refused_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_CONTRACT_PERMIT_REFUSED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_contract_permit_refused_news_text(this, news, full, t), || format!("write_contract_permit_refused_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player's work permit is extended for a year, or that it
/// expires because he played too few games.
///
/// `write_work_permit_renewal_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the
/// body, 5 in the headline), slot 4 renewed (≠ 0), slot 5 the nation. The body: renewed, "<name>'s work permit has
/// been extended for another year." (0xa9d8d0); otherwise "... has expired and will not be renewed due to him not
/// having played enough games in <nation>." (0xa9d82c, the nation's name and gender); the person's link (0x7d7) and
/// the nation's, to its national team (`exe::database_get_national_team`, 0x7d5), in both. The headline: "work permit
/// renewed" (0xa9d7f4) or "work permit expires" (0xa9d7bc) and the person's link.
/// Original: `TRANSFER_MANAGER::write_work_permit_renewal_news_text` (0x8e3b80, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_work_permit_renewal_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, s1, s2, s3, renewed, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    if full != 0 {
        news_text_person_name(s1, s2, s3, &mut name, 1, person);
        let nation = Nation(nation_by_id(s5 as usize));
        if renewed != 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa9d8d0, 0x64, np); // "... extended for another year."
        } else {
            covered!("rx05_7 work permit expires");
            let g = nation.gender_name() as i8 as i32;
            fmt(NEWS_TEXT_BUFFER, 0xa9d82c, 0x64, g, g, np, nation.addr() + 4); // +4: the nation's name
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        let team = exe::database_get_national_team(nation);
        exe::text_add_link(out, (nation.addr() + 4) as *const u8, 0x7d5, team);
    } else {
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        let t = if renewed != 0 { 0xa9d7f4 } else { 0xa9d7bc }; // "work permit renewed" / "work permit expires"
        fmt(NEWS_TEXT_BUFFER, t, 0x64, np);
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    }
}

/// Comparer for `write_work_permit_renewal_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_work_permit_renewal_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_WORK_PERMIT_RENEWAL_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_work_permit_renewal_news_text(this, news, full, t), || format!("write_work_permit_renewal_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a proposed transfer collapsed because the buying club will not
/// release the funds.
///
/// `write_funds_refused_news_text(news, full, out)`: the selling club of slot 0 (read only for the body), the buying
/// club of slot 1, the person of slot 2 (name from slots 3-5; mode 1 in the body, 5 in the headline). The body:
/// "<name>'s proposed transfer from <seller> to <buyer> has collapsed as <buyer> will not release the funds"
/// (0xa98e74: the clubs' long names with the genders of their short names, the grammar marker 0x64 after the name),
/// the links to the person (0x7d7), the buyer and the seller (0x7d5). The headline: "<name> transfer to <buyer> falls
/// through" (0xa98e14) with the links to the person and the buyer.
///
/// Defect of the original: the body prints the clubs' long names (`club::NAME`) with the genders of their short
/// names (`club::SHORT_GENDER_NAME`, not `club::GENDER_NAME`). The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_funds_refused_news_text` (0x8dd830, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_funds_refused_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (s1, person, s3, s4, s5) = (slot(1), slot(2), slot(3), slot(4), slot(5));
    let buyer = club_at(s1 as i32 as isize);
    if full != 0 {
        let s0 = slot(0);
        news_text_person_name(s3, s4, s5, &mut name, 1, person);
        let seller = club_at(s0 as i32 as isize);
        let (gb, gs) = (buyer.short_gender_name() as i8 as i32, seller.short_gender_name() as i8 as i32);
        let (nb, ns) = (buyer.addr() + club::NAME, seller.addr() + club::NAME);
        covered!("rx05_7 funds refused body");
        fmt(NEWS_TEXT_BUFFER, 0xa98e74, 0x64, gs, gs, gb, gb, gb, gb, np, ns, nb, nb); // rx05_7: the funds refused
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
        news_text_link_club(out, s1);
        news_text_link_club(out, s0);
    } else {
        news_text_person_name(s3, s4, s5, &mut name, 5, person);
        let g = buyer.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa98e14, 0x64, g, g, np, buyer.addr() + club::SHORT_NAME); // "... falls through"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s3, s4, s5, 0x7d7);
        news_text_link_club(out, s1);
    }
}

/// Comparer for `write_funds_refused_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_funds_refused_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_FUNDS_REFUSED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_funds_refused_news_text(this, news, full, t), || format!("write_funds_refused_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player has a conditional work permit for his move to a club.
///
/// `write_work_permit_granted_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the
/// body, 5 in the headline), the destination club of slot 4 and the player's club of slot 5 (−1 none). The body:
/// "<club 5>'s <name> has been granted a conditional <nationality> work permit for his move to <club 4>." (0xa9d444)
/// or, without club 5, "<name> has been granted ..." (0xa9d39c); the nationality is the adjective of club 4's nation
/// (`club_nationality_adjective`). The links: club 4, club 5 when there is one (0x7d5) and the person (0x7d7). The
/// headline: "<name> granted work permit" (0xa9d364) and the person's link.
/// Original: `TRANSFER_MANAGER::write_work_permit_granted_news_text` (0x8e32c0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_work_permit_granted_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (person, s1, s2, s3) = (slot(0), slot(1), slot(2), slot(3));
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9d364, 0x64, np); // "<name> granted work permit"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let to = club_at(s4 as i32 as isize);
    let mut nationality = [0u8; 0x64];
    club_nationality_adjective(to, &mut nationality);
    let g4 = to.short_gender_name() as i8 as i32;
    let (n4, nat) = (to.addr() + club::SHORT_NAME, nationality.as_ptr() as usize);
    if s5 as i32 != -1 {
        let from = club_at(s5 as i32 as isize);
        let g5 = from.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa9d444, g5, g5, 0x64, 0x64, g4, g4, from.addr() + club::SHORT_NAME, np, nat, n4); // rx05_8: the permit granted
    } else {
        fmt(NEWS_TEXT_BUFFER, 0xa9d39c, 0x64, 0x64, g4, g4, np, nat, n4);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s4);
    if s5 as i32 != -1 {
        covered!("rx05_8 permit granted from a club");
        news_text_link_club(out, s5);
    }
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
}

/// Comparer for `write_work_permit_granted_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_work_permit_granted_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_WORK_PERMIT_GRANTED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_work_permit_granted_news_text(this, news, full, t), || format!("write_work_permit_granted_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player's release clause is active after his club's result in
/// a competition.
///
/// `write_release_clause_activated_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 200
/// bytes; mode 1 in the body, 5 in the headline), the club of slot 4, the competition of slot 5, slot 6 the clause
/// kind (3 relegation) and slot 7 the fee (`exe::cash_format_money`, 200 bytes). The body: "<name> can now leave
/// <club> for a transfer fee of <fee> due to the club being relegated from" (0xa9da60, kind 3) or "... not achieving
/// promotion from" (0xa9d960) "the <competition>" (its long name and gender); the links to the person (0x7d7), the
/// club (0x7d5) and the competition (0x7d0) when it has an object (`G_COMP_OBJECT_TABLE`). The headline: "<name>
/// release clause activated" (0xa9d924) and the person's link.
/// Original: `TRANSFER_MANAGER::write_release_clause_activated_news_text` (0x8e3f90, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_release_clause_activated_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, s1, s2, s3) = (slot(0), slot(1), slot(2), slot(3));
    if full == 0 {
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0xc8, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9d924, 0x64, np); // "<name> release clause activated"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    let (s4, s5) = (slot(4), slot(5));
    let kind = slot(6) as u8;
    let fee = slot(7);
    let mut money = [0u8; 0xc8];
    let amount = exe::cash_get_display_amount(&fee, 6);
    exe::cash_format_money(money.as_mut_ptr() as usize, 0xc8, amount, 6);
    exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0xc8, 1, person);
    let comp = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((s5 as usize).wrapping_mul(0x6b)));
    let club = club_at(s4 as i32 as isize);
    let gc = club.short_gender_name() as i8 as i32;
    let gp = comp.gender_name() as i8 as i32;
    let t = if kind == 3 { 0xa9da60 } else { 0xa9d960 }; // rx05_8: relegated / not promoted
    fmt(NEWS_TEXT_BUFFER, t, gc, gc, gp, gp, np, club.addr() + club::SHORT_NAME, money.as_ptr() as usize, comp.addr() + competition::NAME);
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    news_text_link_club(out, s4);
    if read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add((s5 as usize).wrapping_mul(4))) != 0 {
        covered!("rx05_8 release clause competition link");
        exe::text_add_link(out, (comp.addr() + competition::NAME) as *const u8, 0x7d0, comp);
    }
}

/// Comparer for `write_release_clause_activated_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_release_clause_activated_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_RELEASE_CLAUSE_ACTIVATED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_release_clause_activated_news_text(this, news, full, t), || format!("write_release_clause_activated_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player who failed to get a work permit is removed from a part
/// exchange offer.
///
/// `write_exchange_player_permit_refused_news_text(news, full, out)`: the exchange player of slot 6 (name from slots
/// 7-9; mode 1 in the body, 5 in the headline), the selling club of slot 0, the buying club of slot 1 (his club), the
/// target of slot 2 (name from slots 3-5), slot 10 the new fee and slot 11 the old one. The body: "<buyer>'s
/// <player> has been removed from the part exchange offer for <seller>'s <target> as he failed to get a <nationality>
/// work permit" (0xa9d550; the nationality of the seller's nation, `club_nationality_adjective`), with "The transfer
/// fee will be adjusted to <fee>." (0xa9d660, `exe::cash_format_money` with 100 bytes) when the new fee is above the
/// old one (signed). The links: the seller, the buyer (0x7d5), the target and the exchange player (0x7d7). The
/// headline: "<player> fails to get work permit" (0xa9d514) and his link.
/// Original: `TRANSFER_MANAGER::write_exchange_player_permit_refused_news_text` (0x8e3780, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_exchange_player_permit_refused_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut player = [0u8; 0x12c];
    let pp = player.as_ptr() as usize;
    let (exchange, e1, e2, e3) = (slot(6), slot(7), slot(8), slot(9));
    if full == 0 {
        news_text_person_name(e1, e2, e3, &mut player, 5, exchange);
        fmt(NEWS_TEXT_BUFFER, 0xa9d514, 0x64, pp); // "<name> fails to get work permit"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &player, exchange, e1, e2, e3, 0x7d7);
        return;
    }
    let (s0, s1, target, t1, t2, t3) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let (new_fee, old_fee) = (slot(10), slot(11));
    let mut target_name = [0u8; 0x12c];
    news_text_person_name(t1, t2, t3, &mut target_name, 1, target);
    news_text_person_name(e1, e2, e3, &mut player, 1, exchange);
    let seller = club_at(s0 as i32 as isize);
    let buyer = club_at(s1 as i32 as isize);
    let mut nationality = [0u8; 0x64];
    let tp = target_name.as_ptr() as usize;
    let (ns, nb, nat) = (seller.addr() + club::SHORT_NAME, buyer.addr() + club::SHORT_NAME, nationality.as_ptr() as usize);
    if new_fee as i32 > old_fee as i32 {
        let mut money = [0u8; 0x64];
        let amount = exe::cash_get_display_amount(&new_fee, 6);
        exe::cash_format_money(money.as_mut_ptr() as usize, 0x64, amount, 6);
        club_nationality_adjective(seller, &mut nationality);
        let (gs, gb) = (seller.short_gender_name() as i8 as i32, buyer.short_gender_name() as i8 as i32);
        covered!("rx05_8 exchange player permit refused with the fee");
        fmt(NEWS_TEXT_BUFFER, 0xa9d660, gb, gb, gs, gs, 0x64, 0x64, nb, pp, ns, tp, nat, money.as_ptr() as usize);
    } else {
        club_nationality_adjective(seller, &mut nationality);
        let (gs, gb) = (seller.short_gender_name() as i8 as i32, buyer.short_gender_name() as i8 as i32);
        fmt(NEWS_TEXT_BUFFER, 0xa9d550, gb, gb, gs, gs, 0x64, 0x64, nb, pp, ns, tp, nat); // rx05_8: removed from the swap
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s0);
    news_text_link_club(out, s1);
    news_text_link_person(out, &target_name, target, t1, t2, t3, 0x7d7);
    news_text_link_person(out, &player, exchange, e1, e2, e3, 0x7d7);
}

/// Comparer for `write_exchange_player_permit_refused_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_exchange_player_permit_refused_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_EXCHANGE_PLAYER_PERMIT_REFUSED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_exchange_player_permit_refused_news_text(this, news, full, t), || format!("write_exchange_player_permit_refused_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player decided to join a club on loan until a date.
///
/// `write_loan_accepted_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3; mode 1 in the body,
/// 5 in the headline), the loan club of slot 4, his club of slot 5, the end date in slots 8 (day) and 9 (year). The
/// body: "<club 5>'s <name> has decided to join <club 4> on loan until <date>." (0xa9c6d8), or without the first
/// club when club 5's `.manager()` is the current human manager (`G_SCREEN_RECORDS_MANAGER` of the current slot)
/// (0xa9c644); the date by `exe::date_get_long_date_string`. The links: club 4, club 5 (0x7d5) and the person (0x7d7).
/// The headline: "<name> accepts loan contract" (0xa9c604) and the person's link.
/// Original: `TRANSFER_MANAGER::write_loan_accepted_news_text` (0x8e20a0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_loan_accepted_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        let (person, s1, s2, s3) = (slot(0), slot(1), slot(2), slot(3));
        news_text_person_name(s1, s2, s3, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9c604, 0x64, np); // "<name> accepts loan contract"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let (day, year) = (slot(8), slot(9));
    let from = club_at(s5 as i32 as isize);
    let human = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
    let manager = from.manager().addr();
    let mine = manager != 0 && manager == human;
    news_text_person_name(s1, s2, s3, &mut name, 1, person);
    let mut date = [0u8; 8];
    exe::new_date(date.as_mut_ptr() as usize, day, year);
    let mut until = [0u8; 0xc8];
    exe::date_get_long_date_string(date.as_ptr() as usize, until.as_mut_ptr() as usize, 0xc8, 0xff);
    let to = club_at(s4 as i32 as isize);
    let g4 = to.short_gender_name() as i8 as i32;
    let up = until.as_ptr() as usize;
    if !mine {
        let g5 = from.short_gender_name() as i8 as i32;
        fmt(NEWS_TEXT_BUFFER, 0xa9c6d8, g5, g5, 0x64, g4, g4, 0x64, from.addr() + club::SHORT_NAME, np, to.addr() + club::SHORT_NAME, up); // rx05_9: loan accepted
    } else {
        covered!("rx05_9 loan accepted from the human's club");
        fmt(NEWS_TEXT_BUFFER, 0xa9c644, 0x64, g4, g4, 0x64, np, to.addr() + club::SHORT_NAME, up);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s4);
    news_text_link_club(out, s5);
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
}

/// Comparer for `write_loan_accepted_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_loan_accepted_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_LOAN_ACCEPTED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_loan_accepted_news_text(this, news, full, t), || format!("write_loan_accepted_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of loan negotiation news, adding a line when the bidder cancelled or made a new
/// offer.
///
/// `write_loan_negotiation_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 200 bytes;
/// mode 1 in the body, 5 in the headline), the bidding club of slot 4, the player's club of slot 5, slot 10 the state.
/// With state 1 (not known yet) the offer is looked up (slot 6 its index in `G_TRANSFER_MANAGER`'s offers, the first
/// one when the index is not below the count; slot 7 its serial): an offer with that serial in status 1 keeps state
/// 1; in another status the state becomes that status and is stored in the news item's slot 11
/// (`exe::news_set_item_slot` for the current human manager); an offer for the same player (`.target_staff_id()`)
/// and bidder (`.buyer_club_id()`) gives 0, anything else 4, both stored in slot 10. The body: "<club 5> want to
/// negotiate over <club 4>'s loan offer for <name>." (0xa9dcf4, the long names and genders), the links to both clubs
/// (their long names, 0x7d5) and the person (0x7d7); then state 3 "<club 4> have cancelled the deal." (0xa9439c),
/// state 0 "<club 4> have made a new offer." (0xa9dcb8), appended when not empty; any other state empties
/// `NEWS_TEXT_BUFFER`. The headline: "<name> loan offer negotiation" (0xa9dc7c) and the person's link.
///
/// Defect of the original: the status of a found offer is stored in slot 11, not in the state slot 10, so the next
/// writing looks the offer up again. The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_loan_negotiation_news_text` (0x8e47a0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_loan_negotiation_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (person, s1, s2, s3, s4, s5) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5));
    let mut state = slot(10) as u8;
    if state == 1 {
        let index = slot(6) as i32;
        let serial = slot(7);
        let tm = read_usize(G_TRANSFER_MANAGER);
        let offers = read_usize(tm);
        let at = if index < read_i32(tm + 4) { offers.wrapping_add((index as usize).wrapping_mul(4)) } else { offers };
        let o = Offer(read_usize(at));
        let stored = if !o.is_null() && o.serial() as u32 == serial {
            if o.status() == 1 { None } else { Some((0xb, o.status())) }
        } else if !o.is_null() && o.target_staff_id() as u32 == person && o.buyer_club_id() as u32 == s4 {
            Some((0xa, 0))
        } else {
            Some((0xa, 4))
        };
        if let Some((k, v)) = stored {
            state = v;
            let human = read_usize(G_SCREEN_RECORDS_MANAGER + 0x300 * read_i16(G_SCREEN_MANAGER_CURRENT_SLOT) as isize as usize);
            exe::news_set_item_slot(read_usize(G_NEWS), human, read_usize(news + news_item::ID), k, v as i8 as i32 as u32, 0);
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    if full == 0 {
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0xc8, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9dc7c, np); // "<name> loan offer negotiation"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
        return;
    }
    exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0xc8, 1, person);
    let bidder = club_at(s4 as i32 as isize);
    let owner = club_at(s5 as i32 as isize);
    let (gb, go) = (bidder.gender_name() as i8 as i32, owner.gender_name() as i8 as i32);
    fmt(NEWS_TEXT_BUFFER, 0xa9dcf4, go, go, gb, gb, owner.addr() + club::NAME, bidder.addr() + club::NAME, np);
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    exe::text_add_link(out, (bidder.addr() + club::NAME) as *const u8, 0x7d5, bidder);
    exe::text_add_link(out, (owner.addr() + club::NAME) as *const u8, 0x7d5, owner);
    news_text_link_person(out, &name, person, s1, s2, s3, 0x7d7);
    let g = bidder.short_gender_name() as i8 as i32;
    let t = match state {
        3 => 0xa9439c, // "<club> have cancelled the deal." rx05_9
        0 => 0xa9dcb8, // "<club> have made a new offer."
        _ => {
            write_u8(NEWS_TEXT_BUFFER, 0);
            return;
        }
    };
    covered!("rx05_9 loan negotiation outcome");
    fmt(NEWS_TEXT_BUFFER, t, g, g, bidder.addr() + club::SHORT_NAME);
    if read_u8(NEWS_TEXT_BUFFER) != 0 {
        news_text_append(out, NEWS_TEXT_BUFFER);
    }
}

/// Comparer for `write_loan_negotiation_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_loan_negotiation_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_LOAN_NEGOTIATION_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_loan_negotiation_news_text(this, news, full, t), || format!("write_loan_negotiation_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a former club gets a cut of a player's transfer fee.
///
/// `write_former_club_fee_cut_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 400 bytes;
/// mode 1 in the body, 5 in the headline), the buying club of slot 4, the cut in slot 5 (`exe::cash_format_money`,
/// 0x32 bytes), the former club of slot 6 and the selling club of slot 7. The body: "<former club> have been given
/// <cut> as part of <name>'s transfer from <seller> to <buyer>." (0xa9e1cc) and the links to the three clubs (former,
/// seller, buyer; 0x7d5) and the person (0x7d7). The headline: "<former club> get cut of <name>'s transfer fee"
/// (0xa9e2bc) with the links to the former club and the person.
/// Original: `TRANSFER_MANAGER::write_former_club_fee_cut_news_text` (0x8e51d0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_former_club_fee_cut_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (person, s1, s2, s3, s4, cut, s6, s7) = (slot(0), slot(1), slot(2), slot(3), slot(4), slot(5), slot(6), slot(7));
    let mut name = [0u8; 0x190];
    let np = name.as_ptr() as usize;
    let former = club_at(s6 as i32 as isize);
    let gf = former.short_gender_name() as i8 as i32;
    let link_person = |name: &[u8; 0x190]| {
        let p = staff_at(person as i32 as isize);
        if exe::database_staff_matches_names(p, s1, s2, s3, 0usize) != 0 {
            exe::text_add_link(out, name.as_ptr(), 0x7d7, p);
        }
    };
    if full == 0 {
        exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x190, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9e2bc, gf, gf, 0x64, former.addr() + club::SHORT_NAME, np); // "... get cut of ..."
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s6);
        link_person(&name);
        return;
    }
    let mut money = [0u8; 0x34];
    news_text_money(cut, &mut money);
    exe::database_format_name_from_ids(s1, s2, s3, name.as_mut_ptr(), 0x190, 1, person);
    let buyer = club_at(s4 as i32 as isize);
    let seller = club_at(s7 as i32 as isize);
    let (gb, gs) = (buyer.short_gender_name() as i8 as i32, seller.short_gender_name() as i8 as i32);
    covered!("rx05_9 former club fee cut body");
    fmt(NEWS_TEXT_BUFFER, 0xa9e1cc, gf, gf, 0x64, gs, gs, gb, gb, former.addr() + club::SHORT_NAME, money.as_ptr() as usize, np, seller.addr() + club::SHORT_NAME, buyer.addr() + club::SHORT_NAME); // rx05_9: fee cut
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s6);
    news_text_link_club(out, s7);
    news_text_link_club(out, s4);
    link_person(&name);
}

/// Comparer for `write_former_club_fee_cut_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_former_club_fee_cut_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_FORMER_CLUB_FEE_CUT_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_former_club_fee_cut_news_text(this, news, full, t), || format!("write_former_club_fee_cut_news_text(news {:#x}, full {})", news, full));
}

/// The rejection reasons of a bid (slot 8 flags) as "They <reasons>": up to two of "see him as an indispensible
/// member" (0x200), "a valuable member" (0x400, not with 0x200), "have only recently purchased him" (0x100), "do not
/// want to sell him to a rival club" (0x800), "to another <competition> club" (0x1000, not with 0x800; the
/// competition of slot 11) and "regard him as an important player for the future" (0x2000, without 0x200 and 0x400),
/// joined with "and" (0x9a9f28). Nothing for flags 2 or 8.
pub(crate) unsafe fn offer_rejected_reasons(flags: u32, competition: u32, out: &mut [u8; 0x418]) {
    let fmt = news_text_format();
    let mut reasons = [[0u8; 0xfa]; 5];
    let mut r = 0usize;
    if flags & 0xa == 0 {
        let mut add = |r: &mut usize, template: usize, args: Option<(i32, usize)>| {
            let at = reasons[*r].as_mut_ptr() as usize;
            match args {
                Some((g, name)) => fmt(at, template, g, g, name),
                None => fmt(at, template),
            };
            *r += 1;
        };
        let indispensable = flags & 0x200 != 0;
        let valuable = flags & 0x400 != 0;
        if indispensable {
            add(&mut r, 0xa942d0, None); // "see him as an indispensible member of their squad"
        }
        if valuable && !indispensable {
            add(&mut r, 0xa942a4, None); // "see him as a valuable member of their squad"
        }
        if r < 2 && flags & 0x100 != 0 {
            add(&mut r, 0xa94280, None); // "have only recently purchased him"
        }
        let rival = flags & 0x800 != 0;
        if r < 2 && rival {
            add(&mut r, 0xa94258, None); // "do not want to sell him to a rival club"
        }
        if r < 2 && flags & 0x1000 != 0 && !rival {
            let comp = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((competition as usize).wrapping_mul(0x6b)));
            let g = comp.short_gender_name() as i8 as i32;
            add(&mut r, 0xa9420c, Some((g, comp.addr() + competition::SHORT_NAME))); // "... to another <comp> club"
        }
        if r < 2 && flags & 0x2000 != 0 && !indispensable && !valuable {
            add(&mut r, 0xa941d8, None); // "regard him as an important player for the future"
        }
    }
    let o = out.as_mut_ptr() as usize;
    match r {
        1 => {
            let n = reasons[0].iter().position(|&b| b == 0).unwrap_or(0xf9);
            out[..=n].copy_from_slice(&reasons[0][..=n]);
        }
        2 => {
            fmt(o, 0x9a9f28, reasons[0].as_ptr() as usize, reasons[1].as_ptr() as usize); // "<1> and <2>"
        }
        _ => {}
    }
}

/// The template and argument order of the body of a rejected bid (slot 7 = 2): by the part exchange flag (slot 6),
/// the kind (slot 8, low word), the loan (slot 9 = 1, plain bids only), the cash (slot 10 ≠ 0) and "the"/"a" (slot 12
/// ≠ 0). Kinds: 0 plain, 5 no squad space, 0x23 no more staff allowed, 6 the delay refused (no seller: the player's
/// template), 0xa dismissed as unacceptable, others rejected with the reasons.
pub(crate) fn offer_rejected_template(exchange: bool, kind: u16, loan: bool, cash: bool, the: bool, seller: bool) -> (usize, RejectedArgs) {
    use RejectedArgs::*;
    let pick = |a: usize, b: usize| if the { a } else { b };
    if !exchange {
        match kind {
            0 if loan => (pick(0xa94148, 0xa940bc), Std),
            0 if cash => (pick(0xa9401c, 0xa93f7c), Money),
            0 => (pick(0xa93ef0, 0xa93e68), Std),
            5 if cash => (0xa93d70, CancelledMoney),
            5 => (0xa93c8c, Cancelled),
            0x23 if cash => (0xa93bb0, CancelledMoney),
            0x23 => (0xa93aec, Cancelled),
            6 if seller => (0xa93a20, Delay),
            6 => (0xa9398c, OneClubNameFirst),
            0xa if cash => (pick(0xa938d0, 0xa93818), Money),
            0xa => (pick(0xa93774, 0xa936d0), Std),
            _ if cash => (pick(0xa9360c, 0xa93548), MoneyReasons),
            _ => (pick(0xa93498, 0xa933ec), StdReasons),
        }
    } else {
        match kind {
            0 if cash => (pick(0xa9333c, 0xa93290), Money),
            0 => (pick(0xa931f8, 0xa93160), Std),
            5 if cash => (0xa93060, Money),
            5 => (0xa92f78, Std),
            0x23 if cash => (0xa92e98, Money),
            0x23 => (0xa92dd0, Std),
            6 => (0xa92cf8, Std),
            0xa if cash => (pick(0xa92c30, 0xa92b68), Money),
            0xa => (pick(0xa92ab8, 0xa92a08), Std),
            _ if cash => (pick(0xa92934, 0xa92864), MoneyReasons),
            _ => (pick(0xa927a8, 0xa926ec), StdReasons),
        }
    }
}

/// The template and argument order of the body of a withdrawn bid (slot 7 ≠ 2), by the part exchange flag (slot 6),
/// the kind (slot 8, low word) and the seller (slot 4 ≠ −1); `None` for a kind without a text.
pub(crate) fn offer_withdrawn_template(exchange: bool, kind: u16, seller: bool) -> Option<(usize, RejectedArgs)> {
    use RejectedArgs::*;
    Some(if exchange {
        match kind {
            0 => (0xa9211c, Withdrawn),
            3 => (0xa92060, Withdrawn), // the fee cannot be afforded
            4 => (0xa91f7c, Withdrawn), // no squad space
            0x22 => (0xa91eb4, Withdrawn), // no more staff allowed
            6 => (0xa92cf8, Swapped),
            2 => (0xa91e20, Withdrawn),
            _ => return None,
        }
    } else {
        match kind {
            0 if seller => (0xa92664, Withdrawn),
            0 => (0xa925fc, OneClub),
            0x16 => (0xa92540, Withdrawn), // no personal terms
            3 => (0xa92490, Withdrawn),
            4 if seller => (0xa923b8, Withdrawn),
            4 => (0xa92304, OneClub),
            0x22 if seller => (0xa9224c, Withdrawn),
            0x22 => (0xa921b4, OneClub),
            6 => (0xa93a20, DelaySwapped),
            2 => (0xa91e20, Withdrawn),
            _ => return None,
        }
    })
}

/// The nationality adjective of a club's nation (`exe::nation_get_nationality_adjective`, 100 bytes, form 8), as the
/// work permit news texts write it.
pub(crate) unsafe fn club_nationality_adjective(club: Club, out: &mut [u8; 0x64]) {
    exe::nation_get_nationality_adjective((club.nation().addr() as u32) as usize, out.as_mut_ptr() as usize, 0x64, 8);
}

/// The names of up to three exchange players of a news item, read from the slots after `first` (four slots each: id
/// and the three name ids), and the list text the transfer news templates take.
pub(crate) struct NewsPlayerList {
    /// How many players the news item names (its count slot; only the first three are read).
    pub(crate) count: i8,
    pub(crate) ids: [u32; 3],
    pub(crate) first_names: [u32; 3],
    pub(crate) second_names: [u32; 3],
    pub(crate) common_names: [u32; 3],
    pub(crate) names: [[u8; 0x12c]; 3],
    /// "A", "A and B", "A, B and C" or "<number> players" (0x190 bytes, empty without players).
    pub(crate) text: [u8; 0x190],
}

impl NewsPlayerList {
    /// Reads the players from the news item: `count` players from slot `first` on (mode 1 names) and the list text
    /// (one name copied, the two- and three-name templates 0xa91c40 and 0xa91bc0, or the number in words
    /// (`exe::utils_number_to_words`) in 0xa91ba0 for more than three).
    pub(crate) unsafe fn read(news: usize, first: u32, count: i8) -> NewsPlayerList {
        let mut l = NewsPlayerList {
            count,
            ids: [0; 3],
            first_names: [0; 3],
            second_names: [0; 3],
            common_names: [0; 3],
            names: [[0; 0x12c]; 3],
            text: [0; 0x190],
        };
        l.text[0] = read_u8(0xad9c64); // the original starts the list text with the empty string's byte
        if count <= 0 {
            // a negative count (over 127 players in the signed byte) leaves at once in the original too (signed
            // compare); `min(count, 3) as usize` would otherwise run away
            return l;
        }
        let mut slot = first;
        for k in 0..core::cmp::min(count, 3) as usize {
            l.ids[k] = exe::newsitem_get_slot(news, slot);
            l.first_names[k] = exe::newsitem_get_slot(news, slot + 1);
            l.second_names[k] = exe::newsitem_get_slot(news, slot + 2);
            l.common_names[k] = exe::newsitem_get_slot(news, slot + 3);
            slot += 4;
            news_text_person_name(l.first_names[k], l.second_names[k], l.common_names[k], &mut l.names[k], 1, l.ids[k]);
        }
        let fmt = news_text_format();
        let text = l.text.as_mut_ptr() as usize;
        let name = |k: usize| l.names[k].as_ptr() as usize;
        match count {
            1 => {
                let n = l.names[0].iter().position(|&b| b == 0).unwrap_or(0x12b);
                l.text[..=n].copy_from_slice(&l.names[0][..=n]);
            }
            2 => {
                fmt(text, 0xa91c40, name(0), name(1)); // "<name 1> and <name 2>"
            }
            3 => {
                fmt(text, 0xa91bc0, name(0), name(1), name(2)); // "<name 1>, <name 2> and <name 3>"
            }
            _ => {
                let mut words = [0u8; 0x34];
                exe::utils_number_to_words(count as i32, words.as_mut_ptr(), 0x32, 1);
                fmt(text, 0xa91ba0, words.as_ptr() as usize); // "<number> players"
            }
        }
        l
    }

    /// Links each named player (one to three of them) to his record when the item's names still match him.
    pub(crate) unsafe fn link(&self, out: usize) {
        if self.count > 0 && self.count <= 3 {
            for k in 0..self.count as usize {
                news_text_link_person(out, &self.names[k], self.ids[k], self.first_names[k], self.second_names[k], self.common_names[k], 0x7d7);
            }
        }
    }
}

/// The text templates of the offer rejected / withdrawn news, by the meaning of their arguments: the two clubs in
/// slot order (`Std`), with the bid's cash after the first club (`Money`), with the reasons at the end (`StdReasons`,
/// `MoneyReasons`), the cancelled ones with the player before the second club (`Cancelled`, `CancelledMoney`), the
/// two clubs swapped with their genders kept (`Swapped`, the original's order), the clubs and genders swapped together
/// (`Withdrawn`), the delay template (`Delay`, `DelaySwapped`) and the single-club ones (`OneClub`, `OneClubNameFirst`).
#[derive(Clone, Copy)]
pub(crate) enum RejectedArgs {
    Std,
    Money,
    StdReasons,
    MoneyReasons,
    Cancelled,
    CancelledMoney,
    Swapped,
    Withdrawn,
    Delay,
    DelaySwapped,
    OneClub,
    OneClubNameFirst,
}

/// Writes the transfer manager to transfer.dat in the saved game.
///
/// `TRANSFER_MANAGER::save_to_disk(save)`: opens transfer.dat (`exe::zopen` with 1, 0x16, 4; failing, the "Save Game
/// Error" box of line 0x346 and nothing else) and writes `transfer_write_file`: the offer array's capacity (first
/// trimmed to the last used place + 1), the count of live offers (recounted and stored), each offer
/// (`TRANSFER_OFFER::save_to_disk`), the same for the negotiations (the capacity trimmed, the count as kept), the 150
/// day schedule lists (count in 2 bytes and the 4-byte slots, unchecked), the day cursor, the current date and slice,
/// the shortlists (`SHORTLIST_MANAGER::save_to_disk`), the next serial, the past transfers (0x25 bytes each), the
/// future transfers (12), the per-person records (8 × the staff count), the monthly instalments (a list of 13-byte
/// records), the sell-on percentages, the first team and the international appearance money (13 each), the clubs'
/// season loans (16 × the club count), the free transfer queue (a list of 9-byte records), the work permits (14) and
/// the loan negotiations (a list of 0x50-byte records; count 0 without the list). The first failed write shows the box
/// with its line and closes the file (`exe::zclose`); otherwise the file is closed at the end.
/// Original: `TRANSFER_MANAGER::save_to_disk` (0x8bd4b0, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_manager_save_to_disk(this: usize, save: usize) {
    let mut z = exe::zopen(save, TRANSFER_DAT, 1, 0x16, 4);
    if z == 0 {
        transfer_save_error_box(0x346, 0xa8e904); // "unable to open save game"
        return;
    }
    if let Some((line, text)) = transfer_write_file(this, z) {
        transfer_save_error_box(line, text);
    }
    exe::zclose(&mut z);
}

/// Comparer for `transfer_manager_save_to_disk`: the original only (it writes the item to the saved game). The proof
/// is the saved game written with and without the routine.
pub(crate) unsafe extern "thiscall" fn compare_transfer_manager_save_to_disk(this: usize, save: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_TRANSFER_MANAGER_SAVE_TO_DISK)(this, save) // simplification: original only
}

/// Destroys the transfer manager with the game.
///
/// `TRANSFER_MANAGER::~TRANSFER_MANAGER()`: the offers and the negotiations (each `exe::drop_transfer_offer` and
/// `exe::crt_operator_delete`) and their arrays (`exe::crt_free`); the past transfers; the shortlist manager
/// (`SHORTLIST_MANAGER::~SHORTLIST_MANAGER` and delete); the per-person records, the clubs' season loans, the three
/// money arrays and the future transfers; the 28 transfer rules (`TRANSFER_RULE::~TRANSFER_RULE` and delete); the
/// transfer windows and the work permits; the loan negotiations list (`exe::drop_llist` and delete); then the free
/// transfer queue and the instalments lists and the 150 schedule lists (`exe::crt_vector_destructor_iterator` with
/// `LLIST::~LLIST`).
/// Original: `TRANSFER_MANAGER::~TRANSFER_MANAGER` (0x8bbe20, transfer_manager.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn transfer_manager_destructor(this: usize) {
    use transfer_manager_fields as f;
    let drop_object = |p: usize, destructor: usize| {
        if p != 0 {
            let d: unsafe extern "thiscall" fn(usize) = core::mem::transmute(destructor);
            d(p);
            exe::crt_operator_delete(p);
        }
    };
    let free = |field: usize| {
        let p = read_usize(this + field);
        if p != 0 {
            exe::crt_free(p);
        }
    };
    for (array, capacity) in [(0, f::OFFER_CAPACITY), (f::NEGOTIATIONS, f::NEGOTIATION_CAPACITY)] {
        if read_usize(this + array) == 0 {
            continue;
        }
        for k in 0..read_i32(this + capacity).max(0) as usize {
            drop_object(read_usize(read_usize(this + array) + k * 4), FN_TRANSFER_OFFER_DESTRUCTOR_TRANSFER_OFFER);
        }
        exe::crt_free(read_usize(this + array));
    }
    free(f::PAST_TRANSFERS);
    drop_object(read_usize(this + f::SHORTLIST_MANAGER), FN_SHORTLIST_MANAGER_DESTRUCTOR);
    for field in [f::PERSON_FLAGS, f::SEASON_LOAN_COUNTS, f::NEXT_SALE_PERCENTAGES, f::APPEARANCE_MONEY, f::INTERNATIONAL_APPEARANCE_MONEY, f::FUTURE_TRANSFERS] {
        free(field);
    }
    for k in 0..0x1c {
        drop_object(read_usize(this + f::TRANSFER_RULES + k * 4), FN_TRANSFER_RULE_DESTRUCTOR); // rxs1_11: the 28 rules
    }
    free(f::TRANSFER_WINDOWS);
    free(f::WORK_PERMITS);
    drop_object(read_usize(this + f::LOAN_NEGOTIATIONS), FN_LLIST_DESTRUCTOR_LLIST);
    exe::drop_llist(this + f::FREE_TRANSFER_QUEUE);
    exe::drop_llist(this + f::INSTALMENTS);
    covered!("rxs1_11 transfer manager destroyed");
    exe::crt_vector_destructor_iterator(this + SCHEDULE_BUCKETS, 0xe, 0x96, FN_LLIST_DESTRUCTOR_LLIST);
}

/// Comparer for `transfer_manager_destructor`: the original only (it frees).
pub(crate) unsafe extern "thiscall" fn compare_transfer_manager_destructor(this: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_TRANSFER_MANAGER_DESTRUCTOR)(this) // simplification: original only
}

/// Loads the transfer manager from transfer.dat in the saved game.
///
/// `TRANSFER_MANAGER::load_from_disk(save)`: with no save, 0. Opens transfer.dat (`exe::zopen` with 0, 0x16, 4;
/// failing, the "Load Game Error" box of line 0x163 and 0) and reads `transfer_read_file`, in the order the save writes
/// it: the offers (capacity, count, the pointer array by calloc and each `TRANSFER_OFFER` loaded into its slot) and
/// the negotiations (each into the slot its offer names); the 150 day schedule lists (a word count and the 4-byte
/// slots, the slot reads unchecked); the day cursor, the current date and slice; a new `Shortlist_Manager` built from
/// the same stream; the next serial; the past transfers (0x25 bytes each) and the future transfers (12), the capacity
/// read and copied to the count and the array allocated by malloc; the per-person records (8 × the staff count) into
/// the array already there; the monthly instalments (a list of 13-byte records); the sell-on percentages, the first
/// team and the international appearance money (13 each); the clubs' season loans (16 × the club count); the free
/// transfer queue (9-byte records; 5 bytes and compensation -1 below data version 0x3e003); the work permits (14);
/// and the loan negotiations (a new list when the count is not 0, of 0x50-byte records). Then the file is closed and
/// the load returns 1.
///
/// A failed step shows its box ("Load Game Error" with "The save game is corrupted...", or "Memory Allocation Error"
/// for a failed malloc or calloc), closes the file and returns 0; a failed read of the next serial shows the plain
/// "Error" box instead. Defects of the original: a failed `new` of an offer or a negotiation shows the memory box and
/// skips the rest of those records, but the load goes on and can return 1; the failed reads of the club season loans,
/// the free transfer count or a free transfer record show the box and close the file but return 1, leaving the work
/// permits and the loan negotiations unread; the schedule slot reads and the old 5-byte free transfer reads are not
/// checked. The copy does the same.
/// Original: `TRANSFER_MANAGER::load_from_disk` (0x8bc020, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_manager_load_from_disk(this: usize, save: usize) -> u32 {
    use TransferLoadFailure::*;
    if save == 0 {
        return 0;
    }
    let mut z = exe::zopen(save, TRANSFER_DAT, 0, 0x16, 4);
    if z == 0 {
        award_load_error_box(TRANSFER_MANAGER_CPP, 0x163, 0xa8e094, LOAD_ERROR); // "unable to open save game"
        return 0;
    }
    let loaded = match transfer_read_file(this, z) {
        Ok(()) => 1,
        Err(Corrupted(line, text)) => {
            award_load_error_box(TRANSFER_MANAGER_CPP, line, text, LOAD_ERROR);
            0
        }
        Err(Memory(line, text)) => {
            award_load_error_box(TRANSFER_MANAGER_CPP, line, text, MEMORY_ERROR);
            0
        }
        Err(Plain(line)) => {
            tel26_error_box(TRANSFER_MANAGER_CPP, line);
            0
        }
        Err(CorruptedButLoaded(line, text)) => {
            award_load_error_box(TRANSFER_MANAGER_CPP, line, text, LOAD_ERROR);
            1
        }
    };
    exe::zclose(&mut z);
    loaded
}

/// Comparer for `transfer_manager_load_from_disk`: the original only (it allocates and reads the stream). The proof is
/// the load of the saved game with and without the routine.
pub(crate) unsafe extern "thiscall" fn compare_transfer_manager_load_from_disk(this: usize, save: usize) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u32>(IDX_TRANSFER_MANAGER_LOAD_FROM_DISK)(this, save)
}

/// The "Save Game Error" box of transfer_manager.cpp: the line and its text (title 0x9af90c, body 0x9af828).
pub(crate) unsafe fn transfer_save_error_box(line: u32, text: usize) {
    award_load_error_box(TRANSFER_MANAGER_CPP, line, text, (0x9af90c, 0x9af828));
}

/// The contents of transfer.dat in the order `TRANSFER_MANAGER::load_from_disk` reads them; the first failed write gives
/// its line and text.
pub(crate) unsafe fn transfer_write_file(this: usize, z: usize) -> Option<(u32, usize)> {
    use transfer_manager_fields as f;
    let save_offer: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_TRANSFER_OFFER_SAVE_TO_DISK);
    covered!("rxs1_11 transfer manager saved");
    let n = transfer_trim_capacity(this, 0, f::OFFER_CAPACITY);
    if !transfer_write(this + f::OFFER_CAPACITY, 4, 1, z) {
        return Some((0x35a, 0xa8e8c0)); // "cannot write transfer_offers_sz"
    }
    let offers = read_usize(this);
    let live = (0..n.max(0) as usize).filter(|&k| read_usize(offers + k * 4) != 0).count();
    write_u32(this + f::OFFER_COUNT, live as u32);
    if !transfer_write(this + f::OFFER_COUNT, 4, 1, z) {
        return Some((0x36a, 0xa8e878)); // "cannot write number_transfer_offers"
    }
    for k in 0..read_i32(this + f::OFFER_CAPACITY).max(0) as usize {
        let o = read_usize(read_usize(this) + k * 4);
        if o != 0 {
            save_offer(o, z);
        }
    }
    transfer_trim_capacity(this, f::NEGOTIATIONS, f::NEGOTIATION_CAPACITY);
    if !transfer_write(this + f::NEGOTIATION_CAPACITY, 4, 1, z) {
        return Some((0x38a, 0xa8e82c)); // "cannot write transfer_negotiations_sz"
    }
    if !transfer_write(this + f::NEGOTIATION_COUNT, 4, 1, z) {
        return Some((0x392, 0xa8e7dc)); // "cannot write number_transfer_negotiations"
    }
    for k in 0..read_i32(this + f::NEGOTIATION_CAPACITY).max(0) as usize {
        let o = read_usize(read_usize(this + f::NEGOTIATIONS) + k * 4);
        if o != 0 {
            save_offer(o, z);
        }
    }
    for bucket in 0..0x96 {
        if let Some(error) = transfer_write_list(this + SCHEDULE_BUCKETS + bucket * 0xe, 4, z, (0x3b3, 0xa8e750), None) {
            return Some(error); // "unable to save list count"
        }
    }
    if !transfer_write(this + f::DAY_CURSOR, 1, 1, z) {
        return Some((0x3c4, 0xa8e790)); // "unable to save current decision index"
    }
    if !transfer_write(this + f::CURRENT_DATE, 8, 1, z) {
        return Some((0x3cc, 0xa8e710)); // "unable to save current day"
    }
    if !transfer_write(this + f::CURRENT_SLICE, 1, 1, z) {
        return Some((0x3d4, 0xa8e6d0)); // "unable to save current tod"
    }
    let save_shortlists: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(FN_SHORTLIST_MANAGER_SAVE_TO_DISK);
    save_shortlists(read_usize(this + f::SHORTLIST_MANAGER), z);
    if !transfer_write(this + f::NEXT_SERIAL, 4, 1, z) {
        return Some((0x3df, 0xa8e688)); // "unable to save current transfer id"
    }
    // the counted arrays: (count, array, record size, count error, array error)
    let arrays: [(usize, usize, u32, (u32, usize), (u32, usize)); 2] = [
        (f::PAST_TRANSFER_COUNT, f::PAST_TRANSFERS, 0x25, (0x3e7, 0xa8e63c), (0x3f0, 0xa8e5f8)), // rxs1_11: past transfers
        (f::FUTURE_TRANSFER_COUNT, f::FUTURE_TRANSFERS, 0xc, (0x3f8, 0xa8e5a8), (0x401, 0xa8e564)),
    ];
    for (count, array, size, count_error, array_error) in arrays {
        if !transfer_write(this + count, 4, 1, z) {
            return Some(count_error);
        }
        if !transfer_write(read_usize(this + array), size, read_u32(this + count), z) {
            return Some(array_error);
        }
    }
    if !transfer_write(read_usize(this + f::PERSON_FLAGS), 8, read_u32(G_STAFF_COUNT), z) {
        return Some((0x409, 0xa8e524)); // "unable to save staff info"
    }
    if let Some(error) = transfer_write_list(this + f::INSTALMENTS, 0xd, z, (0x412, 0xa8e4d0), Some((0x41f, 0xa8e434))) {
        return Some(error); // the monthly instalments
    }
    let money: [(usize, usize, (u32, usize), (u32, usize)); 3] = [
        (f::NEXT_SALE_PERCENTAGE_COUNT, f::NEXT_SALE_PERCENTAGES, (0x428, 0xa8e47c), (0x431, 0xa8e3ec)),
        (f::APPEARANCE_MONEY_COUNT, f::APPEARANCE_MONEY, (0x439, 0xa8e3a0), (0x442, 0xa8e35c)),
        (f::INTERNATIONAL_APPEARANCE_MONEY_COUNT, f::INTERNATIONAL_APPEARANCE_MONEY, (0x44a, 0xa8e308), (0x453, 0xa8e2bc)),
    ];
    for (count, array, count_error, array_error) in money {
        if !transfer_write(this + count, 4, 1, z) {
            return Some(count_error);
        }
        if !transfer_write(read_usize(this + array), 0xd, read_u32(this + count), z) {
            return Some(array_error);
        }
    }
    if !transfer_write(read_usize(this + f::SEASON_LOAN_COUNTS), 0x10, read_u32(G_CLUB_COUNT), z) {
        return Some((0x45b, 0xa8e278)); // "unable to write club info list"
    }
    if let Some(error) = transfer_write_list(this + f::FREE_TRANSFER_QUEUE, 9, z, (0x464, 0xa8e230), Some((0x470, 0xa8e198))) {
        return Some(error); // the free transfers
    }
    if !transfer_write(this + f::WORK_PERMIT_COUNT, 4, 1, z) {
        return Some((0x479, 0xa8e1e4)); // "unable to save number of work permits"
    }
    if !transfer_write(read_usize(this + f::WORK_PERMITS), 0xe, read_u32(this + f::WORK_PERMIT_COUNT), z) {
        return Some((0x482, 0xa8e158)); // "unable to save work permits"
    }
    let loans = read_usize(this + f::LOAN_NEGOTIATIONS);
    if loans == 0 {
        let none = 0u32;
        if !transfer_write(&none as *const u32 as usize, 2, 1, z) {
            return Some((0x48b, 0xa8e120)); // "unable to save count"
        }
        return None;
    }
    covered!("rxs1_11 loan negotiations saved");
    transfer_write_list(loans, 0x50, z, (0x48b, 0xa8e120), Some((0x49a, 0xa8e0e4))) // rxs1_11: the loan negotiations
}

/// The contents of transfer.dat in the order `TRANSFER_MANAGER::save_to_disk` writes them (`transfer_write_file`,
/// rxs1_11); the first failed step gives its box.
pub(crate) unsafe fn transfer_read_file(this: usize, z: usize) -> Result<(), TransferLoadFailure> {
    use transfer_manager_fields as f;
    use TransferLoadFailure::*;
    covered!("rxg_1 transfer manager loaded");
    transfer_read_offers(this, z, false)?;
    transfer_read_offers(this, z, true)?;
    // the 150 schedule lists (50 days × 3 slices): a word count and the 4-byte slots, the slot reads unchecked
    let mut count = 0i16;
    let mut slot = 0u32; // one local for all, as the original's (a failed read appends the last value again)
    for bucket in 0..0x96 {
        if !transfer_read(&mut count as *mut i16 as usize, 2, 1, z) {
            return Err(Corrupted(0x1d5, 0xa8dda8)); // "unable to load list count"
        }
        for _ in 0..count as i32 {
            exe::zread(&mut slot as *mut u32 as usize, 4, 1, z);
            exe::llist_add_tail(this + SCHEDULE_BUCKETS + bucket * 0xe, &mut slot as *mut u32 as usize, 4);
        }
    }
    if !transfer_read(this + f::DAY_CURSOR, 1, 1, z) {
        return Err(Corrupted(0x1e9, 0xa8dde8)); // "unable to read current decision index"
    }
    if !transfer_read(this + f::CURRENT_DATE, 8, 1, z) {
        return Err(Corrupted(0x1f1, 0xa8dd68)); // "unable to read current day"
    }
    if !transfer_read(this + f::CURRENT_SLICE, 1, 1, z) {
        return Err(Corrupted(0x1f9, 0xa8dd28)); // "unable to read current tod"
    }
    let memory = exe::crt_operator_new(0xe0);
    let shortlists = if memory == 0 {
        0
    } else {
        let construct: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_SHORTLIST_MANAGER_CONSTRUCTOR);
        construct(memory, z) // the loading constructor reads the shortlists from the same stream
    };
    write_usize(this + f::SHORTLIST_MANAGER, shortlists);
    if shortlists == 0 {
        return Err(Corrupted(0x202, 0xa8dce0)); // "cannot create shortlist manager"
    }
    if !transfer_read(this + f::NEXT_SERIAL, 4, 1, z) {
        return Err(Plain(0x20a));
    }
    // (capacity, count, array, record size): the capacities are read and copied to the counts
    transfer_read_array(this, z, (0x866, f::PAST_TRANSFER_COUNT, f::PAST_TRANSFERS, 0x25), [(0x212, 0xa8dc90), (0x21e, 0xa8dc48), (0x227, 0xa8dc04)])?; // 0x866: past transfer capacity
    transfer_read_array(this, z, (0x924, f::FUTURE_TRANSFER_COUNT, f::FUTURE_TRANSFERS, 0xc), [(0x230, 0xa8dbb4), (0x23c, 0xa8db6c), (0x245, 0xa8db24)])?; // 0x924: future transfer capacity
    let staff = read_u32(G_STAFF_COUNT);
    if exe::zread(read_usize(this + f::PERSON_FLAGS), 8, staff, z) != read_u32(G_STAFF_COUNT) {
        return Err(Corrupted(0x24e, 0xa8dae4)); // "unable to read staff info"
    }
    let mut instalment = [0u8; 0xd];
    transfer_read_list(this + f::INSTALMENTS, z, &mut count, instalment.as_mut_ptr() as usize, 0xd, Corrupted(0x256, 0xa8da94), Corrupted(0x261, 0xa8d9f8))?;
    transfer_read_array(this, z, (0x884, f::NEXT_SALE_PERCENTAGE_COUNT, f::NEXT_SALE_PERCENTAGES, 0xd), [(0x26d, 0xa8da40), (0x27a, 0xa8d9ac), (0x283, 0xa8d960)])?; // 0x884: capacity
    transfer_read_array(this, z, (0x890, f::APPEARANCE_MONEY_COUNT, f::APPEARANCE_MONEY, 0xd), [(0x28c, 0xa8d910), (0x299, 0xa8d8c8), (0x2a2, 0xa8d884)])?; // 0x890: capacity
    transfer_read_array(this, z, (0x89c, f::INTERNATIONAL_APPEARANCE_MONEY_COUNT, f::INTERNATIONAL_APPEARANCE_MONEY, 0xd), [(0x2ab, 0xa8d830), (0x2b8, 0xa8d7e0), (0x2c1, 0xa8d794)])?; // 0x89c: capacity
    let clubs = read_u32(G_CLUB_COUNT);
    if exe::zread(read_usize(this + f::SEASON_LOAN_COUNTS), 0x10, clubs, z) != read_u32(G_CLUB_COUNT) {
        return Err(CorruptedButLoaded(0x2ca, 0xa8d750)); // "unable to read club info list"
    }
    transfer_read_free_transfers(this, z, &mut count)?;
    transfer_read_array(this, z, (0x942, f::WORK_PERMIT_COUNT, f::WORK_PERMITS, 0xe), [(0x2f2, 0xa8d6b8), (0x2ff, 0xa8d620), (0x308, 0xa8d5dc)])?; // 0x942: work permit capacity
    if !transfer_read(&mut count as *mut i16 as usize, 2, 1, z) {
        return Err(Corrupted(0x311, 0xa8d588)); // "unable to read negotiated_loan_contracts count"
    }
    if count != 0 {
        covered!("rxg_1 loan negotiations loaded");
        let memory = exe::crt_operator_new(0xe);
        write_usize(this + f::LOAN_NEGOTIATIONS, if memory == 0 { 0 } else { exe::new_llist(memory) });
    }
    // the 0x50-byte records go through the original's local STAFF_CONTRACT (constructed once at the start and
    // overwritten whole by each read: the copy reads into plain bytes)
    let mut contract = [0u8; 0x50];
    for _ in 0..count as i32 {
        if !transfer_read(contract.as_mut_ptr() as usize, 0x50, 1, z) {
            return Err(Corrupted(0x320, 0xa8d548)); // "unable to read contract"
        }
        exe::llist_add_tail(read_usize(this + f::LOAN_NEGOTIATIONS), contract.as_mut_ptr() as usize, 0x50);
    }
    Ok(())
}

/// Writes `n` records of `size` bytes from `data` to the open file `z`; true when all went.
pub(crate) unsafe fn transfer_write(data: usize, size: u32, n: u32, z: usize) -> bool {
    exe::zwrite(data, size, n, z) == n
}

/// Writes the count of an inline list (its word, in 2 bytes) and then each of its nodes' data (`size` bytes, walked from
/// the head); unchecked node writes when `node_error` is `None`.
pub(crate) unsafe fn transfer_write_list(list: usize, size: u32, z: usize, count_error: (u32, usize), node_error: Option<(u32, usize)>) -> Option<(u32, usize)> {
    let count = read_u16(list + llist::COUNT) as u32; // the original's dword holds the word with garbage above; 2 bytes go
    if !transfer_write(&count as *const u32 as usize, 2, 1, z) {
        return Some(count_error);
    }
    write_usize(list + llist::CURSOR, read_usize(list + llist::HEAD));
    let mut e = exe::llist_get_next(list);
    while e != 0 {
        let ok = transfer_write(e, size, 1, z);
        if let (false, Some(error)) = (ok, node_error) {
            return Some(error);
        }
        e = exe::llist_get_next(list);
    }
    None
}

/// Trims an array's capacity to its last used place + 1 (the field `capacity` of the manager; unchanged when no place
/// is used) and returns it.
pub(crate) unsafe fn transfer_trim_capacity(this: usize, array: usize, capacity: usize) -> i32 {
    let places = read_usize(this + array);
    let mut k = read_i32(this + capacity) - 1;
    while k >= 0 {
        if read_usize(places + k as usize * 4) != 0 {
            write_i32(this + capacity, k + 1);
            break;
        }
        k -= 1;
    }
    read_i32(this + capacity)
}

/// Reads one dword field of the manager; false when it did not come.
pub(crate) unsafe fn transfer_read(data: usize, size: u32, n: u32, z: usize) -> bool {
    exe::zread(data, size, n, z) == n
}

/// Reads a capacity field (`capacity`), copies it to the count field (`count`) and, when not 0, allocates the array
/// (`array`, `size` bytes a record, `exe::crt_malloc`) and reads it whole.
pub(crate) unsafe fn transfer_read_array(this: usize, z: usize, (capacity, count, array, size): (usize, usize, usize, u32), errors: [(u32, usize); 3]) -> Result<(), TransferLoadFailure> {
    use TransferLoadFailure::*;
    if !transfer_read(this + capacity, 4, 1, z) {
        return Err(Corrupted(errors[0].0, errors[0].1));
    }
    let n = read_u32(this + capacity);
    write_u32(this + count, n);
    if n == 0 {
        return Ok(());
    }
    let p = exe::crt_malloc(n.wrapping_mul(size));
    write_usize(this + array, p);
    if p == 0 {
        return Err(Memory(errors[1].0, errors[1].1));
    }
    if exe::zread(p, size, read_u32(this + count), z) != read_u32(this + count) {
        return Err(Corrupted(errors[2].0, errors[2].1));
    }
    Ok(())
}

/// Reads the offers or the negotiations: the capacity and the count, the pointer array (`exe::crt_calloc`) and each
/// record (a new `TRANSFER_OFFER` loaded with `TRANSFER_OFFER::load`). An offer goes to its own slot; a negotiation to
/// the slot its offer names (`offer::NEGOTIATION_INDEX`). A failed `new` shows the memory box and stops the records,
/// but the load goes on.
pub(crate) unsafe fn transfer_read_offers(this: usize, z: usize, negotiations: bool) -> Result<(), TransferLoadFailure> {
    use transfer_manager_fields as f;
    use TransferLoadFailure::*;
    let load: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(FN_TRANSFER_OFFER_LOAD);
    let (array, capacity, count) = if negotiations { (f::NEGOTIATIONS, f::NEGOTIATION_CAPACITY, f::NEGOTIATION_COUNT) } else { (0, f::OFFER_CAPACITY, f::OFFER_COUNT) };
    let lines: [(u32, usize); 4] = if negotiations {
        [(0x198, 0xa8df24), (0x1a0, 0xa8ded4), (0x1ac, 0xa8de88), (0x1b9, 0xa8de34)]
    } else {
        [(0x16a, 0xa8e050), (0x172, 0xa8e008), (0x17e, 0xa8dfc4), (0x18b, 0xa8df70)]
    };
    if !transfer_read(this + capacity, 4, 1, z) {
        return Err(Corrupted(lines[0].0, lines[0].1)); // "cannot read transfer_offers_sz"
    }
    if !transfer_read(this + count, 4, 1, z) {
        return Err(Corrupted(lines[1].0, lines[1].1)); // "cannot read number_transfer_offers"
    }
    let n = read_u32(this + capacity);
    if n != 0 {
        let p = exe::crt_calloc(n, 4);
        write_usize(this + array, p);
        if p == 0 {
            return Err(Memory(lines[2].0, lines[2].1)); // "cannot malloc transfer offers"
        }
    }
    let mut k = 0;
    while k < read_i32(this + count) {
        let memory = exe::crt_operator_new(0x41);
        let o = Offer(if memory == 0 { 0 } else { exe::new_transfer_offer(memory) });
        if o.is_null() {
            award_load_error_box(TRANSFER_MANAGER_CPP, lines[3].0, lines[3].1, MEMORY_ERROR); // and the load goes on
            break;
        }
        let offers = read_usize(this);
        if negotiations {
            load(o.addr(), z, 0);
            let slot = Offer(read_usize(offers + (o.slot_index() as u32) as usize * 4));
            write_usize(read_usize(this + f::NEGOTIATIONS) + (slot.negotiation_index() as u32) as usize * 4, o.addr());
        } else {
            load(o.addr(), z, offers);
            write_usize(read_usize(this) + (o.slot_index() as u32) as usize * 4, o.addr()); // rxg_1: the offer's slot
        }
        k += 1;
    }
    Ok(())
}

/// Reads a word count into `count` and then that many `size`-byte records into `buffer`, each appended to `list`
/// (`exe::llist_add_tail`); a short record read gives `node_error`.
pub(crate) unsafe fn transfer_read_list(list: usize, z: usize, count: &mut i16, buffer: usize, size: u32, count_error: TransferLoadFailure, node_error: TransferLoadFailure) -> Result<(), TransferLoadFailure> {
    if !transfer_read(count as *mut i16 as usize, 2, 1, z) {
        return Err(count_error);
    }
    for _ in 0..*count as i32 {
        if !transfer_read(buffer, size, 1, z) {
            return Err(node_error);
        }
        exe::llist_add_tail(list, buffer, size);
    }
    Ok(())
}

/// The free transfer queue: a word count and the 9-byte records (person, reason, compensation). Saves of data version
/// below 0x3e003 (`game_data_version`) kept 5 bytes, read unchecked, and the compensation becomes -1.
pub(crate) unsafe fn transfer_read_free_transfers(this: usize, z: usize, count: &mut i16) -> Result<(), TransferLoadFailure> {
    use TransferLoadFailure::*;
    if !transfer_read(count as *mut i16 as usize, 2, 1, z) {
        return Err(CorruptedButLoaded(0x2d2, 0xa8d704)); // "unable to read free transfers count"
    }
    let mut record = [0u8; 9];
    let r = record.as_mut_ptr() as usize;
    for _ in 0..*count as i32 {
        if game_data_version() < 0x3e003 {
            exe::zread(r, 4, 1, z);
            exe::zread(r + 4, 1, 1, z);
            write_i32(r + 5, -1);
        } else if !transfer_read(r, 9, 1, z) {
            return Err(CorruptedButLoaded(0x2e6, 0xa8d664)); // "unable to read free transfer staff structure"
        }
        exe::llist_add_tail(this + transfer_manager_fields::FREE_TRANSFER_QUEUE, r, 9);
    }
    Ok(())
}

/// "E:\dev\CM3\cm3 00-01\cm3\code\transfer_manager.cpp" (the error boxes).
pub(crate) const TRANSFER_MANAGER_CPP: usize = 0xa8d514;

/// "transfer.dat", the transfer manager's file in the saved game.
pub(crate) const TRANSFER_DAT: usize = 0xa8e0d4;

/// `TRANSFER_OFFER::save_to_disk` (0x8e5b30, thiscall(offer, file) ret 4).
pub(crate) const FN_TRANSFER_OFFER_SAVE_TO_DISK: usize = 0x8e5b30;

/// `SHORTLIST_MANAGER::save_to_disk` (0x83b370, thiscall(manager, file) ret 4).
pub(crate) const FN_SHORTLIST_MANAGER_SAVE_TO_DISK: usize = 0x83b370;

/// `SHORTLIST_MANAGER::~SHORTLIST_MANAGER` (0x839d90, thiscall(manager)).
pub(crate) const FN_SHORTLIST_MANAGER_DESTRUCTOR: usize = 0x839d90;

/// `TRANSFER_RULE::~TRANSFER_RULE` (0x8e8540, thiscall(rule)), the 28 per-nation rule objects.
pub(crate) const FN_TRANSFER_RULE_DESTRUCTOR: usize = 0x8e8540;

/// `TRANSFER_OFFER::load` (0x8e5790, thiscall(offer, stream, offers) ret 8; sx21b_5).
pub(crate) const FN_TRANSFER_OFFER_LOAD: usize = 0x8e5790;

/// How a failed step of `transfer_read_file` ends: the box it shows and the value the load returns.
pub(crate) enum TransferLoadFailure {
    /// "Load Game Error" with "The save game is corrupted...": the load returns 0.
    Corrupted(u32, usize),
    /// "Memory Allocation Error": the load returns 0.
    Memory(u32, usize),
    /// The plain "Error" box (`tel26_error_box`, line only): the load returns 0.
    Plain(u32),
    /// "Load Game Error", but the load still returns 1 (the original's own exit, see the routine's header).
    CorruptedButLoaded(u32, usize),
}

/// Writes the headline or the body of the news that a club gets a percentage of a player's transfer fee by a
/// sell-on clause.
///
/// `write_sale_percentage_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 400 bytes; mode 1
/// in the body, 5 in the headline), the percentage in slot 4 (signed byte), the club of slot 5. The headline: "<club>
/// get <percentage>% of <name>'s transfer fee" (0xa9721c) and the links to the club (0x7d5) and the person (0x7d7).
/// The body: "<club> have been given <money> because of a <percentage>% sell-on clause for <name>'s transfer from
/// <club 2> to <club 3>." (0xa97290; the money of slot 7, `news_text_money`; club 2 of slot 6, club 3 of slot 9) and
/// the links to the three clubs and the person.
///
/// Defect of the original: the body passes the grammar markers as club 1, club 1, club 2, club 2, 0x64, club 3,
/// club 3, while the template asks club 1, club 1, the name's 0x64, club 2, club 2: the name's possessive takes club
/// 2's gender and club 2's second mark takes 0x64. The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_sale_percentage_news_text` (0x8db580, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_sale_percentage_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x190];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    let percentage = slot(4) as u8 as i8 as i32;
    let s5 = slot(5);
    let (c1, g1) = news_text_club(s5);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9721c, g1, g1, 0x64, c1, percentage, np); // "<club> get <n>% of <name>'s transfer fee"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s5);
    } else {
        let (s6, s9) = (slot(6), slot(9));
        let mut money = [0u8; 0x34];
        news_text_money(slot(7), &mut money);
        news_text_name_n(ids, &mut name, 1, person);
        let ((c2, g2), (c3, g3)) = (news_text_club(s6), news_text_club(s9));
        covered!("rxs1_1 sale percentage body");
        fmt(NEWS_TEXT_BUFFER, 0xa97290, g1, g1, g2, g2, 0x64, g3, g3, c1, money.as_ptr() as usize, percentage, np, c2, c3); // rxs1_1: sell-on clause
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s5);
        news_text_link_club(out, s6);
        news_text_link_club(out, s9);
    }
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_sale_percentage_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_sale_percentage_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SALE_PERCENTAGE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_sale_percentage_news_text(this, news, full, t), || format!("write_sale_percentage_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club paid another club money after a player's league or
/// international appearances.
///
/// `write_appearance_money_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 400 bytes; mode
/// 1 in the body, 5 in the headline), the money of slot 4 (`news_text_money`), the receiving club of slot 6. The
/// headline: "<club> receive <money> from <name>'s transfer deal" (0xa973b4) and the links to the club (0x7d5) and the
/// person (0x7d7). The body: "<payer> have paid <club> <money> as part of the <name>'s transfer deal." with the paying
/// club of slot 8 and, by the kind (slot 7 as a byte: 2 league games, otherwise international games) and the count
/// (slot 5: 1 "his first ... game", otherwise "<count> ... games"), the second sentence naming the payer again:
/// 0xa977b4 / 0xa97690 (league) or 0xa97564 / 0xa9742c (international); the links to the payer, the club and the
/// person.
/// Original: `TRANSFER_MANAGER::write_appearance_money_news_text` (0x8dba80, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_appearance_money_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x190];
    let np = name.as_ptr() as usize;
    let mut money = [0u8; 0x34];
    let mp = money.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    let (cash, s6) = (slot(4), slot(6));
    let (club, gc) = news_text_club(s6);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        news_text_money(cash, &mut money);
        fmt(NEWS_TEXT_BUFFER, 0xa973b4, gc, gc, 0x64, club, mp, np); // "<club> receive <money> from <name>'s transfer deal"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s6);
    } else {
        let (count, kind, s8) = (slot(5), slot(7) as u8, slot(8));
        news_text_name_n(ids, &mut name, 1, person);
        news_text_money(cash, &mut money);
        let (payer, gp) = news_text_club(s8);
        if count == 1 {
            let t = if kind == 2 { 0xa977b4 } else { 0xa97564 }; // "... his first league / international game ..."
            fmt(NEWS_TEXT_BUFFER, t, gp, gp, gc, gc, 0x64, gp, gp, payer, club, mp, np, payer);
        } else {
            covered!("rxs1_1 appearance money with a count");
            let t = if kind == 2 { 0xa97690 } else { 0xa9742c }; // "... <count> league / international games ..."
            fmt(NEWS_TEXT_BUFFER, t, gp, gp, gc, gc, 0x64, gp, gp, payer, club, mp, np, count, payer); // rxs1_1: appearance count
        }
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s8);
        news_text_link_club(out, s6);
    }
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_appearance_money_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_appearance_money_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_APPEARANCE_MONEY_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_appearance_money_news_text(this, news, full, t), || format!("write_appearance_money_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club would like to delay a player's transfer by a week, and
/// whether the delay was accepted.
///
/// `write_transfer_delay_request_news_text(news, full, out)`: the person of slot 2 (name from slots 3-5 into 300
/// bytes; mode 1 in the body, 5 in the headline). The headline: "<name> transfer delayed" (0xa98f64) and the person's
/// link (0x7d7). The body: clubs of slots 0 and 1; in an exchange deal (slot 6 = 0x11) the asking club is slot 0 and
/// the other slot 1, otherwise the reverse; "<asking club> would like to delay <name>'s transfer to/from <other> by a
/// week" with the reason of slot 10 (`transfer_delay_template`); a reason without a template sets the text buffer as
/// it was. With an answer (slot 7 ≠ 0), "<club> have accepted the delay." (slot 8 ≠ 0, 0xa98f98) or "<club> have
/// cancelled the transfer." (0xa96bb4) is appended, the club being slot 1 in an exchange deal and slot 0 otherwise.
/// Then the links to the person, the club of slot 1 and the club of slot 0.
///
/// Defect of the original: an exchange deal with a reason outside 0, 5 and 0x23 (and a plain deal outside 0, 3, 4 and
/// 0x22) writes no body and sets the text to whatever the shared text buffer held before. The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_transfer_delay_request_news_text` (0x8ddc70, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_transfer_delay_request_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(2), (slot(3), slot(4), slot(5)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa98f64, 0x64, np); // "<name> transfer delayed"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s0, s1) = (slot(0), slot(1));
    let exchange = slot(6) as u8 == 0x11;
    let answered = slot(7) as u8 != 0;
    let accepted = slot(8) as u8 != 0;
    let reason = slot(10) as u8;
    news_text_name_n(ids, &mut name, 1, person);
    let (asking, other) = if exchange { (s0, s1) } else { (s1, s0) };
    if let Some(t) = transfer_delay_template(exchange, reason) {
        let ((ca, ga), (co, go)) = (news_text_club(asking), news_text_club(other));
        covered!("rxs1_1 delay request body");
        fmt(NEWS_TEXT_BUFFER, t, ga, ga, 0x64, go, go, ca, np, co); // rxs1_1: the delay request
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if answered {
        let (c, g) = news_text_club(if exchange { s1 } else { s0 });
        let t = if accepted { 0xa98f98 } else { 0xa96bb4 }; // "<club> have accepted the delay." / "... cancelled the transfer."
        fmt(NEWS_TEXT_BUFFER, t, g, g, c);
        exe::text_append_string(out, NEWS_TEXT_BUFFER);
    }
    news_text_link_name_n(out, &name, person, ids);
    news_text_link_club(out, s1);
    news_text_link_club(out, s0);
}

/// Comparer for `write_transfer_delay_request_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_transfer_delay_request_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_TRANSFER_DELAY_REQUEST_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_transfer_delay_request_news_text(this, news, full, t), || format!("write_transfer_delay_request_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club removed, or no longer wants, a player in a part exchange
/// deal.
///
/// `write_exchange_player_removed_news_text(news, full, out)`: the exchange player of slot 6 (name from slots 7-9 into
/// 300 bytes; mode 1 in the body, 5 in the headline). The headline: "<name> removed from transfer deal" (0xa94fc0) and
/// his link (0x7d7). The body: the clubs of slots 0 and 1, the target of slot 2 (name from slots 3-5), the fees of
/// slots 10 and 11 and the reason of slot 12 (a word). When slot 11 is below slot 10, slot 10 is written as money
/// (100 bytes) and the template adds "The transfer fee will be adjusted to <money>.". Reason 0x16: "<club 0> have
/// removed <exchange player> from <club 1>'s part exchange deal for <target> as they cannot afford the player's
/// wages." (0xa997fc / 0xa9971c); otherwise "<club 0> have decided that they do not want <exchange player> in part
/// exchange for <club 1>'s <target>." (0xa99608 / 0xa99540). Then the links to the two clubs (0x7d5), the target and
/// the exchange player (0x7d7).
/// Original: `TRANSFER_MANAGER::write_exchange_player_removed_news_text` (0x8de320, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_exchange_player_removed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(6), (slot(7), slot(8), slot(9)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa94fc0, np); // "<name> removed from transfer deal"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s0, s1, target, target_ids) = (slot(0), slot(1), slot(2), (slot(3), slot(4), slot(5)));
    let (fee, old_fee, reason) = (slot(10) as i32, slot(11) as i32, slot(12) as u16);
    let mut target_name = [0u8; 0x12c];
    news_text_name_n(target_ids, &mut target_name, 1, target);
    news_text_name_n(ids, &mut name, 1, person);
    let mut money = [0u8; 0x64];
    let adjusted = old_fee < fee;
    if adjusted {
        news_text_money_100(fee as u32, &mut money);
    }
    let ((c0, g0), (c1, g1)) = (news_text_club(s0), news_text_club(s1));
    let tp = target_name.as_ptr() as usize;
    let t = match (reason == 0x16, adjusted) {
        (true, true) => 0xa997fc, // "... cannot afford the player's wages. ... adjusted to <money>."
        (true, false) => 0xa9971c,
        (false, true) => 0xa99608, // "... do not want <player> in part exchange ... adjusted to <money>."
        (false, false) => 0xa99540,
    };
    if adjusted {
        covered!("rxs1_2 exchange player removed with the fee adjusted");
        fmt(NEWS_TEXT_BUFFER, t, g0, g0, g1, g1, c0, np, c1, tp, money.as_ptr() as usize); // rxs1_2: exchange player removed
    } else {
        fmt(NEWS_TEXT_BUFFER, t, g0, g0, g1, g1, c0, np, c1, tp);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s0);
    news_text_link_club(out, s1);
    news_text_link_name_n(out, &target_name, target, target_ids);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_exchange_player_removed_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_exchange_player_removed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_EXCHANGE_PLAYER_REMOVED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_exchange_player_removed_news_text(this, news, full, t), || format!("write_exchange_player_removed_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a proposed transfer cannot proceed because of a nation's
/// transfer deadline.
///
/// `write_offer_on_hold_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 300 bytes; mode 1
/// in the body, 5 in the headline), the buying club of slot 4, the state in slot 10. With state 1 (not known yet) the
/// offer is looked up (`news_offer_at` with slot 11; slot 12 its serial): none gives 4; one with that serial keeps
/// state 1 in status 1 and takes its status otherwise; one for the same player (`.target_staff_id()`) and buyer
/// (`.buyer_club_id()`) gives 0, anything else 4; a new state is stored in slot 10 (`news_store_item_slot`). The
/// headline: "<name> transfer to <buyer> put on hold" (0xa9c180), the links to the person (0x7d7) and the buyer
/// (0x7d5). The body: the nationality adjective of the nation of slot 9 (100 bytes,
/// `exe::nation_get_nationality_adjective` with 10); with no selling club (slot 5 = −1) "<name>'s proposed transfer to
/// <buyer> cannot proceed at the current time due to the <adjective> transfer deadline." (0xa9c218), otherwise "...
/// from <seller> to <buyer> ..." (0xa9c2e0); then the links to the person, the buyer and the seller (when there is
/// one).
///
/// Defect of the original: in states 0 and 3 it formats "A new offer was made by <buyer>" (0xa9c1dc) into the text
/// buffer but never appends it, so the news never shows it. The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_offer_on_hold_news_text` (0x8e1370, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_on_hold_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    let s4 = slot(4);
    let mut state = slot(10) as u8;
    if state == 1 {
        let (index, serial) = (slot(11) as i32, slot(12));
        let o = news_offer_at(index);
        let found = if o.is_null() {
            Some(4)
        } else if o.serial() as u32 == serial {
            if o.status() == 1 { None } else { Some(o.status()) }
        } else if o.target_staff_id() as u32 == person && o.buyer_club_id() as u32 == s4 {
            Some(0)
        } else {
            Some(4)
        };
        if let Some(v) = found {
            state = v;
            news_store_item_slot(news, 10, v as i8 as i32 as u32, 0);
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (buyer, gb) = news_text_club(s4);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9c180, 0x64, gb, gb, np, buyer); // "<name> transfer to <buyer> put on hold"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        news_text_link_club(out, s4);
        return;
    }
    let (s5, s9) = (slot(5), slot(9));
    news_text_name_n(ids, &mut name, 1, person);
    let mut adjective = [0u8; 0x64];
    let ap = adjective.as_mut_ptr() as usize;
    exe::nation_get_nationality_adjective(nation_by_id(s9 as usize), ap, 0x64, 10);
    if s5 == u32::MAX {
        covered!("rxs1_2 offer on hold without a seller");
        fmt(NEWS_TEXT_BUFFER, 0xa9c218, 0x64, gb, gb, 0x64, 0x64, np, buyer, ap); // rxs1_2: on hold, no seller
    } else {
        let (seller, gs) = news_text_club(s5);
        fmt(NEWS_TEXT_BUFFER, 0xa9c2e0, 0x64, gs, gs, gb, gb, 0x64, 0x64, np, seller, buyer, ap);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if state == 0 || state == 3 {
        fmt(NEWS_TEXT_BUFFER, 0xa9c1dc, gb, gb, buyer); // "A new offer was made by <buyer>", never appended
    }
    news_text_link_name_n(out, &name, person, ids);
    news_text_link_club(out, s4);
    if s5 != u32::MAX {
        news_text_link_club(out, s5);
    }
}

/// Comparer for `write_offer_on_hold_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_on_hold_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_ON_HOLD_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_on_hold_news_text(this, news, full, t), || format!("write_offer_on_hold_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a club offered to loan a player until a date, and the parent
/// club's answer.
///
/// `write_loan_offer_news_text(news, full, out)`: the answer in slot 9; with none yet (0) the offer is looked up
/// (`news_offer_at` with slot 6; slot 7 its serial), and an offer with that serial and a status stores the status in
/// slot 9 (`news_store_item_slot`, the news item itself as the last argument). The person of slot 0 (name from slots
/// 1-3 into 300 bytes; mode 1 in the body, 5 in the headline), the bidding club of slot 4. The headline: "<bidder> loan
/// offer for <name>" (0xa9c3d4), the links to the bidder (0x7d5) and the person (0x7d7). The body: the parent club of
/// slot 5, the wage of slot 8 (a local `STAFF_CONTRACT` and `exe::staff_contract_format_wage_text` with 2, 2), the
/// date of slots 10 (day) and 11 (year) as a long date (200 bytes). When the parent club's `.manager()` is not the
/// current human manager (or there is none): "<bidder> have made an offer to loan <parent>'s <name> until <date>."
/// (0xa9c550), otherwise "<bidder> have made an offer to loan <name> until <date>." (0xa9c4c0). When the manager is the
/// human (by equality alone) and the wage is above 0: "They will take over this player's wages for that period."
/// (0xa9c484) when it equals slot 12, otherwise "They will pay <wage> towards the player's wages for that period."
/// (0xa9c42c), appended. The answer: 0xf or 8 "<parent> have accepted the offer." (0xa8f660), 2 "... rejected ..."
/// (0xa8f620), 1 "... decided to negotiate ..." (0xa8f6a0, the parent's long name and gender), appended when not empty;
/// any other empties the text buffer. Then the links to the bidder, the parent and the person.
/// Original: `TRANSFER_MANAGER::write_loan_offer_news_text` (0x8e19c0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_loan_offer_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut answer = slot(9) as u8;
    if answer == 0 {
        let (index, serial) = (slot(6) as i32, slot(7));
        let o = news_offer_at(index);
        if !o.is_null() && o.serial() as u32 == serial && o.status() != 0 {
            answer = o.status();
            news_store_item_slot(news, 9, answer as i8 as i32 as u32, news as u32);
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    let s4 = slot(4);
    let (bidder, gb) = news_text_club(s4);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9c3d4, gb, gb, bidder, np); // "<bidder> loan offer for <name>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s4);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s5, wage, day, year, s12) = (slot(5), slot(8) as i32, slot(10), slot(11), slot(12) as i32);
    let parent = club_at(s5 as i32 as isize);
    let human = scout_manager_current_human_manager();
    let manager = parent.manager().addr();
    news_text_name_n(ids, &mut name, 1, person);
    let mut contract = [0u32; 0x14]; // a local STAFF_CONTRACT (0x50 bytes)
    let cp = Contract(contract.as_mut_ptr() as usize);
    exe::new_staff_contract(cp);
    cp.set_wage((wage as u32) as i32); // the contract's wage (+0xc: 8e1b6f, after the push)
    let mut wage_text = [0u8; 0x64];
    exe::staff_contract_format_wage_text(cp, wage_text.as_mut_ptr() as usize, 2, 2);
    let mut date = [0u8; 8];
    exe::new_date(date.as_mut_ptr() as usize, day, year);
    let mut until = [0u8; 0xc8];
    let up = until.as_mut_ptr() as usize;
    exe::date_get_long_date_string(date.as_ptr() as usize, up, 0xc8, 0xff);
    if manager == 0 || manager != human {
        let gp = parent.short_gender_name() as i8 as i32;
        covered!("rxs1_2 loan offer for another club's player");
        fmt(NEWS_TEXT_BUFFER, 0xa9c550, gb, gb, gp, gp, 0x64, bidder, parent.addr() + club::SHORT_NAME, np, up); // rxs1_2: loan offer
    } else {
        fmt(NEWS_TEXT_BUFFER, 0xa9c4c0, gb, gb, 0x64, bidder, np, up);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if manager == human && wage > 0 {
        if wage == s12 {
            fmt(NEWS_TEXT_BUFFER, 0xa9c484); // "They will take over this player's wages for that period."
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa9c42c, wage_text.as_ptr() as usize); // "They will pay <wage> towards ..."
        }
        news_text_append(out, NEWS_TEXT_BUFFER);
    }
    let reply = match answer {
        0xf | 8 => Some((0xa8f660, parent.short_gender_name(), club::SHORT_NAME)), // "... have accepted the offer."
        2 => Some((0xa8f620, parent.short_gender_name(), club::SHORT_NAME)), // "... have rejected the offer."
        1 => Some((0xa8f6a0, (parent.gender_name() as u8), club::NAME)), // "... decided to negotiate ..."
        _ => None,
    };
    match reply {
        Some((t, g, field)) => {
            let g = g as i8 as i32;
            fmt(NEWS_TEXT_BUFFER, t, g, g, parent.addr() + field);
            if read_u8(NEWS_TEXT_BUFFER) != 0 {
                news_text_append(out, NEWS_TEXT_BUFFER);
            }
        }
        None => write_u8(NEWS_TEXT_BUFFER, 0),
    }
    news_text_link_club(out, s4);
    news_text_link_club(out, s5);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_loan_offer_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_loan_offer_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_LOAN_OFFER_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_loan_offer_news_text(this, news, full, t), || format!("write_loan_offer_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a proposed loan move was cancelled, with the reason.
///
/// `write_loan_cancelled_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 300 bytes; mode 1
/// in the body, 5 in the headline). The headline: "<name> loan cancelled" (0xa9c790) and the person's link (0x7d7).
/// The body: the loan club of slot 4, the player's club of slot 5, the reason of slot 6 (`loan_cancelled_template`;
/// "other" when the player's club `.manager()` is none or not the current human manager), the competition of slot 7
/// (reason 0x1d). The arguments follow the original: the genders are always the clubs' short-name genders, while the
/// names are the long names (`club::NAME`), except the loan club's short name in the "other" templates. A reason
/// without a template sets the text to whatever the shared text buffer held. Then the links to the loan club and the
/// player's club (their long names, 0x7d5) and the person.
///
/// Defects of the original (the copy keeps them): the long club names go with the short names' genders; a reason
/// without a template shows the text buffer's previous contents.
/// Original: `TRANSFER_MANAGER::write_loan_cancelled_news_text` (0x8e2570, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_loan_cancelled_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9c790, np); // "<name> loan cancelled"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s4, s5, reason, s7) = (slot(4), slot(5), slot(6) as u8, slot(7));
    let (to, from) = (club_at(s4 as i32 as isize), club_at(s5 as i32 as isize));
    let manager = from.manager().addr();
    let other = manager == 0 || manager != scout_manager_current_human_manager();
    news_text_name_n(ids, &mut name, 1, person);
    if let Some(t) = loan_cancelled_template(reason, other) {
        let (g4, g5) = (to.short_gender_name() as i8 as i32, from.short_gender_name() as i8 as i32);
        let (long4, short4, long5) = (to.addr() + club::NAME, to.addr() + club::SHORT_NAME, from.addr() + club::NAME);
        match t {
            0xa9cdc4 => fmt(NEWS_TEXT_BUFFER, t, g5, g5, 0x64, g4, g4, g4, g4, long5, np, short4, short4),
            0xa9cc44 => fmt(NEWS_TEXT_BUFFER, t, g5, g5, 0x64, g4, g4, long5, np, short4),
            0xa9cbac => fmt(NEWS_TEXT_BUFFER, t, 0x64, g4, g4, np, long4),
            0xa9c888 => {
                let comp = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((s7 as usize).wrapping_mul(0x6b)));
                let gc = comp.gender_name() as i8 as i32;
                fmt(NEWS_TEXT_BUFFER, t, 0x64, g4, g4, gc, np, long4, comp.name_addr())
            }
            0xa9c7c8 => fmt(NEWS_TEXT_BUFFER, t, 0x64, g4, g4, g5, g5, np, long4, long5),
            _ => {
                covered!("rxs1_3 loan cancelled for the loan club's reason");
                fmt(NEWS_TEXT_BUFFER, t, 0x64, g4, g4, g4, g4, np, long4, long4) // rxs1_3: loan cancelled
            }
        };
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club_field(out, to, club::NAME);
    news_text_link_club_field(out, from, club::NAME);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_loan_cancelled_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_loan_cancelled_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_LOAN_CANCELLED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_loan_cancelled_news_text(this, news, full, t), || format!("write_loan_cancelled_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a proposed transfer is delayed for a few weeks awaiting one or
/// more work permit decisions.
///
/// `write_work_permit_delay_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 300 bytes;
/// mode 1 in the body, 5 in the headline). The headline: "<name> transfer delayed due to work permit" (0xa9ceac) and
/// the person's link (0x7d7). The body: the buying club of slot 4, the selling club of slot 5 (−1 none), slot 6, the
/// kind of slot 7 (a byte). Kind 0, one permit: "The proposed transfer of <name> from <seller> to <buyer> has been
/// delayed ... awaiting a decision to grant a work permit." (0xa9d17c), without "from <seller>" when there is none
/// (0xa9d0cc). Another kind names a second person (slot 8, names from slots 9-11, 300 bytes, mode 1): kind 1 with slot
/// 6 = 0 "... a work permit for <second person>." (0xa9d25c, with the seller even when there is none); otherwise
/// "... decisions to grant work permits for players involved in the transfer." (0xa9cfc8, or 0xa9cef4 without a
/// seller). The short names and their genders. Then the links to the buyer, the seller (when there is one), the person
/// and, with another kind, the second person.
///
/// Defect of the original: kind 1 with slot 6 = 0 reads the selling club even when slot 5 is −1 (the record before the
/// club table). The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_work_permit_delay_news_text` (0x8e2cd0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_work_permit_delay_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9ceac, 0x64, np); // "<name> transfer delayed due to work permit"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s4, s5, s6, kind) = (slot(4), slot(5), slot(6), slot(7) as u8);
    news_text_name_n(ids, &mut name, 1, person);
    let (buyer, gb) = news_text_club(s4);
    let has_seller = s5 != u32::MAX;
    let mut second = [0u8; 0x12c];
    let (mut second_id, mut second_ids) = (0, (0, 0, 0));
    if kind == 0 {
        if has_seller {
            let (seller, gs) = news_text_club(s5);
            fmt(NEWS_TEXT_BUFFER, 0xa9d17c, 0x64, gs, gs, gb, gb, np, seller, buyer); // "... from <seller> to <buyer> ..."
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa9d0cc, 0x64, gb, gb, np, buyer); // "... to <buyer> ..."
        }
    } else {
        second_id = slot(8);
        second_ids = (slot(9), slot(10), slot(11));
        news_text_name_n(second_ids, &mut second, 1, second_id);
        if kind == 1 && s6 == 0 {
            covered!("rxs1_3 work permit delay for a second person");
            let (seller, gs) = news_text_club(s5);
            fmt(NEWS_TEXT_BUFFER, 0xa9d25c, 0x64, gs, gs, gb, gb, np, seller, buyer, second.as_ptr() as usize); // rxs1_3: second person
        } else if has_seller {
            let (seller, gs) = news_text_club(s5);
            fmt(NEWS_TEXT_BUFFER, 0xa9cfc8, 0x64, gs, gs, gb, gb, np, seller, buyer); // "... work permits for players involved ..."
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa9cef4, 0x64, gb, gb, np, buyer);
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s4);
    if has_seller {
        news_text_link_club(out, s5);
    }
    news_text_link_name_n(out, &name, person, ids);
    if kind != 0 {
        news_text_link_name_n(out, &second, second_id, second_ids);
    }
}

/// Comparer for `write_work_permit_delay_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_work_permit_delay_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_WORK_PERMIT_DELAY_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_work_permit_delay_news_text(this, news, full, t), || format!("write_work_permit_delay_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player rejected a loan or a move to a club, with his reasons.
///
/// `write_player_rejects_move_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 300 bytes;
/// mode 1 in the body, 5 in the headline), the bidding club of slot 5. The headline: "<name> rejects move to
/// <bidder>" (0xa94cc4), the links to the person (0x7d7) and the bidder (0x7d5). The body: the player's club of slot 4
/// (−1 none), the loan flag of slot 6 (a byte), the reasons from `refusal_reasons_text` (slot 4, slot 5, slots 8 and
/// 9, the flags of slot 7, no interest; 400 bytes, empty first). Without a club: "<name> has rejected the move to
/// <bidder>." (0xa94d20) or "... because he <reasons>." (0xa94d84). Otherwise, a loan: "<club>'s <name> has rejected
/// the loan offer from <bidder>." (0xa94f30); a move: "<club>'s <name> has rejected the move to <bidder>." (0xa94e04)
/// or "... because he <reasons>." (0xa94e8c). The short names and their genders. Then the links to the player's club
/// (when its id is not negative), the bidder and the person.
/// Original: `TRANSFER_MANAGER::write_player_rejects_move_news_text` (0x8d84e0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_player_rejects_move_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    let (s5, loan, flags, s8, s9) = (slot(5), slot(6) as u8 == 1, slot(7), slot(8), slot(9));
    let (bidder, gb) = news_text_club(s5);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa94cc4, gb, gb, np, bidder); // "<name> rejects move to <bidder>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        news_text_link_club(out, s5);
        return;
    }
    let s4 = slot(4);
    news_text_name_n(ids, &mut name, 1, person);
    let mut reasons = [0u8; 0x190];
    let rp = reasons.as_mut_ptr() as usize;
    let count = refusal_reasons_text(s4, s5, s8, s9, flags, 0.0, rp);
    if s4 == u32::MAX {
        if count == 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa94d20, gb, gb, np, bidder); // "<name> has rejected the move to <bidder>."
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa94d84, gb, gb, np, bidder, rp); // "... because he <reasons>."
        }
    } else {
        let (club, gc) = news_text_club(s4);
        if loan {
            fmt(NEWS_TEXT_BUFFER, 0xa94f30, gc, gc, gb, gb, club, np, bidder); // "... rejected the loan offer from <bidder>."
        } else if count == 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa94e04, gc, gc, gb, gb, club, np, bidder);
        } else {
            covered!("rxs1_3 player rejects move with reasons");
            fmt(NEWS_TEXT_BUFFER, 0xa94e8c, gc, gc, gb, gb, club, np, bidder, rp); // rxs1_3: rejects with reasons
        }
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    if (s4 as i32) >= 0 {
        news_text_link_club(out, s4);
    }
    news_text_link_club(out, s5);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_player_rejects_move_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_player_rejects_move_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_PLAYER_REJECTS_MOVE_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_player_rejects_move_news_text(this, news, full, t), || format!("write_player_rejects_move_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player offered in a swap rejected the move and left the deal.
///
/// `write_swap_player_rejects_news_text(news, full, out)`: the exchange player of slot 6 (name from slots 7-9 into 300
/// bytes; mode 1 in the body, 5 in the headline). The headline: "<name> removed from transfer deal" (0xa94fc0) and
/// his link (0x7d7). The body: the clubs of slots 0 (his club) and 1 (the other club), the target of slot 2 (name
/// from slots 3-5), the fees of slots 10 and 11. "<club 1>'s <exchange player> has rejected a possible move to
/// <club 0> as part of a swap deal for <target>." (0xa95000) and, when slot 11 is below slot 10, "The transfer fee
/// will be adjusted to <slot 10>." (0xa950d4, the money in 100 bytes). Then the links to the clubs of slots 0 and 1
/// (0x7d5), the target and the exchange player (0x7d7).
/// Original: `TRANSFER_MANAGER::write_swap_player_rejects_news_text` (0x8d8af0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_swap_player_rejects_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(6), (slot(7), slot(8), slot(9)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa94fc0, np); // "<name> removed from transfer deal"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (s0, s1, target, target_ids) = (slot(0), slot(1), slot(2), (slot(3), slot(4), slot(5)));
    let (fee, old_fee) = (slot(10) as i32, slot(11) as i32);
    let mut target_name = [0u8; 0x12c];
    let tp = target_name.as_ptr() as usize;
    news_text_name_n(target_ids, &mut target_name, 1, target);
    news_text_name_n(ids, &mut name, 1, person);
    let ((c0, g0), (c1, g1)) = (news_text_club(s0), news_text_club(s1));
    if old_fee < fee {
        let mut money = [0u8; 0x64];
        news_text_money_100(fee as u32, &mut money);
        covered!("rxs1_4 swap player rejects with the fee adjusted");
        fmt(NEWS_TEXT_BUFFER, 0xa950d4, g1, g1, g0, g0, c1, np, c0, tp, money.as_ptr() as usize); // rxs1_4: swap rejected
    } else {
        fmt(NEWS_TEXT_BUFFER, 0xa95000, g1, g1, g0, g0, c1, np, c0, tp);
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_club(out, s0);
    news_text_link_club(out, s1);
    news_text_link_name_n(out, &target_name, target, target_ids);
    news_text_link_name_n(out, &name, person, ids);
}

/// Comparer for `write_swap_player_rejects_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_swap_player_rejects_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_SWAP_PLAYER_REJECTS_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_swap_player_rejects_news_text(this, news, full, t), || format!("write_swap_player_rejects_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a player was released on a free transfer, and that a bid or a
/// part exchange deal for him ended.
///
/// `write_player_released_news_text(news, full, out)`: the person of slot 0. The headline: "<name> given free
/// transfer" (0xa9b79c; the name from slots 1-3 into 500 bytes, mode 5) and his link (0x7d7). The body names him by
/// his record (`exe::database_format_staff_name`, 500 bytes, mode 1) and goes by the kind in slot 12 (a byte):
/// - 0: "<name> has been released on a free tranfer by <club 5>. <club 4>'s transfer bid for the player has thus been
///   cancelled." (0xa9bad0, the original's spelling); the links to the person, club 5 and club 4.
/// - 1: the second person of slot 8 (by his record; names in slots 9-11), the fees of slots 6 and 7: "<name> has been
///   released on a free transfer by <club 5>. He has been removed from <club 5>'s part exchange transfer bid for
///   <club 4>'s <second person>." (0xa9b844) and, when slot 7 is above slot 6, "The transfer fee has been increased
///   to <slot 7>." (0xa9b964, `news_text_money`); the links to the two people, club 5 and club 4.
/// - otherwise: "<name> has been released on a free transfer by <club 5>." (0xa9b7d0); the links to the person and
///   club 5.
/// Original: `TRANSFER_MANAGER::write_player_released_news_text` (0x8dffe0, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_player_released_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x1f4];
    let np = name.as_ptr() as usize;
    let (person, ids) = (slot(0), (slot(1), slot(2), slot(3)));
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa9b79c, np); // "<name> given free transfer"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    match slot(12) as u8 {
        0 => {
            let (s4, s5) = (slot(4), slot(5));
            exe::database_format_staff_name(staff_at(person as i32 as isize), name.as_mut_ptr() as usize, 0x1f4, 1);
            let ((c4, g4), (c5, g5)) = (news_text_club(s4), news_text_club(s5));
            fmt(NEWS_TEXT_BUFFER, 0xa9bad0, g5, g5, g4, g4, np, c5, c4); // "... released ... <club 4>'s transfer bid ... cancelled."
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
            news_text_link_name_n(out, &name, person, ids);
            news_text_link_club(out, s5);
            news_text_link_club(out, s4);
        }
        1 => {
            let (s4, s5, s6, s7) = (slot(4), slot(5), slot(6) as i32, slot(7) as i32);
            let (second, second_ids) = (slot(8), (slot(9), slot(10), slot(11)));
            exe::database_format_staff_name(staff_at(person as i32 as isize), name.as_mut_ptr() as usize, 0x1f4, 1);
            let mut second_name = [0u8; 0x1f4];
            let sp = second_name.as_mut_ptr() as usize;
            exe::database_format_staff_name(staff_at(second as i32 as isize), sp, 0x1f4, 1);
            let ((c4, g4), (c5, g5)) = (news_text_club(s4), news_text_club(s5));
            if s6 < s7 {
                let mut money = [0u8; 0x34];
                news_text_money(s7 as u32, &mut money);
                covered!("rxs1_4 released exchange player with the fee increased");
                fmt(NEWS_TEXT_BUFFER, 0xa9b964, g5, g5, g5, g5, g4, g4, np, c5, c5, c4, sp, money.as_ptr() as usize); // rxs1_4: released from the exchange
            } else {
                fmt(NEWS_TEXT_BUFFER, 0xa9b844, g5, g5, g5, g5, g4, g4, np, c5, c5, c4, sp);
            }
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
            news_text_link_name_n(out, &name, person, ids);
            news_text_link_name_n(out, &second_name, second, second_ids);
            news_text_link_club(out, s5);
            news_text_link_club(out, s4);
        }
        _ => {
            let s5 = slot(5);
            exe::database_format_staff_name(staff_at(person as i32 as isize), name.as_mut_ptr() as usize, 0x1f4, 1);
            let (c5, g5) = news_text_club(s5);
            fmt(NEWS_TEXT_BUFFER, 0xa9b7d0, g5, g5, np, c5); // "<name> has been released on a free transfer by <club>."
            exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
            news_text_link_name_n(out, &name, person, ids);
            news_text_link_club(out, s5);
        }
    }
}

/// Comparer for `write_player_released_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_player_released_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_PLAYER_RELEASED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_player_released_news_text(this, news, full, t), || format!("write_player_released_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of transfer negotiation news: the selling club's demand, and whether the bidder
/// cancelled or made a new bid.
///
/// `write_offer_negotiation_news_text(news, full, out)`: the person of slot 0 (name from slots 1-3 into 300 bytes; mode
/// 1 in the body, 5 in the headline), the bidding club of slot 4, the state in slot 11. With state 1 (not known yet)
/// the offer is looked up (`news_offer_at` with slot 6; slot 7 its serial) as in `write_offer_on_hold_news_text` and a
/// new state is stored in slot 11 (`news_store_item_slot`). The headline: "<club 5> negotiation over <name>"
/// (0xa94304), the links to the bidder (0x7d5, not club 5) and the person (0x7d7). The body: the selling club of slot
/// 5, the exchange players of slots 13 (count) and 14 on (`NewsPlayerList`), the fees of slots 10 and 12. When slot 10
/// is below slot 12: "<seller> will settle for a deal worth <slot 12> for <name>." (0xa94690) or "... want a deal worth
/// <slot 12> plus <players> for <name>." (0xa945dc). Otherwise, with the money of slot 10: no players, "<seller> want
/// nothing for <name>." (0xa94518, slot 10 below 1) or "... want <money> for <name>." (0xa94570); with players, "...
/// want <players> in exchange for <name>." (0xa943dc, slot 10 below 1) or "... want <money> plus <players> for
/// <name>." (0xa94470). State 3 appends "<bidder> have cancelled the deal." (0xa9439c), state 0 "<bidder> have made a
/// new bid." (0xa94360); any other state empties `NEWS_TEXT_BUFFER`. Then the links to the bidder, the seller, the
/// person and the named exchange players.
/// Original: `TRANSFER_MANAGER::write_offer_negotiation_news_text` (0x8d6e80, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_negotiation_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let (person, s4) = (slot(0), slot(4));
    let mut state = slot(11) as u8;
    if state == 1 {
        let (index, serial) = (slot(6) as i32, slot(7));
        let o = news_offer_at(index);
        let found = if o.is_null() {
            Some(4)
        } else if o.serial() as u32 == serial {
            if o.status() == 1 { None } else { Some(o.status()) }
        } else if o.target_staff_id() as u32 == person && o.buyer_club_id() as u32 == s4 {
            Some(0)
        } else {
            Some(4)
        };
        if let Some(v) = found {
            state = v;
            news_store_item_slot(news, 0xb, v as i8 as i32 as u32, 0);
        }
    }
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let ids = (slot(1), slot(2), slot(3));
    let s5 = slot(5);
    let (seller, gs) = news_text_club(s5);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        fmt(NEWS_TEXT_BUFFER, 0xa94304, gs, gs, seller, np); // "<club> negotiation over <name>"
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_club(out, s4);
        news_text_link_name_n(out, &name, person, ids);
        return;
    }
    let (fee, asked) = (slot(10) as i32, slot(12) as i32);
    let players = NewsPlayerList::read(news, 0xe, slot(0xd) as i8);
    let lp = players.text.as_ptr() as usize;
    news_text_name_n(ids, &mut name, 1, person);
    let mut money = [0u8; 0x34];
    let mp = money.as_ptr() as usize;
    if fee < asked {
        news_text_money(asked as u32, &mut money);
        if players.count == 0 {
            fmt(NEWS_TEXT_BUFFER, 0xa94690, gs, gs, seller, mp, np); // "<seller> will settle for a deal worth <money> ..."
        } else {
            fmt(NEWS_TEXT_BUFFER, 0xa945dc, gs, gs, seller, mp, lp, np); // "... a deal worth <money> plus <players> ..."
        }
    } else {
        news_text_money(fee as u32, &mut money);
        match (players.count == 0, fee < 1) {
            (true, true) => fmt(NEWS_TEXT_BUFFER, 0xa94518, gs, gs, seller, np), // "<seller> want nothing for <name>."
            (true, false) => fmt(NEWS_TEXT_BUFFER, 0xa94570, gs, gs, seller, mp, np), // rxs1_4: want money
            (false, true) => fmt(NEWS_TEXT_BUFFER, 0xa943dc, gs, gs, seller, lp, np), // "... want <players> in exchange ..."
            (false, false) => {
                covered!("rxs1_4 negotiation for money and players");
                fmt(NEWS_TEXT_BUFFER, 0xa94470, gs, gs, seller, mp, lp, np) // rxs1_4: money and players
            }
        };
    }
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    let (bidder, gb) = news_text_club(s4);
    let t = match state {
        3 => Some(0xa9439c), // "<bidder> have cancelled the deal."
        0 => Some(0xa94360), // "<bidder> have made a new bid."
        _ => None,
    };
    match t {
        Some(t) => {
            fmt(NEWS_TEXT_BUFFER, t, gb, gb, bidder);
            if read_u8(NEWS_TEXT_BUFFER) != 0 {
                news_text_append(out, NEWS_TEXT_BUFFER);
            }
        }
        None => write_u8(NEWS_TEXT_BUFFER, 0),
    }
    news_text_link_club(out, s4);
    news_text_link_club(out, s5);
    news_text_link_name_n(out, &name, person, ids);
    players.link(out);
}

/// Comparer for `write_offer_negotiation_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_negotiation_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_NEGOTIATION_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_negotiation_news_text(this, news, full, t), || format!("write_offer_negotiation_news_text(news {:#x}, full {})", news, full));
}

/// Writes the headline or the body of the news that a proposed transfer or loan collapsed, was vetoed by the board or
/// was cancelled, with the reason.
///
/// `write_offer_collapsed_news_text(news, full, out)`: the buyer of slot 1, the person of slot 2 (name from slots 3-5
/// into 300 bytes; mode 1 in the body, 5 in the headline), the loan flag of slot 8. The headline by
/// `offer_collapsed_headline`; the ones naming the buyer take its short name and gender after the grammar marker, the
/// "going nowhere" one only the name. The body: the seller of slot 0 (−1 none), the third club of slot 6, the reason of
/// slot 7 (a word), the template and arguments by `offer_collapsed_template`; reason 0xd adds the nationality
/// adjective of the buyer's `.nation()` (100 bytes, `exe::nation_get_nationality_adjective` with 2). Then the links to
/// the person (0x7d7), the buyer and, in the body, the seller when there is one (0x7d5).
///
/// Defect of the original: reasons 0xc, 0xd and 0x10 name the seller even when slot 0 is −1 (the record before the club
/// table). The copy keeps it.
/// Original: `TRANSFER_MANAGER::write_offer_collapsed_news_text` (0x8de980, transfer_manager.cpp, thiscall, ret 0xc).
pub(crate) unsafe extern "thiscall" fn write_offer_collapsed_news_text(_this: usize, news: usize, full: u32, out: usize) {
    let slot = |k: u32| exe::newsitem_get_slot(news, k);
    let fmt = news_text_format();
    let mut name = [0u8; 0x12c];
    let np = name.as_ptr() as usize;
    let (b, person, ids) = (slot(1), slot(2), (slot(3), slot(4), slot(5)));
    let loan = slot(8) as u8 != 0;
    let (cb, gb) = news_text_club(b);
    if full == 0 {
        news_text_name_n(ids, &mut name, 5, person);
        let t = offer_collapsed_headline(loan, b as i32, person as i32);
        match t {
            0xa99928 | 0xa99980 => fmt(NEWS_TEXT_BUFFER, t, 0x64, gb, gb, np, cb), // "<name> loan to / move to <buyer> cancelled"
            0xa999d8 => fmt(NEWS_TEXT_BUFFER, t, np), // "<name> going nowhere"
            _ => fmt(NEWS_TEXT_BUFFER, t, 0x64, np), // "<name> deal vetoed / falls through"
        };
        exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
        news_text_link_name_n(out, &name, person, ids);
        news_text_link_club(out, b);
        return;
    }
    let (s, n, reason) = (slot(0), slot(6), slot(7) as i16);
    news_text_name_n(ids, &mut name, 1, person);
    let has_seller = s != u32::MAX;
    let (t, args) = offer_collapsed_template(reason, loan, has_seller, n == b);
    // the seller and the third club are read only by the templates that name them, as the original does
    let seller = || news_text_club(s);
    let third = || news_text_club(n);
    use CollapsedArgs::*;
    match args {
        B => fmt(NEWS_TEXT_BUFFER, t, 0x64, gb, gb, np, cb),
        BB => fmt(NEWS_TEXT_BUFFER, t, 0x64, gb, gb, gb, gb, np, cb, cb),
        BN => {
            let (cn, gn) = third();
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gb, gb, gn, gn, np, cb, cn)
        }
        SB => {
            let (cs, gs) = seller();
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gs, gs, gb, gb, np, cs, cb)
        }
        SBB => {
            let (cs, gs) = seller();
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gs, gs, gb, gb, gb, gb, np, cs, cb, cb)
        }
        SBS => {
            let (cs, gs) = seller();
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gs, gs, gb, gb, gs, gs, np, cs, cb, cs)
        }
        SBN => {
            let ((cs, gs), (cn, gn)) = (seller(), third());
            covered!("rxs1_5 collapsed transfer naming three clubs");
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gs, gs, gb, gb, gn, gn, np, cs, cb, cn) // rxs1_5: three clubs
        }
        SBNNation => {
            let mut adjective = [0u8; 0x64];
            let ap = adjective.as_mut_ptr() as usize;
            exe::nation_get_nationality_adjective(club_at(b as i32 as isize).nation(), ap, 0x64, 2);
            let ((cs, gs), (cn, gn)) = (seller(), third());
            fmt(NEWS_TEXT_BUFFER, t, 0x64, gs, gs, gb, gb, gn, gn, 0x64, 0x64, np, cs, cb, cn, ap)
        }
        N => {
            let (cn, gn) = third();
            fmt(NEWS_TEXT_BUFFER, t, gn, gn, 0x64, cn, np)
        }
        NS => {
            let ((cs, gs), (cn, gn)) = (seller(), third());
            fmt(NEWS_TEXT_BUFFER, t, gn, gn, 0x64, gs, gs, cn, np, cs)
        }
        NB => {
            let (cn, gn) = third();
            fmt(NEWS_TEXT_BUFFER, t, gn, gn, 0x64, gb, gb, cn, np, cb)
        }
    };
    exe::text_set_string(out, NEWS_TEXT_BUFFER as *const u8);
    news_text_link_name_n(out, &name, person, ids);
    news_text_link_club(out, b);
    if has_seller {
        news_text_link_club(out, s);
    }
}

/// Comparer for `write_offer_collapsed_news_text`: the text side by side (`compare_text_writer`).
pub(crate) unsafe extern "thiscall" fn compare_write_offer_collapsed_news_text(this: usize, news: usize, full: u32, out: usize) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u32, usize)>(IDX_WRITE_OFFER_COLLAPSED_NEWS_TEXT);
    compare_text_writer(out, || o(this, news, full, out), |t| write_offer_collapsed_news_text(this, news, full, t), || format!("write_offer_collapsed_news_text(news {:#x}, full {})", news, full));
}

/// Writes up to two reasons why a player refuses a move into `out` from the reason flags, joined with "and", and
/// returns how many it wrote.
///
/// `transfer_manager_build_refusal_reasons_text(seller, buyer, _, _, flags, interest, out)`: the clubs by id (−1 none);
/// "same nation" when both exist and their `.nation()` are equal. Flag 0x80000000 alone: "wants to wait until the end
/// of the current season before deciding his future" (0xa9e17c) straight into `out`, 1. Otherwise, in order, while
/// fewer than two: one of 8 "revealed that he would find it very difficult to leave <seller>" (0xa9e124), 0x20 "is not
/// prepared to leave <seller> for a rival club" (0xa9e0d8), 0x400 "is currently very happy at <seller>" (0xa9e09c),
/// 0x1000 "is currently very happy with his..." (0xa9e050), 0x100000 "has only recently joined current club <seller>"
/// (0xa9e008) (all with a seller), or 1 with `interest` ≥ 2.75 "is not yet ready to come to a decision regarding his
/// future" (0xa9dfcc); 0x400000 with a seller in a continental competition (`club::CONTINENTAL_COMP_ID`, or its
/// `G_CLUB_STATE_TABLE` entry) "does not want to lose the opportunity of playing in the <competition>" (0xa9df68);
/// 0x80000 outside the same nation "is not prepared to move abroad to play in the reserves" (0xa9df30), or 0x8000
/// "doesn't want to drop down to a lower division without the guarantee of first team football" (0xa9ded4, both
/// divisions in the same nation and the seller's division `.reputation()` above the buyer's) or "is not prepared to
/// move unless he is guaranteed first team football" (0xa9de90); 0x1000000 outside the same nation, with the buyer's
/// nation, "is unwilling to move to a club in <nation>" (0xa9de4c), or 0x2000000 with the buyer's nation's continent
/// "... in <continent>" (0xa9de08), or 0x10000 outside the same nation "is concerned about the difference in language
/// and lifestyle" (0xa9ddcc); 0x20000000 "is unsure whether the move would benefit him in the long term" (0xa9dd8c).
/// One reason is copied (`FN_CRT_SPRINTF` with "%s"), two are joined by 0x9a9f28; none leaves `out` as it was.
/// Original: `transfer_manager_build_refusal_reasons_text` (0x8e4ae0, transfer_manager.cpp, stdcall, ret 0x20).
pub(crate) unsafe extern "stdcall" fn transfer_manager_build_refusal_reasons_text(seller: i32, buyer: i32, _a: u32, _b: u32, flags: u32, interest: f64, out: usize) -> u8 {
    let fmt = news_text_format();
    let mut reasons = [[0u8; 0xfa]; 5];
    let mut n = 0usize;
    let club = |id: i32| club_at(id as isize);
    let same_nation = buyer > -1 && seller > -1 && club(seller).nation().addr() == club(buyer).nation().addr();
    if flags & 0x80000000 != 0 {
        fmt(out, 0xa9e17c); // "wants to wait until the end of the current season before deciding his future"
        return 1;
    }
    let bit = |b: u32| flags & b != 0;
    let seller_template = if seller < 0 {
        None
    } else if bit(8) {
        Some(0xa9e124) // "revealed that he would find it very difficult to leave <club>"
    } else if bit(0x20) {
        Some(0xa9e0d8) // "is not prepared to leave <club> for a rival club"
    } else if bit(0x400) {
        Some(0xa9e09c) // "is currently very happy at <club>"
    } else if bit(0x1000) {
        Some(0xa9e050) // "is currently very happy with his ..."
    } else if bit(0x100000) {
        Some(0xa9e008) // "has only recently joined current club <club>"
    } else {
        None
    };
    if let Some(t) = seller_template {
        let s = club(seller);
        let g = s.short_gender_name() as i8 as i32;
        fmt(reasons[0].as_mut_ptr() as usize, t, g, g, s.addr() + club::SHORT_NAME);
        n = 1;
    } else if bit(1) && interest >= read_f64(rdata::F64_2_75) {
        fmt(reasons[0].as_mut_ptr() as usize, 0xa9dfcc); // "is not yet ready to come to a decision regarding his future"
        n = 1;
    }
    if bit(0x400000) && seller > -1 {
        let mut comp = read_i32(club(seller).addr() + club::CONTINENTAL_COMP_ID);
        if comp <= -1 {
            comp = read_i32(read_usize(G_CLUB_STATE_TABLE) + seller as usize * 6);
        }
        if comp > -1 {
            let c = Competition(read_usize(G_CLUB_COMP_TABLE).wrapping_add((comp as usize).wrapping_mul(0x6b)));
            let g = c.gender_name() as i8 as i32;
            covered!("rxs1_7 refusal for the continental competition");
            fmt(reasons[n].as_mut_ptr() as usize, 0xa9df68, g, g, c.name_addr()); // rxs1_7: continental competition
            n += 1;
        }
    }
    if n < 2 {
        let t = if !same_nation && bit(0x80000) {
            Some(0xa9df30) // "is not prepared to move abroad to play in the reserves"
        } else if bit(0x8000) {
            let lower = buyer > -1 && seller > -1 && {
                let (from, to) = (club(seller).division(), club(buyer).division());
                !from.is_null() && !to.is_null() && read_u32(to.addr() + competition::NATION) == read_u32(from.addr() + competition::NATION)
                    && read_i16(from.addr() + competition::REPUTATION) > read_i16(to.addr() + competition::REPUTATION)
            };
            Some(if lower { 0xa9ded4 } else { 0xa9de90 }) // a lower division / first team football
        } else {
            None
        };
        if let Some(t) = t {
            fmt(reasons[n].as_mut_ptr() as usize, t);
            n += 1;
        }
    }
    if n < 2 {
        let buyer_nation = if buyer > -1 { club(buyer).nation() } else { Nation(0) };
        if !same_nation && bit(0x1000000) && !buyer_nation.is_null() {
            let g = (buyer_nation.gender_name() as i8) as i32;
            fmt(reasons[n].as_mut_ptr() as usize, 0xa9de4c, g, g, buyer_nation.addr() + 4); // "... a club in <nation>"
            n += 1;
        } else if bit(0x2000000) && !buyer_nation.is_null() && buyer_nation.continent() != 0 {
            let continent = buyer_nation.continent();
            let g = read_i8(continent + continent::GENDER_NAME) as i32; // the continent name's gender
            fmt(reasons[n].as_mut_ptr() as usize, 0xa9de08, g, g, continent + 4); // "... a club in <continent>"
            n += 1;
        } else if !same_nation && bit(0x10000) {
            fmt(reasons[n].as_mut_ptr() as usize, 0xa9ddcc); // "is concerned about the difference in language and lifestyle"
            n += 1;
        }
    }
    if n < 2 && bit(0x20000000) {
        fmt(reasons[n].as_mut_ptr() as usize, 0xa9dd8c); // "is unsure whether the move would benefit him in the long term"
        n += 1;
    }
    match n {
        1 => {
            let crt_format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
            crt_format(out, 0x991944, reasons[0].as_ptr() as usize); // "%s"
        }
        2 => {
            fmt(out, 0x9a9f28, reasons[0].as_ptr() as usize, reasons[1].as_ptr() as usize); // "<1> and <2>"
        }
        _ => {}
    }
    n as u8
}

/// Comparer for `transfer_manager_build_refusal_reasons_text`: side by side over the string and the count (the copy
/// writes into a local buffer that starts as a copy of the caller's string, the original into `out`).
pub(crate) unsafe extern "stdcall" fn compare_transfer_manager_build_refusal_reasons_text(seller: i32, buyer: i32, a: u32, b: u32, flags: u32, interest: f64, out: usize) -> u8 {
    let o = original_fn::<unsafe extern "stdcall" fn(i32, i32, u32, u32, u32, f64, usize) -> u8>(IDX_TRANSFER_MANAGER_BUILD_REFUSAL_REASONS_TEXT);
    let c_string = |p: usize| core::slice::from_raw_parts(p as *const u8, (0..0x400).find(|&k| read_u8(p + k) == 0).unwrap_or(0x3ff)).to_vec();
    let mut mine = [0u8; 0x400];
    let before = c_string(out);
    mine[..before.len()].copy_from_slice(&before);
    let r = o(seller, buyer, a, b, flags, interest, out);
    let rr = transfer_manager_build_refusal_reasons_text(seller, buyer, a, b, flags, interest, mine.as_mut_ptr() as usize);
    let (theirs, ours) = (c_string(out), c_string(mine.as_ptr() as usize));
    SCOREBOARD.record(r == rr && theirs == ours, || {
        format!("transfer_manager_build_refusal_reasons_text(flags {:#x}): original {} {:?} rust {} {:?}", flags, r,
            String::from_utf8_lossy(&theirs), rr, String::from_utf8_lossy(&ours))
    });
    r
}

/// Sets up a future transfer the player configuration file arranges (a FUTURE_TRANSFER line of `player_setup.cfg`,
/// applied on game creation): the bid, the contract offer and the future transfer record, and with a free transfer the
/// player's current contract ends the day before.
///
/// `TRANSFER_MANAGER::add_config_future_transfer(p, club, date, fee, wage, years)`, from `player_setup_apply_line`
/// (0x7a3a10). A local TRANSFER_OFFER (`exe::new_transfer_offer`, destroyed at the end) and a local STAFF_CONTRACT
/// (`exe::new_staff_contract`). A fee of −1 becomes the player's `.value()`. The player's current contract
/// (`exe::contract_manager_get_contract`, kept for the end) is read first. A player who already has an offer
/// (`exe::transfer_manager_get_offers_for_player`) gets two "Error" boxes (transfer_manager.cpp lines 0x6ce and 0x6d0,
/// with his name formatted in between into the 0xde1f64 buffer, which nothing reads) and nothing else.
///
/// Otherwise: the bid (`exe::transfer_offer_build_bid` with the fee, and "free" when the fee is 0), the completion timing's
/// low nibble 3 (`offer::COMPLETION_TIMING`: (b & 0xf3) | 3), the fee in `offer::FEE`, job 11 (`offer::JOB_TYPE`), and
/// the offer goes in (`exe::transfer_manager_add_transfer_offer`). The desired contract
/// (`exe::staff_contract_set_to_desired_contract` with the offer's slot, 2, job 11): a wage of −1 keeps its wage within
/// the club's cap (`exe::finance_get_max_wage` with −1), any other wage replaces it; a contract with a release fee gets
/// `config_transfer_release_fee`; years below 1 become random(4) + 2; it starts on the date and ends 365 × years days
/// later (`exe::date_add_days`). The contract offer goes to the contract manager (`exe::contract_manager_add_contract_offer`
/// with the offer's slot and serial, job 11, 0, 0, 1) and the offer becomes a future transfer on the date
/// (`exe::transfer_manager_add_future_transfer`).
///
/// A free transfer (fee 0) of a player under contract (looked up twice, kept in `G_CONTRACT_LOOKUP_RESULT`) at a club
/// whose nation allows free transfers (`exe::nation_allows_free_transfers`): the contract read first is marked
/// `contract::LEAVING_ON_BOSMAN` = 1, loses bit 3 of `contract::TRANSFER_STATUS`, and ends the day before the date
/// (`exe::date_sub_days` 1).
/// Original: `TRANSFER_MANAGER::add_config_future_transfer` (0x8bf060, transfer_manager.cpp, thiscall, ret 0x18).
pub(crate) unsafe extern "thiscall" fn add_config_future_transfer(this: usize, p: usize, club: usize, date: usize, fee: i32, wage: i32, years: i32) {
    let p = Staff(p);
    let club = Club(club);
    let mut offer_buf = [0u8; 0x44]; // the local TRANSFER_OFFER
    let mut contract_buf = [0u8; 0x50]; // the local STAFF_CONTRACT
    let offer = Offer(offer_buf.as_mut_ptr() as usize);
    let terms = Contract(contract_buf.as_mut_ptr() as usize);
    exe::new_transfer_offer(offer);
    exe::new_staff_contract(terms);
    let fee = if fee == -1 { p.value() as i32 } else { fee };
    let current = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    if exe::transfer_manager_get_offers_for_player(this, p, 0usize, 0) != 0 {
        covered!("r7_08_1 player already has an offer");
        show_error_box(0xa8d514, 0x6ce);
        exe::database_format_staff_name(p, 0xde1f64usize, 0x7d0, 1);
        show_error_box(0xa8d514, 0x6d0);
        exe::drop_transfer_offer(offer);
        return;
    }
    exe::transfer_offer_build_bid(offer, p, club, 0usize, fee as u32, (fee == 0) as u32, core::ptr::null_mut());
    offer.set_completion_timing((offer.completion_timing() & 0xf3) | 3);
    offer.set_fee(fee as usize);
    offer.set_job_type(0xb);
    exe::transfer_manager_add_transfer_offer(this, offer.addr() as *mut u8, core::ptr::null_mut());
    exe::staff_contract_set_to_desired_contract(terms, p, club, offer.slot_index() as i32, 2, 0xb, 0, 0);
    if wage == -1 {
        let finance = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        let cap = exe::finance_get_max_wage(finance, p, u32::MAX);
        if terms.wage() > cap {
            terms.set_wage(cap); // r7_08_1: the wage within the club's cap
        }
    } else {
        terms.set_wage(wage);
    }
    if terms.release_fee() != 0 {
        terms.set_release_fee(config_transfer_release_fee(fee) as usize);
    }
    let years = if (years as i8) < 1 { (exe::utils_random(4) as u8).wrapping_add(2) as i8 } else { years as i8 }; // r7_08_1: 2 to 5 years
    transfer_manager_assign_date(terms.addr() + contract::DATE_STARTED, date);
    let mut t = [0u32; 2];
    let end = exe::date_add_days(date, t.as_mut_ptr() as usize, (years as i16).wrapping_mul(365) as u16 as u32);
    transfer_manager_assign_date(terms.addr() + contract::CONTRACT_EXPIRES, end);
    exe::contract_manager_add_contract_offer(read_usize(G_CONTRACT_MANAGER), terms.addr() as *mut u8, offer.slot_index(), offer.serial(), 0xb, 0, 0, 1);
    let placed = read_usize(read_usize(this).wrapping_add(offer.slot_index().wrapping_mul(4)));
    exe::transfer_manager_add_future_transfer(this, placed, date as *mut [u32; 2]);
    covered!("r7_08_1 future transfer added");
    if fee == 0 && free_transfer_allowed(p) {
        covered!("r7_08_1 free transfer: the contract ends the day before");
        current.set_leaving_on_bosman(1);
        current.set_transfer_status(current.transfer_status() & 0xf7);
        let mut t = [0u32; 2];
        let day_before = exe::date_sub_days(date, t.as_mut_ptr() as usize, 1);
        transfer_manager_assign_date(current.addr() + contract::CONTRACT_EXPIRES, day_before);
    }
    exe::drop_transfer_offer(offer);
}

/// Comparer for `add_config_future_transfer`: the original only (it adds an offer, a contract offer and a future
/// transfer: it cannot run twice); the plan is checked on exit: a player without offers has one afterwards, one with
/// offers keeps the same count.
pub(crate) unsafe extern "thiscall" fn compare_add_config_future_transfer(this: usize, p: usize, club: usize, date: usize, fee: i32, wage: i32, years: i32) {
    let before = exe::transfer_manager_get_offers_for_player(this, p, 0usize, 0);
    original_fn::<unsafe extern "thiscall" fn(usize, usize, usize, usize, i32, i32, i32)>(IDX_ADD_CONFIG_FUTURE_TRANSFER)(this, p, club, date, fee, wage, years);
    let after = exe::transfer_manager_get_offers_for_player(this, p, 0usize, 0);
    let same = if before == 0 { after != 0 } else { after == before };
    SCOREBOARD.record(same, || format!("add_config_future_transfer(person {:#x}, club {:#x}) offers before={} after={}", read_usize(p), read_usize(club), before, after));
}

/// The person's name from a news item's name ids into `buf` (`exe::database_format_name_from_ids`, the size of `buf`,
/// mode `mode`: 1 in a body, 5 in a headline).
pub(crate) unsafe fn news_text_name_n<const N: usize>(ids: (u32, u32, u32), buf: &mut [u8; N], mode: u32, id: u32) {
    exe::database_format_name_from_ids(ids.0, ids.1, ids.2, buf.as_mut_ptr(), N as u32, mode, id);
}

/// Links the person's name in `buf` to the person (0x7d7) when the news item's names still match him
/// (`exe::database_staff_matches_names`).
pub(crate) unsafe fn news_text_link_name_n<const N: usize>(out: usize, buf: &[u8; N], id: u32, ids: (u32, u32, u32)) {
    let p = staff_at(id as i32 as isize);
    if exe::database_staff_matches_names(p, ids.0, ids.1, ids.2, 0usize) != 0 {
        exe::text_add_link(out, buf.as_ptr(), 0x7d7, p);
    }
}

/// The club of a news slot with its short name's address and gender (signed, as the templates take it).
pub(crate) unsafe fn news_text_club(id: u32) -> (usize, i32) {
    let c = club_at(id as i32 as isize);
    (c.addr() + club::SHORT_NAME, c.short_gender_name() as i8 as i32)
}

/// The template of the transfer delay request by the reason (slot 10 as a byte), for an exchange deal (slot 6 = 0x11,
/// "transfer to") or a plain one ("transfer from"); `None` leaves the text buffer as it was.
pub(crate) fn transfer_delay_template(exchange: bool, reason: u8) -> Option<usize> {
    if exchange {
        match reason {
            0 => Some(0xa994a4), // "... by a week."
            r if r & 5 != 0 => Some(0xa993b8), // "... no space in their squad for the exchanged player(s)."
            r if r & 0x23 != 0 => Some(0xa992ec), // "... too many staff employed."
            _ => None,
        }
    } else {
        match reason {
            0 => Some(0xa9924c), // "... by a week."
            3 => Some(0xa9917c), // "... cannot afford the transfer fee."
            4 => Some(0xa990a4), // "... not have enough space in their squad."
            0x22 => Some(0xa98fd8), // "... too many staff employed."
            _ => None,
        }
    }
}

/// The transfer manager's offer a news item points to: the offer at `index` in its offer array (the first one when
/// the index is not below the count); null when that place is empty.
pub(crate) unsafe fn news_offer_at(index: i32) -> Offer {
    let tm = read_usize(G_TRANSFER_MANAGER);
    let offers = read_usize(tm);
    let at = if index < read_i32(tm + 4) { offers.wrapping_add((index as usize).wrapping_mul(4)) } else { offers };
    Offer(read_usize(at))
}

/// Stores `value` in slot `k` of the news item for the current human manager (`exe::news_set_item_slot`, with the
/// news item's id at +0xd6 and the last argument `last`).
pub(crate) unsafe fn news_store_item_slot(news: usize, k: u32, value: u32, last: u32) {
    let human = scout_manager_current_human_manager();
    exe::news_set_item_slot(read_usize(G_NEWS), human, read_usize(news + news_item::ID), k, value, last);
}

/// The cash amount `value` as display text (unit 6) into a 100-byte buffer.
pub(crate) unsafe fn news_text_money_100(value: u32, buf: &mut [u8; 0x64]) {
    let amount = exe::cash_get_display_amount(&value, 6);
    exe::cash_format_money(buf.as_mut_ptr() as usize, 0x64, amount, 6);
}

/// The body template of a cancelled loan move by the reason (slot 6 as a byte) and whether the player's club is
/// managed by someone other than the current human (`other`); `None` leaves the text buffer as it was.
pub(crate) fn loan_cancelled_template(reason: u8, other: bool) -> Option<usize> {
    Some(match reason {
        4 if other => 0xa9cdc4, // "<club>'s <name> proposed loan move to <club 2> ... <club 3> do not have any space in their squad."
        4 => 0xa9cd04, // "<name> proposed loan move to <club 1> ... <club 2> do not have any space in their squad."
        9 if other => 0xa9cc44, // "<club>'s <name> proposed loan move to <club 2> ... the transfer deadline has passed."
        9 => 0xa9cbac, // "<name> proposed loan move to <club 1> ... the transfer deadline has passed."
        0x26 => 0xa9cae0, // "... cannot loan more than two players at one time."
        0x1e => 0xa9ca18, // "... has already loaned five players this season."
        0x25 => 0xa9c958, // "... have four players already on loan."
        0x1d => 0xa9c888, // "... loans between <competition> clubs are not allowed."
        0x1f => 0xa9c7c8, // "... he has played at least 5 games for <club 3>."
        _ => return None,
    })
}

/// The body template of a collapsed transfer by the reason (slot 7 as a word), the loan flag (slot 8 ≠ 0, reason 0xb
/// only), whether there is a seller (slot 0 ≠ −1) and whether the third club is the buyer (reasons 0x17 and 0x18).
pub(crate) fn offer_collapsed_template(reason: i16, loan: bool, seller: bool, third_is_buyer: bool) -> (usize, CollapsedArgs) {
    use CollapsedArgs::*;
    let pick = |with: (usize, CollapsedArgs), without: (usize, CollapsedArgs)| if seller { with } else { without };
    match reason {
        0xb if loan => pick((0xa9b52c, SBN), (0xa9b47c, BN)),
        0xb => pick((0xa9b6bc, SBN), (0xa9b608, BN)),
        0x24 => pick((0xa9b3bc, NS), (0xa9b328, N)),
        0x17 if third_is_buyer => pick((0xa9b25c, NS), (0xa9b1b8, N)),
        0x17 => (0xa9b0f0, NB),
        0x18 if third_is_buyer => pick((0xa9b020, NS), (0xa9af78, N)),
        0x18 => (0xa9aeac, NB),
        0x13 => pick((0xa9ade8, SB), (0xa9ad4c, B)),
        0xe => pick((0xa9ac44, SBN), (0xa9ab68, BN)),
        0x14 => pick((0xa9aa70, SBN), (0xa9a9a4, BN)),
        0x15 => pick((0xa9a8ac, SBN), (0xa9a7e0, BN)),
        0xc => (0xa9a6d8, SBN),
        0xd => (0xa9a5b4, SBNNation),
        0xf => (0xa9a4d0, BN),
        0x10 => (0xa9a3d4, SBN),
        0x11 => pick((0xa9a2e4, SBN), (0xa9a220, BN)),
        3 => pick((0xa9a138, SBB), (0xa99a70, B)),
        4 => pick((0xa9a028, SBB), (0xa99f44, BB)),
        0x22 => pick((0xa99e54, SBB), (0xa99d8c, BB)),
        5 | 0x23 => pick((if reason == 5 { 0xa99c7c } else { 0xa99b88 }, SBS), (0xa99a70, B)),
        _ => pick((0xa99ae8, SB), (0xa99a70, B)),
    }
}

/// The headline template of a collapsed transfer: a loan (slot 8 ≠ 0) "<name> loan to <buyer> cancelled"
/// (0xa99928); otherwise one of four by the buyer's id `b` and the person's id `p` (signed remainders, as the
/// original): b % 3 = p % 4 "<name> deal vetoed" (0xa99a40), b % 4 = p % 2 "<name> deal falls through" (0xa99a08),
/// b % 3 ≠ p % 2 "<name> move to <buyer> cancelled" (0xa99980), otherwise "<name> going nowhere" (0xa999d8).
pub(crate) fn offer_collapsed_headline(loan: bool, b: i32, p: i32) -> usize {
    if loan {
        0xa99928
    } else if b % 3 == p % 4 {
        0xa99a40
    } else if b % 4 == p % 2 {
        0xa99a08
    } else if b % 3 != p % 2 {
        0xa99980
    } else {
        0xa999d8
    }
}

/// The release fee a configured future transfer writes when the desired contract has one: the larger of the fee +
/// 250,000 and 1.5 × the fee (the x87 comparison: on a tie the 1.5 × side), truncated.
pub(crate) unsafe fn config_transfer_release_fee(fee: i32) -> i32 {
    let plus = fee.wrapping_add(250_000) as f64;
    let teams = fee as f64 * read_f64(rdata::F64_1_5);
    ftol(if plus <= teams { teams } else { plus })
}

/// The free transfer test of `add_config_future_transfer`, with the original's two contract lookups (both kept in
/// `G_CONTRACT_LOOKUP_RESULT`): a contract, its club, and the club's nation allows free transfers.
pub(crate) unsafe fn free_transfer_allowed(p: Staff) -> bool {
    let c = Contract(contract_of_staff_cached(p));
    if c.is_null() || transfer_manager_club_by_id(c.club()).is_null() {
        return false;
    }
    let c = Contract(contract_of_staff_cached(p));
    let club = if c.is_null() { Club(0) } else { transfer_manager_club_by_id(c.club()) };
    exe::nation_allows_free_transfers(club.nation().addr()) != 0
}

/// The argument pattern of a collapsed transfer template, by the clubs it names: the buyer `B` (slot 1), the seller
/// `S` (slot 0) and the third club `N` (slot 6), each as its short-name gender twice and its short name, with the
/// grammar marker 0x64 for the name. `SBN` with `Nation` adds two more markers and the buyer's nationality adjective.
#[derive(Clone, Copy)]
pub(crate) enum CollapsedArgs {
    /// 0x64, B, the name, B.
    B,
    /// 0x64, B, B, the name, B, B.
    BB,
    /// 0x64, B, N, the name, B, N.
    BN,
    /// 0x64, S, B, the name, S, B.
    SB,
    /// 0x64, S, B, B, the name, S, B, B.
    SBB,
    /// 0x64, S, B, S, the name, S, B, S.
    SBS,
    /// 0x64, S, B, N, the name, S, B, N.
    SBN,
    /// 0x64, S, B, N, 0x64, 0x64, the name, S, B, N, the adjective.
    SBNNation,
    /// N, 0x64, N, the name.
    N,
    /// N, 0x64, S, N, the name, S.
    NS,
    /// N, 0x64, B, N, the name, B.
    NB,
}

/// Submits a negotiated loan contract: the loan offer and the person's contract with the agreed share of the wage.
///
/// `TRANSFER_MANAGER::submit_loan_contract_offer(&offer)`: the person (`offer::TARGET_STAFF_ID`) and the club
/// (`offer::BUYER_CLUB_ID`); the loan negotiation item (`transfer_manager_fields::LOAN_NEGOTIATIONS`, a list of 0x50-byte
/// contracts: +0 the person's id, +4 the club's) of the two. With it and the person's contract (`exe::
/// contract_manager_get_contract`): the share of the wage the club pays = item +0xc × 100 / the contract's wage (+0xc),
/// as a signed byte, cut down to tens; then lowered by 10 while above 0 and the club's share (wage × share / 100) is
/// above the club's wage limit (`exe::finance_get_max_wage` with the person and -1); below 0 it is 0. The item's date
/// (+0x2d) becomes two weeks from today (`exe::date_add_weeks`) when it has passed or is less than 7 days away
/// (`exe::date_days_since`). Then a loan offer (`exe::transfer_offer_init_loan_offer`) and a contract from the current
/// one (`exe::staff_contract_init_from_current_contract` with the item's date, the share and the item's bytes +0x1c
/// and +0x1d), both added (`exe::transfer_manager_add_transfer_offer`, `exe::contract_manager_add_contract_offer` with
/// the offer's slot and serial, 0xb, 0, 1, 0), and the local offer destroyed. No item (or no list): the "Error" box at
/// line 0xb11; no contract: line 0xb1a; both mark the offer 0x10 and schedule it.
///
/// The original builds the offer and the contract in stack locals their constructors do not fill whole; the copy
/// starts them zeroed, as `make_loan_offer` does (the residue would go into the stored offer).
/// Original: `TRANSFER_MANAGER::submit_loan_contract_offer` (0x8c0f40, transfer_manager.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn transfer_manager_submit_loan_contract_offer(this: usize, offer_ref: usize) {
    let offer = Offer(read_usize(offer_ref));
    let person = staff_at((offer.target_staff_id() as i32) as isize);
    let club = club_at((offer.buyer_club_id() as i32) as isize);
    let loans = read_usize(this + transfer_manager_fields::LOAN_NEGOTIATIONS);
    let mut item = 0;
    if loans != 0 {
        llist_restart(Llist(loans));
        loop {
            let e = exe::llist_get_next(loans);
            if e == 0 || (read_i32(person.addr()) == read_i32(e) && read_i32(club.addr()) == read_i32(e + loan_negotiation::CLUB_ID)) {
                item = e;
                break;
            }
        }
    }
    if item == 0 {
        return loan_contract_submission_failed(this, offer.addr(), 0xb11);
    }
    let contracts = read_usize(G_CONTRACT_MANAGER);
    if exe::contract_manager_get_contract(contracts, person) == 0 {
        return loan_contract_submission_failed(this, offer.addr(), 0xb1a);
    }
    covered!("rxg_4 loan contract submitted");
    let wage = read_i32(exe::contract_manager_get_contract(contracts, person) + 0xc); // the contract's wage
    let raw = (read_i32(item + 0xc).wrapping_mul(100) / wage) as i8; // +0xc: the agreed amount
    let mut share = ((raw / 10) as u8).wrapping_mul(10) as i8;
    let limit = exe::finance_get_max_wage(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club), person, -1i32 as u32);
    while share > 0 && read_i32(exe::contract_manager_get_contract(contracts, person) + 0xc).wrapping_mul(share as i32) / 100 > limit {
        share = share.wrapping_sub(10); // rxg_4: ten points less
    }
    let share = share.max(0);
    let date = item + 0x2d; // the item's date (day +0x2d, year +0x2f)
    let today_day = read_i16(G_CURRENT_DATE);
    let today_year = read_u16(G_CURRENT_DATE + 2);
    let passed = today_year > read_u16(date + 2) || (today_year == read_u16(date + 2) && today_day > read_i16(date));
    if passed || exe::date_days_since(date, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE + 4)) < 7 {
        let mut later = [0u8; 8];
        let mut scratch = [0u8; 8];
        let r = exe::date_add_weeks(G_CURRENT_DATE, &mut later, 2);
        exe::date_operator_3d(date, scratch.as_mut_ptr() as usize, r);
    }
    let (b1d, b1c) = (read_i8(item + 0x1d) as i32 as u32, read_i8(item + 0x1c) as i32 as u32);
    let mut o = [0u8; 0x44];
    exe::new_transfer_offer(o.as_mut_ptr() as usize);
    exe::transfer_offer_init_loan_offer(o.as_mut_ptr(), person, club);
    let mut c = [0u8; 0x50];
    exe::new_staff_contract(c.as_mut_ptr() as usize);
    exe::staff_contract_init_from_current_contract(c.as_mut_ptr() as usize, person, club, date as u32, share as u8 as u32, b1c, b1d);
    exe::transfer_manager_add_transfer_offer(this, o.as_mut_ptr(), c.as_mut_ptr());
    let field = |k: usize| u32::from_le_bytes([o[k], o[k + 1], o[k + 2], o[k + 3]]);
    exe::contract_manager_add_contract_offer(contracts, c.as_mut_ptr(), field(offer::SLOT_INDEX) as usize, field(offer::SERIAL) as usize, 0xb, 0, 1, 0);
    exe::drop_transfer_offer(o.as_mut_ptr() as usize);
}

/// Comparer for `transfer_manager_submit_loan_contract_offer`: the original only (it adds the offer and the contract).
pub(crate) unsafe extern "thiscall" fn compare_transfer_manager_submit_loan_contract_offer(this: usize, offer_ref: usize) {
    original_fn::<unsafe extern "thiscall" fn(usize, usize)>(IDX_TRANSFER_MANAGER_SUBMIT_LOAN_CONTRACT_OFFER)(this, offer_ref)
}

/// The "Error" box of transfer_manager.cpp at `line`, the offer's status 0x10 and the offer scheduled
/// (`exe::transfer_manager_schedule_offer` with 1, 0): the failed submission.
pub(crate) unsafe fn loan_contract_submission_failed(this: usize, offer: usize, line: u32) {
    let offer = Offer(offer);
    show_error_at(TRANSFER_MANAGER_CPP, line);
    offer.set_status(0x10);
    exe::transfer_manager_schedule_offer(this, offer, 1, 0);
}
