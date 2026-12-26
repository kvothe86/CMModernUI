//! `manager_offers` (EXPERIMENTAL, desligada; docs/OFERTAS_AO_TECNICO.md): o técnico humano como candidato de verdade
//! às vagas de técnico de clube. O jogo só manda proposta ao humano quando ele vence a vaga (`add_job_vacancy`
//! 0x69ba50) contra todos os técnicos da IA, e mistura duas perguntas:
//! - "ele aceitaria vir?" (o lado do técnico: o interesse 0x844780, zero no primeiro ano no cargo, e a exigência de
//!   subir em `is_staff_suitable_for_job` 0x69f810). Para o humano quem responde é o jogador, ao receber a proposta:
//!   com a chave, a adequação do humano é só o freio "um passo acima" (desempregado, ou um clube de reputação maior
//!   que a do atual);
//! - "o clube o quer?" (a nota `score_staff_for_job` 0x69d1b0). Para o humano o jogo pula a parte de atributos e
//!   personalidade que dá à IA (de 4.000 a 6.000 nos vencedores medidos); com a chave, ela vira uma nota por mérito,
//!   do que o próprio jogo registra: a confiança da diretoria do clube atual (o registro de 0x49 bytes do
//!   MANAGER_MANAGER, +6..+0xc), o aproveitamento e os títulos e taças do registro do técnico (`Staff_Records`
//!   [0xdd7f00], 0x86f5b0).
//! Os filtros de clube (estrangeiro, região, ligas em andamento) e as vagas de seleção ficam como no original.
//! ponytail: a escala (6.000) e os pesos (0,5 / 0,3 / 0,2) são do estudo de 23/11; viram chave se a medição pedir.

use super::*;

const ESCALA: f64 = 6000.0;

pub(crate) unsafe fn humano(p: usize) -> bool {
    let n = d(0xae2364);
    p != 0 && d(p) < n && d(p) + 16 >= n && b(p + 0x5f) == 1
}

pub(crate) unsafe fn selecao(c: usize) -> bool {
    let f: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x53b900usize);
    f(c) != 0
}

/// O freio: desempregado, ou a vaga num clube de reputação maior que a do clube atual.
unsafe fn passo_acima(p: usize, clube: usize) -> bool {
    let meu = d(p + 0x39);
    meu == 0 || (meu != clube && w(clube + 0x80) > w(meu + 0x80))
}

/// A nota por mérito do humano, de 0 a ESCALA: 0,5 da confiança da diretoria (a média das quatro notas, de 2.000 a
/// 10.000; desempregado conta 0,4), 0,3 do aproveitamento (de 20% a 60% de vitórias, com pelo menos 10 jogos; menos,
/// conta 0,4) e 0,2 dos títulos e taças (dois títulos de liga, ou um título e duas taças, enchem).
pub(crate) unsafe fn merito(mm: usize, p: usize) -> i32 {
    let meu = d(p + 0x39);
    let confianca = if mm != 0 && d(mm) != 0 && meu != 0 && !selecao(meu) {
        let r = d(mm) + d(meu) * 0x49;
        let media = (w(r + 6) as f64 + w(r + 8) as f64 + w(r + 0xa) as f64 + w(r + 0xc) as f64) / 4.0;
        ((media - 2000.0) / 8000.0).clamp(0.0, 1.0)
    } else {
        0.4
    };
    let sr = d(0xdd7f00);
    let registro: unsafe extern "thiscall" fn(usize, usize, u32) -> usize = core::mem::transmute(0x86f5b0usize);
    let rec = if sr != 0 { registro(sr, p, 0) } else { 0 };
    let (aproveitamento, titulos) = if rec != 0 {
        let (jogos, vitorias) = (w(rec + 0x8e) as f64, w(rec + 0x90) as f64);
        let a = if jogos >= 10.0 { ((vitorias / jogos - 0.2) / 0.4).clamp(0.0, 1.0) } else { 0.4 };
        let t = ((2.0 * w(rec + 0x8c) as f64 + w(rec + 0x8a) as f64) / 4.0).clamp(0.0, 1.0);
        (a, t)
    } else {
        (0.4, 0.0)
    };
    (ESCALA * (0.5 * confianca + 0.3 * aproveitamento + 0.2 * titulos)) as i32
}

/// The human manager's answer, or none (the game's own rule).
pub(crate) unsafe fn adequado(p: usize, clube: usize) -> Option<u8> {
    if humano(p) && clube != 0 && !selecao(clube) {
        return Some(passo_acima(p, clube) as u8);
    }
    None
}



