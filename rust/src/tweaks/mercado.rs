//! Mercado (1.5): os empréstimos e a verba. As chaves do `tweaks.cfg` (docs/EMPRESTIMOS.md §5): `loans` (on/off) e as
//! `loan_*`, `budget_caps`. Sem tweaks.cfg nada muda; com ele, a chave ausente é a nossa regra (08/11, Lucas).
//! Nas carreiras de medição (`TWEAKS_ESTUDO=1`), `TWEAKS_MERCADO` no ambiente ("chave=valor;...", os nomes de estudo
//! abaixo) passa por cima do cfg. Ver docs/MERCADO.md e o mapa do mercado do projeto CM0102 (MAPA_MERCADO.md).
//! - `jovem_aceita=1` (item 1): o dono da IA empresta o jovem sem espaço (idade ≤ `jovem_idade`, PA − CA ≥ `jovem_gap`,
//!   estatuto 4 a 7) a quem tem reputação ≥ `jovem_rep` × a do jogador (a 0x84af00 recusava: "not_listed").
//! - `jovem_treino=n` (item 1): o dono só empresta esse jovem a um clube com treino (+0x7f) ≥ o dele + n (recusa os outros,
//!   mesmo listados).
//! - `jovem_lista=1` (item 1): depois de cada avaliação do elenco (0x83cb40, chamada em 0x83a763), o mesmo jovem entra na
//!   lista de empréstimos (bit 2 de contrato+0x4e); a avaliação apaga as marcas a cada vez, então é refeito a cada vez.
//! - `destaque=F` (item 2): a vontade (0x846920) de ir para um clube com reputação ≥ a do atual + `destaque_dif`, de quem
//!   é titular (estatuto 1 a 3) e não tem queixa, vezes F (no original o bônus de reputação só vem com queixa).
//! - `lance=1` (item 3a): o sorteio do lance (0x84a69e) contra reputação + 1000, não 2 × reputação + 1000.
//! - `teto_meio=1` (item 3b): Alemanha, França, Escócia e Holanda: 50% da verba acima de 17,5 milhões, não 25%.
//! - `chave_preco=F` (item 4): o preço pedido (0x4d1600) do titular (estatuto 1 e 2) de clube da IA com reputação ≥
//!   `chave_rep`, vezes F.
//! - `negocio=k` (item 13): a verba (0x598800) vezes 1 + (Business − 10,5) × k, quando positiva (Business 20 com k = 0,03:
//!   × 1,29; Business 1: × 0,72); sem presidente, nada muda. No original o Business só entra na reserva de folha.
//! - `fix_clausula=1` (correção 8): a multa acima de 2,5 milhões vira (e − 2,5M) × 0,21 + 2,5M (0x86165b).
//! - `fix_workrate=1` (correção 10): o empréstimo da lista de reservas compara a reputação mundial (+0xd), não o byte +0x44.
//! Empréstimos, a proposta do Lucas (12/11): o dono empresta quem sobra, o jovem vai para onde joga, a volta para casa.
//! - `emp_regra=1` (A): a decisão do dono da IA num empréstimo (0x84af00) vira: estatuto 1 (Key) nunca; o jogador precisa
//!   ficar entre os `vaga_jovem` (até `idade_rodagem` anos) ou `vaga_outros` primeiros da linha dele no clube que pede
//!   (minutos); o jovem vai se o treino do destino for ≥ o do dono − `treino_folga`; o titular (2) só com `cobertura_min`
//!   jogadores da mesma linha com CA ≥ `cobertura_ratio` × o dele; rotação e reserva (3 a 7) com `cobertura_reserva`; o
//!   jovem não titular sem cobertura. Volta para casa (o destino é da nação do jogador, o dono não): cobertura − 1, sem o treino.
//! - `lista_emp=1` (B): depois de cada avaliação do elenco, quem a regra A emprestaria entra na lista de empréstimos (sem
//!   olhar o destino), e assim vira candidato nas listas de procura dos outros clubes.
//! - `vontade_pedido=x` (B): o limiar de vontade do pedido de empréstimo da IA (0x8427f0, original 3,5).
//! - `pedido_div=n` (B): o sorteio do pedido de empréstimo (0x84aaf9) contra reputação / (2,5 × 2^n) (original n = 2: / 10).
//! - `fator_casa=F` (C): a vontade de ir emprestado a um clube da nação dele, estando fora dela, vezes F.
//! - `fator_minutos=F`: a vontade de ir emprestado a um clube onde ele fica entre os 2 primeiros da linha, vezes F.
//! - `insatisfacao=n` (D): numa decisão de verdade (não nas previsões em massa), o empréstimo recusado de um titular (1, 2)
//!   para um clube com reputação ≥ a do dono + `insat_dif`: felicidade do contrato (+0x3d) − n.
//! - `sem_teto_nacao=1`: a verba sem o freio por nação (0x599307: o passo 15 da 0x598800 é pulado para todas).
//! - `procura_jovem=F` (E): na escolha do alvo de uma vaga de empréstimo (0x83f3a0), o jovem (até `idade_rodagem`) que
//!   ficaria entre os `vaga_jovem` primeiros da linha no clube que procura, e que vai para casa ou para um treino ≥ o do
//!   dono − `treino_folga`, tem a nota final × F (o sorteio 92 + sorteio(17) em 0x840610 passa por aqui).
//! - `elenco_min=n`: com as regras A/B, o dono não empresta (nem lista) se tem n jogadores ou menos no clube.
//! Transferências (12/11, o feeling do Lucas: artilheiro, jovem que estourou, titular de seleção e nota média fazem crescer):
//! - `dest_rep=n` (T1): a cada partida (0x6d26b0, chamada em 0x6d2112), depois da original, quem se destaca na temporada
//!   ganha n × pontos × (1 − rep/10000) nas reputações atual e em casa (a mundial, a metade), até o teto da habilidade
//!   (CA × 50 + 2500; a mundial + 1250), sem o teto da liga. Os pontos (`destaque`), cada um de 0 a 2, com ao menos
//!   `dest_jogos` jogos: a nota média (7,5 = 1, 8 = 2), os gols de liga por jogo (0,6 = 1, 0,9 = 2), os jogos como
//!   titular pela seleção (3 = 1, 6 = 2) e, até 21 anos, o CA ganho na temporada (10 = 1, 20 = 2).
//! - `dest_procura=F` (T2): na escolha do alvo de uma vaga (0x83f3a0, o sorteio em 0x840610), o candidato com 1 ponto ou
//!   mais tem a nota × F (transferência e empréstimo).
//! ponytail: chaves de estudo por variável de ambiente; viram chaves do tweaks.cfg quando o Lucas decidir quais ficam.

use super::*;

#[derive(Clone, Copy)]
pub(crate) struct M {
    jovem_aceita: bool,
    jovem_lista: bool,
    jovem_idade: i32,
    jovem_gap: i32,
    jovem_rep: f64,
    destaque: f64,
    destaque_dif: i32,
    lance: bool,
    teto_meio: bool,
    chave_preco: f64,
    chave_rep: i32,
    fix_clausula: bool,
    fix_workrate: bool,
    negocio: f64,
    jovem_treino: i32,
    emp_regra: bool,
    lista_emp: bool,
    idade_rodagem: i32,
    vaga_jovem: i32,
    vaga_outros: i32,
    treino_folga: i32,
    cobertura_min: i32,
    cobertura_reserva: i32,
    cobertura_ratio: f64,
    pub(crate) vontade_pedido: f64,
    pub(crate) pedido_div: i32,
    fator_casa: f64,
    fator_minutos: f64,
    insatisfacao: i32,
    insat_dif: i32,
    sem_teto_nacao: bool,
    procura_jovem: f64,
    elenco_min: i32,
    dest_rep: f64,
    dest_procura: f64,
    dest_jogos: i32,
    dest_min: f64,
    porta: f64,
    cont_dev: f64,
    cont_europa: f64,
    lista_verba: f64,
    lista_teto: f64,
    estr_usa: i32,
    estr_bra: i32,
    estr_jogo: bool,
    estr_custo: f64,
    estr_banco: f64,
    estr_folga: i32,
    estr_emp: bool,
    /// loan_list = spare (B): só entra na lista quem sobra no próprio clube (rotação para baixo e fora dos SOBRA primeiros
    /// da linha); any = a regra B de antes (quem a regra A emprestaria).
    lista_sobra: bool,
    /// loan_level (A): o adulto só vai para um clube com reputação ≥ isso × a reputação em casa dele (0 = sem a regra).
    emp_nivel: f64,
    /// loan_listed_willing: o listado para empréstimo pelo próprio clube aceita ir para o destino que passa pelo nível
    /// (`loan_level`, também o jovem) e, o jovem que não volta para casa, pela margem de treino (`vontade_emprestimo`).
    emp_listado: bool,
}

pub(crate) static mut C: M = M { jovem_aceita: false, jovem_lista: false, jovem_idade: 21, jovem_gap: 30, jovem_rep: 0.75, destaque: 1.0,
    destaque_dif: 1500, lance: false, teto_meio: false, chave_preco: 1.0, chave_rep: 6500, fix_clausula: false, fix_workrate: false, negocio: 0.0, jovem_treino: -99,
    emp_regra: false, lista_emp: false, idade_rodagem: 21, vaga_jovem: 2, vaga_outros: 2, treino_folga: 3, cobertura_min: 2,
    cobertura_reserva: 1, cobertura_ratio: 0.9, vontade_pedido: 3.5, pedido_div: 2, fator_casa: 1.0, fator_minutos: 1.0,
    insatisfacao: 0, insat_dif: 1000, sem_teto_nacao: false, procura_jovem: 1.0, elenco_min: 0, dest_rep: 0.0, dest_procura: 1.0, dest_jogos: 8, dest_min: 1.0, porta: 3.15, cont_dev: 0.2, cont_europa: 0.4, lista_verba: 0.0, lista_teto: 0.0, estr_usa: 0, estr_bra: 0,
    estr_jogo: false, estr_custo: 0.25, estr_banco: 0.25, estr_folga: 1, estr_emp: false, lista_sobra: false, emp_nivel: 0.0, emp_listado: false };
/// A vontade dada ao listado que passa (`loan_listed_willing`): a do pedido da IA no original (0x8427f0), acima da porta
/// da escolha do alvo (3,15) e da recusa "não tem intenção de ir" (< 1).
const VONTADE_LISTADO: f64 = 3.5;
static PROCURADOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static EMP_ACEITOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static EMP_RECUSADOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static INSATISFEITOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static LISTADOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static ACEITOS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

unsafe fn contrato(jogador: usize, clube: usize) -> usize {
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> usize = core::mem::transmute(0x4cf5f0usize);
    f(d(0xae1050), jogador, clube)
}

unsafe fn humano(clube: usize) -> bool {
    let f: unsafe extern "C" fn(usize, u32, u32, usize, u32) -> u32 = core::mem::transmute(0x600a50usize);
    f(clube, 0, 1, 0, 0) != 0
}

/// O jovem sem espaço do item 1, no contrato `k` com `clube`.
unsafe fn jovem(jogador: usize, clube: usize, k: usize) -> bool {
    let ficha = d(jogador + 0x61);
    k != 0 && ficha != 0 && d(jogador + 0x39) == clube && *((k + 0x35) as *const u8) & 0x3f == 2
        && (b(jogador + 0x18) as i32) <= C.jovem_idade && (w(ficha + 7) - w(ficha + 5)) as i32 >= C.jovem_gap
        && (4..=7).contains(&(*((k + 0x4f) as *const u8) >> 4))
}

const LINHAS: [&[usize]; 4] = [&[0xf], &[0x10, 0x11, 0x16], &[0x12, 0x13, 0x14], &[0x15]];

/// A melhor nota da ficha numa linha (goleiro, defesa, meio, ataque).
unsafe fn nota_linha(ficha: usize, l: usize) -> i32 {
    LINHAS[l].iter().map(|&o| b(ficha + o) as i32).max().unwrap_or(0)
}

/// A linha do jogador: a de nota mais alta.
unsafe fn linha(ficha: usize) -> usize {
    (0..4).max_by_key(|&l| (nota_linha(ficha, l), l)).unwrap_or(2)
}

/// Local patch: the player is on `clube`'s loan list (contract +0x4e bit 2).
unsafe fn listado(q: usize, clube: usize) -> bool {
    let k = contrato(q, clube);
    k != 0 && *((k + 0x4e) as *const u8) & 2 != 0
}

/// Os CA dos jogadores do elenco de `clube` (só os que estão nele agora) que jogam na linha `l` (nota ≥ 15), menos `fora`.
/// `ficam`: only those not on the loan list (listed teammates covered for each other, so a
/// big squad listed nearly everyone).
unsafe fn da_linha(clube: usize, l: usize, fora: usize, ficam: bool) -> Vec<i32> {
    (0..50).map(|j| d(clube + 0xd7 + 4 * j))
        .filter(|&q| q != fora && super::elenco::pessoa_valida(q) && d(q + 0x39) == clube && d(q + 0x61) != 0)
        .filter(|&q| !ficam || !listado(q, clube))
        .filter(|&q| nota_linha(d(q + 0x61), l) >= 15)
        .map(|q| w(d(q + 0x61) + 5) as i32).collect()
}

/// Quantos do elenco do dono cobrem o jogador: mesma linha, CA ≥ `cobertura_ratio` × o dele.
unsafe fn cobertura(clube: usize, p: usize) -> i32 {
    let f = d(p + 0x61);
    let ca = w(f + 5) as f64;
    da_linha(clube, linha(f), p, true).iter().filter(|&&c| c as f64 >= C.cobertura_ratio * ca).count() as i32
}

/// O posto que o jogador teria na linha dele no `clube` (1 = o melhor).
unsafe fn posto(clube: usize, p: usize) -> i32 {
    let f = d(p + 0x61);
    let ca = w(f + 5) as i32;
    1 + da_linha(clube, linha(f), p, false).iter().filter(|&&c| c > ca).count() as i32
}

/// O id da nação (o campo pode ser ponteiro para o registro, cujo +0 é o id).
unsafe fn nacao(x: usize) -> usize {
    if x < 0x10000 { x } else { d(x) }
}

/// Volta para casa: o destino é da nação do jogador e o dono não.
unsafe fn volta_para_casa(p: usize, dono: usize, destino: usize) -> bool {
    let n = nacao(d(p + 0x1a));
    n != 0 && nacao(d(destino + 0x53)) == n && nacao(d(dono + 0x53)) != n
}

/// Os primeiros da linha que o dono nunca põe na lista (goleiro, defesa, meio, ataque): os titulares e um a mais.
const SOBRA: [i32; 4] = [2, 5, 5, 3];

/// Os primeiros do elenco inteiro, pelo CA, que o dono nunca põe na lista: o time de jogo (11 titulares e 9 no banco, o
/// limite das regras recentes).
const TIME_DE_JOGO: i32 = 20;

/// loan_list = spare: o jogador sobra no próprio clube? Rotação ou abaixo (estatuto 3 a 7), fora dos SOBRA primeiros da
/// linha dele no dono e fora dos TIME_DE_JOGO melhores do elenco inteiro (relato do fórum de 25/11: no clube grande, o
/// sexto meio pelo CA, como o Tchouaméni no Real Madrid, saía como sobra da linha, mas está no banco de qualquer jogo).
unsafe fn sobra(dono: usize, p: usize, k: usize) -> bool {
    let st = (*((k + 0x4f) as *const u8) >> 4) as i32;
    if st < 3 || posto(dono, p) <= SOBRA[linha(d(p + 0x61))] {
        return false;
    }
    let ca = w(d(p + 0x61) + 5) as i32;
    let acima = (0..50).map(|j| d(dono + 0xd7 + 4 * j))
        .filter(|&q| q != p && super::elenco::pessoa_valida(q) && d(q + 0x39) == dono && d(q + 0x61) != 0)
        .filter(|&q| w(d(q + 0x61) + 5) as i32 > ca)
        .count() as i32;
    acima >= TIME_DE_JOGO
}

/// A regra A sem o destino: o dono da IA aceitaria emprestar este jogador (contrato `k`)? `casa` relaxa a cobertura.
unsafe fn emprestavel(dono: usize, p: usize, k: usize, casa: bool) -> bool {
    let st = (*((k + 0x4f) as *const u8) >> 4) as i32;
    if st <= 1 {
        return false;
    }
    // elenco_min: o dono não empresta se ficar com menos jogadores que isso (os que estão no clube agora)
    if C.elenco_min > 0 && (0..50).map(|j| d(dono + 0xd7 + 4 * j))
        .filter(|&q| super::elenco::pessoa_valida(q) && d(q + 0x39) == dono && d(q + 0x61) != 0 && !listado(q, dono))
        .count() as i32 <= C.elenco_min {
        return false;
    }
    let jovem = (b(p + 0x18) as i32) <= C.idade_rodagem;
    let mut precisa = if st == 2 { C.cobertura_min } else if jovem { 0 } else { C.cobertura_reserva };
    if casa {
        precisa = (precisa - 1).max(0);
    }
    precisa == 0 || cobertura(dono, p) >= precisa
}

/// As decisões da regra A quando o dono é um clube grande: não emprestável (estatuto, piso, cobertura), sem lugar no
/// destino, treino, nível, aceita.
static GRANDE_MOTIVO: [core::sync::atomic::AtomicU32; 5] = [const { core::sync::atomic::AtomicU32::new(0) }; 5];

/// A regra A inteira, para o empréstimo de `p` de `dono` (IA) para `destino`: Some(0) aceita, Some(2) recusa, None = não se aplica.
unsafe fn regra_a(dono: usize, p: usize, destino: usize) -> Option<u8> {
    let k = contrato(p, dono);
    if k == 0 || d(p + 0x61) == 0 || d(p + 0x39) != dono || *((k + 0x35) as *const u8) & 0x3f != 2 || *((k + 0x49) as *const u8) != 0
        || contrato(p, destino) != 0 {
        return None;
    }
    let casa = volta_para_casa(p, dono, destino);
    let jovem = (b(p + 0x18) as i32) <= C.idade_rodagem;
    // estudo (25/11): o motivo de cada recusa quando o dono é um clube grande (reputação 9000+)
    let grande = w(dono + 0x80) >= 9000;
    let conta = |i: usize| if grande { GRANDE_MOTIVO[i].fetch_add(1, core::sync::atomic::Ordering::Relaxed); };
    if !emprestavel(dono, p, k, casa) {
        conta(0);
        return Some(2);
    }
    if posto(destino, p) > if jovem { C.vaga_jovem } else { C.vaga_outros } {
        conta(1);
        return Some(2);
    }
    if jovem && !casa && (b(destino + 0x7f) as i32) < b(dono + 0x7f) as i32 - C.treino_folga {
        conta(2);
        return Some(2);
    }
    // loan_level: o adulto não desce para um clube muito menor que ele (a reputação do clube contra a dele em casa)
    if !jovem && C.emp_nivel > 0.0 && (w(destino + 0x80) as f64) < C.emp_nivel * w(d(p + 0x61) + 0xb) as f64 {
        conta(3);
        return Some(2);
    }
    conta(4);
    Some(0)
}


/// A 0x84af00 (stdcall, ret 0x20) fora das carreiras de medição: a original e, num empréstimo, a regra do dono.
pub(crate) unsafe fn decisao(vendedor: usize, jogador: usize, comprador: usize, emprestimo: u32, r: u8, previsao: bool) -> u8 {
    prever_emprestimo(vendedor, jogador, comprador, emprestimo, r, if previsao { 0x8435c3 } else { 0 })
}
























/// `r`: the draw of the candidate's final score.
pub(crate) unsafe fn nota_sorteio(r: i32, p: usize, vaga: usize, clube: usize) -> i32 {
    if p < 0x10000 || vaga < 0x10000 || clube < 0x10000 || d(p + 0x61) == 0 {
        return r;
    }
    let mut f = 1.0;
    // E: o jovem que jogaria ali, numa vaga de empréstimo
    let dono = d(p + 0x39);
    if C.procura_jovem != 1.0 && *((vaga + 0x24) as *const u8) & 1 != 0 && (b(p + 0x18) as i32) <= C.idade_rodagem && dono >= 0x10000
        && dono != clube && posto(clube, p) <= C.vaga_jovem
        && (volta_para_casa(p, dono, clube) || (b(clube + 0x7f) as i32) >= b(dono + 0x7f) as i32 - C.treino_folga) {
        PROCURADOS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        f *= C.procura_jovem;
    }
    if f == 1.0 { r } else { ((92 + r) as f64 * f) as i32 - 92 }
}

/// Chamada pelo embrulho do estudo na 0x84af00: `quem` é o endereço da chamada (as previsões em massa das listas de procura
/// são 0x8435c3, 0x84049c e 0x8405a2; as outras são decisões de verdade).
pub(crate) unsafe fn prever_emprestimo(vendedor: usize, jogador: usize, comprador: usize, emprestimo: u32, r: u8, quem: usize) -> u8 {
    use core::sync::atomic::Ordering::Relaxed;
    let r = prever(vendedor, jogador, comprador, emprestimo, r);
    if !C.emp_regra || emprestimo as u8 == 0 || vendedor < 0x10000 || comprador < 0x10000 || vendedor == comprador
        || d(vendedor + 0xcf) == jogador || humano(vendedor) {
        return r;
    }
    let novo = regra_a(vendedor, jogador, comprador).unwrap_or(r);
    if !matches!(quem, 0x8435c3 | 0x84049c | 0x8405a2) {
        if novo == 0 { EMP_ACEITOS.fetch_add(1, Relaxed); } else { EMP_RECUSADOS.fetch_add(1, Relaxed); }
        // D: o titular que queria ir para um clube maior e o dono não deixou
        if novo == 2 && C.insatisfacao > 0 && w(comprador + 0x80) as i32 >= w(vendedor + 0x80) as i32 + C.insat_dif {
            let k = contrato(jogador, vendedor);
            if k != 0 && (1..=2).contains(&(*((k + 0x4f) as *const u8) >> 4)) {
                let h = (*((k + 0x3d) as *const i8) as i32 - C.insatisfacao).max(-100);
                *((k + 0x3d) as *mut i8) = h as i8;
                INSATISFEITOS.fetch_add(1, Relaxed);
            }
        }
    }
    novo
}

/// Chamada pelo embrulho do estudo na 0x84af00, logo depois da original (0 aceita, 1 negocia, 2 recusa).
pub(crate) unsafe fn prever(vendedor: usize, jogador: usize, comprador: usize, emprestimo: u32, r: u8) -> u8 {
    if !(C.jovem_aceita || C.jovem_treino > -99) || emprestimo as u8 == 0 || vendedor == 0 || comprador < 0x10000 || vendedor == comprador
        || d(vendedor + 0xcf) == jogador || humano(vendedor) {
        return r;
    }
    let k = contrato(jogador, vendedor);
    if !jovem(jogador, vendedor, k) {
        return r;
    }
    // jovem_treino: o jovem só vai para um clube com treino (+0x7f) ≥ o do dono + a folga (pode ser negativa)
    if C.jovem_treino > -99 && (b(comprador + 0x7f) as i32) < b(vendedor + 0x7f) as i32 + C.jovem_treino {
        return 2;
    }
    if C.jovem_aceita && r == 2 && contrato(jogador, comprador) == 0
        && w(comprador + 0x80) as f64 >= C.jovem_rep * w(d(jogador + 0x61) + 0xb) as f64 {
        ACEITOS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        return 0;
    }
    r
}



/// { 0x83cb40 } `assess_club_squad(this, entrada, clube, daily, reset)`, thiscall, ret 0x10, embrulhada na chamada de 0x83a763.
pub(crate) unsafe fn avaliar(clube: usize) {
    if clube < 0x10000 || humano(clube) {
        return;
    }
    // (the weakest first: cover now counts only who stays, so the order decides who goes)
    let mut elenco: Vec<usize> = (0..50).map(|j| d(clube + 0xd7 + 4 * j))
        .filter(|&p| super::elenco::pessoa_valida(p) && d(p + 0x61) != 0).collect();
    elenco.sort_by_key(|&p| w(d(p + 0x61) + 5));
    for p in elenco {
        let k = contrato(p, clube);
        if k == 0 || *((k + 0x4e) as *const u8) & 2 != 0 {
            continue;
        }
        let lista = (C.jovem_lista && jovem(p, clube, k)) || (C.lista_emp && d(p + 0x61) != 0 && d(p + 0x39) == clube
            && *((k + 0x35) as *const u8) & 0x3f == 2 && *((k + 0x49) as *const u8) == 0 && emprestavel(clube, p, k, false)
            && (!C.lista_sobra || sobra(clube, p, k)));
        if lista {
            *((k + 0x4e) as *mut u8) |= 2;
            LISTADOS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// { 0x846920 } `staff_interest_in_joining_club(this, pessoa, clube, salário, empréstimo, estatuto, &motivos)`, thiscall, st0.
pub(crate) unsafe fn vontade(mut v: f64, pessoa: usize, clube: usize, emp: u32) -> f64 {
    if v <= 0.0 || pessoa == 0 || clube < 0x10000 || d(pessoa + 0x61) == 0 {
        return v;
    }
    if emp as u8 != 0 {
        let atual = d(pessoa + 0x39);
        if C.fator_casa != 1.0 && atual >= 0x10000 && volta_para_casa(pessoa, atual, clube) {
            v *= C.fator_casa;
        }
        if C.fator_minutos != 1.0 && posto(clube, pessoa) <= 2 {
            v *= C.fator_minutos;
        }
        if C.emp_listado && v < VONTADE_LISTADO && listado_aceita(pessoa, atual, clube) {
            v = VONTADE_LISTADO;
        }
        return v;
    }
    if C.destaque == 1.0 {
        return v;
    }
    let atual = d(pessoa + 0x39);
    if atual < 0x10000 || atual == clube || (w(clube + 0x80) as i32) < w(atual + 0x80) as i32 + C.destaque_dif {
        return v;
    }
    let k = contrato(pessoa, atual);
    if k == 0 || !(1..=3).contains(&(*((k + 0x4f) as *const u8) >> 4)) || *((k + 0x45) as *const u8) & 0x10 != 0 {
        return v;
    }
    v * C.destaque
}

/// `loan_listed_willing`: o jogador listado para empréstimo (0x544590) pelo clube dele, para outro clube com reputação ≥
/// `loan_level` × a reputação dele em casa (o jovem também) e, o jovem que não volta para casa, com o treino ≥ o do dono
/// − `loan_training_margin`. O zero do original (transferência futura, aposentadoria, vetos) fica: só chega aqui v > 0.
unsafe fn listado_aceita(p: usize, dono: usize, clube: usize) -> bool {
    if dono < 0x10000 || dono == clube {
        return false;
    }
    let listado: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(0x544590usize);
    if listado(p, 0) == 0 {
        return false;
    }
    if (w(clube + 0x80) as f64) < C.emp_nivel * w(d(p + 0x61) + 0xb) as f64 {
        return false;
    }
    let jovem = (b(p + 0x18) as i32) <= C.idade_rodagem;
    !jovem || volta_para_casa(p, dono, clube) || (b(clube + 0x7f) as i32) >= b(dono + 0x7f) as i32 - C.treino_folga
}



/// Os contadores do item 1 para a linha `tick` (zera a cada leitura).
/// As regras de empréstimo estão valendo (para a linha `tick` do tweaks.log mostrar os contadores).
/// `budget_caps = off`: no transfer budget is compressed by nation (0x599307).
pub(crate) fn sem_teto_nacao() -> bool {
    unsafe { C.sem_teto_nacao }
}

pub(crate) fn ligado() -> bool {
    unsafe { C.emp_regra }
}





/// As nossas regras de empréstimo (a configuração EJ3m das carreiras de 12/11), o padrão de cada chave ausente.
fn nosso(mut c: M) -> M {
    (c.emp_regra, c.lista_emp, c.idade_rodagem, c.vaga_jovem, c.vaga_outros, c.treino_folga, c.cobertura_min, c.cobertura_reserva,
        c.cobertura_ratio, c.elenco_min, c.vontade_pedido, c.pedido_div, c.fator_casa, c.fator_minutos, c.procura_jovem, c.insatisfacao, c.insat_dif) =
        (true, true, 21, 2, 2, 3, 2, 1, 0.9, 20, 2.75, 3, 2.0, 1.3, 3.0, 30, 1000);
    c
}

/// O `tweaks.cfg` ao lado do exe: sem ele, o jogo original (`c` como veio).
pub(crate) fn ler_cfg(original: M) -> M {
    let texto = cfg_text();
    let mut c = nosso(original);
    c.sem_teto_nacao = true;
    let mut ligado = true;
    for linha in texto.lines() {
        let linha = linha.split('#').next().unwrap_or("");
        let Some((k, v)) = linha.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let n = v.parse::<f64>().ok();
        let num = |atual: f64, lo: f64, hi: f64| n.unwrap_or(atual).clamp(lo, hi);
        match k {
            "loans" => ligado = v != "off",
            "budget_caps" => c.sem_teto_nacao = v == "off",
            "loan_youth_age" => c.idade_rodagem = num(c.idade_rodagem as f64, 15.0, 30.0) as i32,
            "loan_youth_top" => c.vaga_jovem = num(c.vaga_jovem as f64, 1.0, 11.0) as i32,
            "loan_others_top" => c.vaga_outros = num(c.vaga_outros as f64, 1.0, 11.0) as i32,
            "loan_training_margin" => c.treino_folga = num(c.treino_folga as f64, -20.0, 20.0) as i32,
            "loan_cover_regular" => c.cobertura_min = num(c.cobertura_min as f64, 0.0, 10.0) as i32,
            "loan_cover_backup" => c.cobertura_reserva = num(c.cobertura_reserva as f64, 0.0, 10.0) as i32,
            // em %: 90 = quem cobre precisa de CA ≥ 90% do dele
            "loan_cover_ratio" => c.cobertura_ratio = num(c.cobertura_ratio * 100.0, 0.0, 200.0) / 100.0,
            "loan_squad_min" => c.elenco_min = num(c.elenco_min as f64, 0.0, 50.0) as i32,
            "loan_request_willingness" => c.vontade_pedido = num(c.vontade_pedido, 0.0, 10.0),
            // vezes o original, em potências de 2 (1, 2, 4, 8...): o sorteio contra reputação / (2,5 × 2^n), n = 2 + log2
            "loan_requests" => c.pedido_div = 2 + num(2f64.powi(c.pedido_div - 2), 1.0, 64.0).log2().round() as i32,
            "loan_home" => c.fator_casa = num(c.fator_casa, 0.1, 10.0),
            "loan_playing_time" => c.fator_minutos = num(c.fator_minutos, 0.1, 10.0),
            "loan_youth_demand" => c.procura_jovem = num(c.procura_jovem, 0.1, 10.0),
            // felicidade do contrato (−100 a 100) que o titular perde quando o dono recusa o empréstimo para um clube maior
            "loan_unhappiness" => c.insatisfacao = num(c.insatisfacao as f64, 0.0, 200.0) as i32,
            "loan_list" => c.lista_sobra = v == "spare",
            "loan_level" => c.emp_nivel = num(c.emp_nivel, 0.0, 2.0),
            "loan_listed_willing" => c.emp_listado = v == "1",
            "loan_unhappiness_gap" => c.insat_dif = num(c.insat_dif as f64, 0.0, 10000.0) as i32,
            _ => {}
        }
    }
    if !ligado {
        let o = original;
        (c.emp_regra, c.lista_emp, c.vontade_pedido, c.pedido_div, c.fator_casa, c.fator_minutos, c.procura_jovem, c.elenco_min) =
            (o.emp_regra, o.lista_emp, o.vontade_pedido, o.pedido_div, o.fator_casa, o.fator_minutos, o.procura_jovem, o.elenco_min);
        c.insatisfacao = o.insatisfacao;
    }
    c
}


