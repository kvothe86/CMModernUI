//! The rules of CM0102 Rust Tweaks (lucastmpacheco, MIT), inside the game: each part is one of the game options, and the
//! game's routines call them where the tweak used to sit on top. The numbers come from the `tweaks.cfg` next to the game
//! when there is one, over the ones built in; whether a part is on is the options' business only.
#![allow(dead_code, unused_imports, static_mut_refs, clippy::all)]

pub(crate) mod cinzentos;
pub(crate) mod disputa;
pub(crate) mod efetivar;
pub(crate) mod elenco;
pub(crate) mod fornada;
pub(crate) mod idades;
pub(crate) mod inativos;
pub(crate) mod mercado;
pub(crate) mod nomes;
pub(crate) mod ofertas;
pub(crate) mod publico;
pub(crate) mod regras;

pub(crate) use crate::registro;
pub(crate) use disputa::*;
pub(crate) use idades::{IDADES, IDADE_MIN};
pub(crate) use regras::*;

/// Young players seen by the contest (the log's count).
pub(crate) static JOVENS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

pub(crate) unsafe fn d(a: usize) -> usize {
    core::ptr::read_unaligned(a as *const usize)
}
pub(crate) unsafe fn w(a: usize) -> i16 {
    core::ptr::read_unaligned(a as *const i16)
}
pub(crate) unsafe fn b(a: usize) -> i8 {
    *(a as *const i8)
}
/// The game's own draw, 0..n.
pub(crate) unsafe fn sorteio(n: i32) -> i32 {
    let f: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(0x90cfc0usize);
    f(n)
}

/// Every part on: the options switch them, not the file.
const ALL_ON: &str = "ages = custom\nages_out_of_game = table\nretire_idle_players = 1\nrule = new\nunattached = only_if_no_room\n\
regen_names = own\ngrey_players = squad\ngrey_players_template = level\ngrey_signing = 1\nintake = 1\nretire_day = original\n\
attendance = on\nstadium = off\nloans = on\n";

/// The built-in numbers, then the file's, then every part on.
pub(crate) fn cfg_text() -> String {
    let file = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).and_then(std::fs::read).unwrap_or_default();
    // log: the tweak writes files of its own for study, one line per match; only when the file next to the game asks
    format!("{}\nlog = 0\n{}\n{}", include_str!("tweaks.cfg"), String::from_utf8_lossy(&file), ALL_ON)
}

/// Reads the numbers, before anything of the game runs.
pub(crate) fn load() {
    unsafe {
        let r = ler_regras();
        REGRAS = r;
        cinzentos::ESPALHAR = r.cinzentos_espalhar;
        cinzentos::SURPRESA = (r.cinzentos_surpresa, r.cinzentos_surpresa_min, r.cinzentos_surpresa_max);
        cinzentos::MOLDE = true;
        nomes::MINIMO = r.nomes_minimo;
        fornada::F = fornada::ler();
        efetivar::ler();
        publico::P = publico::ler();
        mercado::C = mercado::ler_cfg(mercado::C);
    }
}

#[cfg(test)]
#[test]
fn built_in_numbers() {
    load();
    unsafe {
        assert!(REGRAS.novo && REGRAS.idades && REGRAS.idade_max_disputa == 18 && nomes::MINIMO == 20);
        assert!(cinzentos::SURPRESA == (2, 15, 35) && fornada::F.ligada && fornada::F.por_clube == 3);
        assert!(mercado::C.vontade_pedido == 2.75 && mercado::C.pedido_div == 3 && mercado::ligado());
    }
}
