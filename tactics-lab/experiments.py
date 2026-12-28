"""python experiments.py NAME [matches per opponent]: the experiments behind RESULTS in README.en.md. Without a name: the list."""
import math, sys
from lab import *
APO, AP = team(ment='A', press=1, off=1), team(ment='A', press=1)
RWB = {'M': dict(rwb=1), 'B': dict(rwb=1)}
TOP = ('4-3-3 narrow', '4-1-3-2 narrow', '4-3-2-1')
EXTRA = {'run with ball': dict(rwb=1), 'hold up ball': dict(hold=1), 'long shots': dict(ls=1), 'through balls': dict(tb=1), 'free role': dict(free=1)}
KEY = 'acceleration pace finishing heading jumping strength balance agility technique dribbling movement anticipation decisions flair passing longshots stamina workrate teamwork vision'.split()
# These are stored as raw values that the engine adds to the CA, (2 * raw + CA / 2 + 80) / 10, unlike the others (1-20).
RAW = 'finishing heading dribbling passing movement decisions anticipation longshots vision'.split()

def star(slot): return ','.join([f'{slot}.ca=190'] + [f'{slot}.{a}=19' for a in KEY])

def check(per):
    """Equal teams must be symmetric and the better team must win more."""
    D = {'equal, R 13': ('R 13', 'R 13'), 'equal, U 13': ('U 13', 'U 13'), 'R 15 v R 13': ('R 15', 'R 13')}
    r, e = run([(k, 50, 7 + c, side('4-4-2', squad=a), side('4-4-2', squad=b)) for k, (a, b) in D.items() for c in range(0, per * 4, 50)])
    for k in D: print(k, {x: round(y, 2) for x, y in summary(r[k]).items()})
    if e: print('ERRORS', e[:3])

def formations(per):
    evaluate({f: side(f, team(), roles(f)) for f in FORMATIONS}, per, 2, 'formations')

def team_instructions(per):
    f = '4-4-2'
    V = {'base': side(f, team(), roles(f)), 'no forward runs': side(f)}
    for n, k in {'attacking': dict(ment='A'), 'defensive': dict(ment='D'), 'short': dict(pas=2), 'direct': dict(pas=3), 'long': dict(pas=4), 'hard tackling': dict(tackle='H'),
                 'easy tackling': dict(tackle='E'), 'pressing': dict(press=1), 'offside trap': dict(off=1), 'counter attack': dict(ca=1), 'men behind ball': dict(mbb=1)}.items():
        V[n] = side(f, team(**k), roles(f))
    evaluate(V, per, 1, 'team_instructions')

def combinations(per):
    T = {'N+P': team(press=1), 'A+P': AP, 'N+P+O': team(press=1, off=1), 'A+P+O': APO}
    evaluate({f'{f} {t}': side(f, tm, roles(f)) for f in TOP + ('4-3-3 wingers', '4-4-2 narrow') for t, tm in T.items()}, per, 3, 'combinations')

def player_instructions(per):
    for n, f in enumerate(TOP):
        tm = AP if f == '4-3-3 narrow' else APO
        V = {'base': side(f, tm, roles(f)), 'cross ball B': side(f, tm, roles(f, {'B': dict(cross=1)})), 'no forward runs B': side(f, tm, roles(f, no_fr=('D', 'B')))}
        for q, k in EXTRA.items():
            for r in sorted({role(int(p, 16)) for p in FORMATIONS[f].split(',')} - {'D', 'B'}): V[f'{q} {r}'] = side(f, tm, roles(f, {r: k}))
        V['run with ball B'] = side(f, tm, roles(f, {'B': dict(rwb=1)}))
        print('---', f); evaluate(V, per, 4 + n, f'player_instructions_{n}')

def final(per):
    V = {f + n: side(f, APO, roles(f, x)) for f in TOP for n, x in (('', {}), (' + run with ball', RWB))}
    evaluate(V, per * 4, 21, 'final')
    print('--- opponents two levels stronger')
    evaluate({f'{f} {n}': side(f, tm, roles(f, RWB)) for f in TOP for n, tm in (('A+P+O', APO), ('N+P+O', team(press=1, off=1)))}, per, 22, 'final_stronger', opponents('R 15'))
    print('--- players without a role')
    evaluate({f: side(f, APO, roles(f, RWB), 'U 13') for f in TOP + ('4-4-2',)}, per, 23, 'final_uniform', opponents('U 13'))
    print('--- against each other')
    evaluate({f: side(f, APO, roles(f, RWB)) for f in TOP}, per * 2, 24, 'final_mutual', [side(f, APO, roles(f, RWB)) for f in TOP])
    print('--- weak teams, CA 60')
    V = {f: side(f, APO, roles(f, RWB), 'R 9') for f in TOP + ('4-4-2',)}
    V['4-4-2, everything default'] = side('4-4-2', squad='R 9')
    evaluate(V, per, 41, 'final_weak', opponents('R 9'))

def top_striker(per):
    V, slot = {}, {}
    def add(name, f, sl, by_role={}): V[name] = side(f, APO, roles(f, by_role), attrs=star(sl)); slot[name] = sl
    add('4-3-3 narrow, middle', '4-3-3 narrow', 9); add('4-3-3 narrow, side', '4-3-3 narrow', 10); add('4-1-3-2 narrow', '4-1-3-2 narrow', 9)
    add('4-3-3 wingers', '4-3-3 wingers', 10); add('4-2-3-1', '4-2-3-1', 10); add('4-3-1-2, as AMC', '4-3-1-2', 8); add('4-3-2-1', '4-3-2-1', 10)
    add('4-3-2-1 + RWB', '4-3-2-1', 10, RWB); add('4-2-3-1 narrow + RWB', '4-2-3-1 narrow', 10, RWB)
    for q, k in EXTRA.items(): add('4-3-2-1 + RWB, F ' + q, '4-3-2-1', 10, {**RWB, 'F': k})
    r = evaluate(V, per, 12, 'top_striker'); print('--- goals of the top striker')
    for k in sorted(r, key=lambda k: -goals(r[k], slot[k])[0]): print('%-36s %.2f ±%.2f, team points %.2f' % (k, *goals(r[k], slot[k]), summary(r[k])['pts']))

def striker_attributes(per):
    """The lone striker of the 4-3-2-1, CA 170, everything at 14, one attribute at 10 or at 20."""
    E, f, S = 170 // 2 + 80, '4-3-2-1', 10
    def attrs(**k): return ','.join([f'{S}.ca=170'] + [f'{S}.{a}={(10 * v - E) // 2 & 255 if a in RAW else v}' for a, v in {**{a: 14 for a in KEY}, **k}.items()])
    I = roles(f, {**RWB, 'F': dict(hold=1)})
    r = evaluate({f'{a}={v}': side(f, APO, I, attrs=attrs(**{a: v})) for a in KEY for v in (10, 20)}, per, 42, 'striker_attributes')
    print('--- goals at 10 and at 20')
    D = {a: (goals(r[a + '=10'], S), goals(r[a + '=20'], S)) for a in KEY}
    for a, (lo, hi) in sorted(D.items(), key=lambda x: x[1][0][0] - x[1][1][0]):
        print(f'{a:14s} {lo[0]:.2f} -> {hi[0]:.2f}  {100 * (hi[0] / lo[0] - 1):+.0f}%  {(hi[0] - lo[0]) / math.hypot(lo[1], hi[1]):+.1f} standard errors')

ALL = [check, formations, team_instructions, combinations, player_instructions, final, top_striker, striker_attributes]
if __name__ == '__main__':
    todo = {f.__name__: f for f in ALL}.get(sys.argv[1] if len(sys.argv) > 1 else '')
    if todo: todo(int(sys.argv[2]) if len(sys.argv) > 2 else 150)
    else: print('\n'.join(f.__name__ for f in ALL))
