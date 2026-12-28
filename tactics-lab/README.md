# Laboratório de táticas

[English](README.en.md)

Roda o motor de partidas do `rust/` sozinho, sem o jogo, sem o banco de dados e sem temporada: times inventados com táticas fixas jogam milhares de partidas (umas 50 por segundo). Serve para perguntas como "qual formação dá mais pontos".

## Como rodar

Precisa de Rust com o alvo `i686-pc-windows-gnu`, MinGW de 32 bits (`i686-w64-mingw32-gcc`), Python 3 e, fora do Windows, Wine com suporte a 32 bits. Até agora só foi usado no Linux com Wine; não testado no Windows.

```bash
python3 build.py
```

```bash
python3 experiments.py check
```

`python3 experiments.py` lista os experimentos; um segundo argumento define as partidas por adversário (padrão 150, quatro adversários). No Linux, o Wine precisa que a pasta `/run/user/<uid>` exista, senão o exe cai. Tudo o que é gerado vai para `build/`, fora do git. Nada fora desta pasta é alterado.

- `src/main.rs`: mapeia os dados de `exe/src/data`, substitui o que é do banco de dados e das telas, e joga os pedidos lidos da entrada padrão.
- `lab.py`: formações, instruções, execução e soma. `experiments.py`: os experimentos abaixo.

## Resultados (28/12/2026)

Cerca de 184.000 partidas. Pontos por partida contra quatro adversários fixos (4-4-2, 4-5-1, 3-5-2 e 4-3-3 ofensivo) do mesmo nível. Sem WIB/WOB e sem setas. Os nomes e as sementes dos experimentos foram arrumados depois: uma nova rodada dá o mesmo quadro, não os mesmos dígitos.

| Formação | Pontos | Gols |
|---|---|---|
| 4-3-2-1 (3 MC, 2 AMC, 1 FC) | 2,24 ±0,02 | 1,85-0,64 |
| 4-3-3 estreito (3 MC, 3 FC) | 2,23 ±0,02 | 2,02-0,78 |
| 4-1-3-2 estreito (DMC, 3 MC, 2 FC) | 2,22 ±0,02 | 1,76-0,60 |
| 4-4-2 com as mesmas instruções, jogadores sem função | 1,90 ±0,05 | 1,43-0,71 |
| 4-4-2 com tudo no padrão, times de CA 60 | 0,74 ±0,04 | 0,50-1,22 |

As três primeiras são iguais dentro do erro. As instruções delas: Attacking, Pressing, Offside Trap; Forward Runs para todos menos os zagueiros; Run With Ball para os laterais e os MCs.

- **Instruções do time no 4-4-2** (base 1,29 ±0,05): Pressing 1,47, Attacking 1,46, Offside Trap 1,39; sem Forward Runs 0,87, Men Behind Ball 0,67, Counter Attack 0,63. Passe e desarme: dentro do erro.
- **Um atacante de elite** (CA 190) marca mais como FC único do 4-3-2-1: 1,27 ±0,03 por partida, 1,35 ±0,03 com Hold Up Ball, pontos do time 2,38 e 2,44. Centro do 4-3-3 estreito: 1,01 ±0,04.
- **Atributos desse atacante**, 10 contra 20 (600 partidas cada): Jumping +33% (4,2 erros padrão), Finishing +25% (3,2), Off The Ball +21% (2,7). Vision e Stamina +16% (2,1), fraco com vinte atributos testados de uma vez. O resto: nenhum efeito demonstrado.

## O que ele não diz

- Os jogadores são inventados. Não há substituições, lesões, mando de campo, moral nem cansaço acumulado de uma partida para a outra; Pressing pode custar mais ao longo de uma temporada.
- Os quatro adversários são uma suposição, não as táticas dos clubes reais da IA.
- Nada disso foi confirmado no jogo real ainda.
- Finishing, Heading, Dribbling, Passing, Off The Ball, Decisions, Anticipation, Long Shots e Vision são guardados em outra escala (valores brutos somados à CA). `striker_attributes` converte; `attrs` no `lab.py` recebe o valor bruto.
