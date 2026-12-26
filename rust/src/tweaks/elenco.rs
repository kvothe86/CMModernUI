//! `squad_guard` (nosso padrão: ligado com tweaks.cfg; `squad_guard = off` desliga): a mesma pessoa nunca duas vezes no
//! elenco de um clube (as 50 vagas de clube+0xd7). As duas rotinas do jogo que põem alguém num elenco,
//! `database_add_staff_to_club` (0x53bd10, cdecl de 6) e `player_regen_sign_for_club` (0x7a6f10, stdcall de 2), só
//! procuram a primeira vaga vazia; a que tira (0x53c190) apaga só a primeira cópia. Com um caminho que põe de novo quem já
//! está (a troca entre o time principal e o B com jogador emprestado, 0x4cbd20, chamada pela avaliação de elenco
//! 0x83cb40 a cada 1 a 3 meses), as cópias se acumulam até a escalação automática (0x6dbc50) pôr a mesma pessoa em duas
//! posições: a caixa "match_man.cpp 1225". A proteção:
//! - depois de cada uma das duas rotinas, apaga as cópias repetidas da pessoa naquele clube (a rotina faz todo o resto);
//! - antes de cada escalação automática, limpa o elenco do clube;
//! - ao carregar um save, limpa todos os elencos (os saves que já têm cópias).
//! Cada limpeza vai para o tweaks.log com o clube, a pessoa e quem chamou.
//! ponytail: a vaga apagada fica vazia no meio do elenco, como a que o jogo deixa ao dispensar alguém.

use super::*;




/// Um ponteiro de pessoa de verdade: dentro da tabela das pessoas ([0xae23bc], 110 bytes cada, [0xae2364] pessoas), no
/// começo de um registro (durante a carga do banco, os elencos ainda têm ids e −1).
pub(crate) unsafe fn pessoa_valida(p: usize) -> bool {
    let (base, n) = (d(0xae23bc), d(0xae2364));
    base != 0 && n < 2_000_000 && p >= base && p < base + 110 * n && (p - base) % 110 == 0
}

/// Apaga as cópias repetidas de `pessoa` no elenco de `clube` (fica a primeira); quantas apagou.
pub(crate) unsafe fn limpar(clube: usize, pessoa: usize, onde: &str) -> usize {
    if clube < 0x10000 || !pessoa_valida(pessoa) {
        return 0;
    }
    let mut achou = false;
    let mut apagou = 0;
    for j in 0..50 {
        let a = clube + 0xd7 + 4 * j;
        if d(a) == pessoa {
            if achou {
                core::ptr::write_unaligned(a as *mut usize, 0);
                apagou += 1;
            }
            achou = true;
        }
    }
    if apagou > 0 {
        registro::linha(&format!("squad guard: removed {} repeated cop{} of person {} from club {} {} ({}, {})",
            apagou, if apagou == 1 { "y" } else { "ies" }, d(pessoa), d(clube), nome(clube), onde, data_do_jogo()));
    }
    apagou
}

/// Limpa o elenco inteiro de um clube.
pub(crate) unsafe fn limpar_clube(clube: usize, onde: &str) {
    if !crate::options::on(crate::options::Opt::SquadGuard) || clube < 0x10000 {
        return;
    }
    for j in 0..50 {
        let p = d(clube + 0xd7 + 4 * j);
        if p != 0 {
            limpar(clube, p, onde);
        }
    }
}

/// Depois da carga de um save: todos os elencos.
pub(crate) unsafe fn carregou() {
    if !crate::options::on(crate::options::Opt::SquadGuard) {
        return;
    }
    let (base, n) = (d(0xae23b4), d(0xae235c));
    if base == 0 || n > 100_000 {
        return;
    }
    for k in 0..n {
        limpar_clube(base + 0x245 * k, "save loaded");
    }
}

/// `manage_any_team`: the "National teams" item of the Select Team screen's nation chooser. A stand-in nation (only
/// the name at +4); the screen's list compares the nation shown with its address.
static mut SELECOES: [u8; 0x200] = [0; 0x200];
pub(crate) unsafe fn selecoes() -> usize {
    let a = core::ptr::addr_of_mut!(SELECOES) as usize;
    let name = c"National teams".to_bytes_with_nul();
    core::ptr::copy_nonoverlapping(name.as_ptr(), (a + 4) as *mut u8, name.len());
    a
}
