"""Runs matches on build/tactics-lab.exe, 4 processes at once, and builds the job lines (see src/main.rs)."""
import json, math, os, queue, subprocess, threading, zlib
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, 'build', 'out')
CMD = ([] if os.name == 'nt' else ['wine']) + [os.path.join(HERE, 'build', 'tactics-lab.exe')]
ENV = dict(os.environ, WINEDEBUG='-all', WINEDLLOVERRIDES='mscoree,mshtml=')
ENV.setdefault('WINEPREFIX', os.path.join(HERE, 'build', 'wine'))

# Position codes: side bits (0x800 right, 0x80 left, 0x400 / 0x200 / 0x100 the three places in the centre) + line
# (2 SW, 4 D, 8 DM, 0x10 M, 0x20 AM, 0x40 F). The goalkeeper is added by the exe.
FORMATIONS = {
    '4-4-2': '804,84,104,404,110,810,410,140,440,90',
    '4-4-2 diamond': '804,84,104,404,208,90,810,220,140,440',
    '4-1-2-1-2 narrow': '804,84,104,404,208,110,410,220,140,440',
    '4-4-2 narrow': '804,84,104,404,110,410,210,220,140,440',
    '4-2-4': '804,84,104,404,110,410,a0,820,140,440',
    '4-3-3 narrow': '804,84,104,404,110,210,410,140,240,440',
    '4-3-3 wingers': '804,84,104,404,110,210,410,c0,840,240',
    '4-3-1-2': '804,84,104,404,110,210,410,220,140,440',
    '4-3-2-1': '804,84,104,404,110,210,410,120,420,240',
    '4-2-2-2 narrow': '804,84,104,404,110,410,120,420,140,440',
    '4-1-3-2 narrow': '804,84,104,404,208,110,210,410,140,440',
    '4-1-2-3 narrow': '804,84,104,404,208,110,410,140,240,440',
    '4-5-1': '804,84,104,404,90,110,210,410,810,240',
    '4-2-3-1': '804,84,104,404,110,410,a0,220,820,240',
    '4-2-3-1 narrow': '804,84,104,404,110,410,120,220,420,240',
    '3-5-2': '104,204,404,90,110,210,410,810,140,440',
    '3-4-3': '104,204,404,90,110,410,810,140,240,440',
    '3-4-1-2': '104,204,404,90,110,410,810,220,140,440',
    '3-4-3 narrow': '104,204,404,208,110,410,220,140,240,440',
    '5-3-2': '804,84,104,204,404,110,210,410,140,440',
    '5-2-1-2': '804,84,104,204,404,110,410,220,140,440',
    '5-2-3 narrow': '804,84,104,204,404,110,410,140,240,440',
}

def ins(fr=0, rwb=0, hold=0, ls=0, tb=0, cross=0, free=0, press=0, tackle=0, pas=0, to=0):
    """Player instructions: forward runs, run with ball, hold up ball, long shots, through balls, cross ball, free role;
    press, tackle, pas and to are the position of the choice in the game's list (0 = default)."""
    v = [1, 2, 4, 8, 0x10][pas] | [0x20, 0x40, 0x80, 0x100][to] | [0x200, 0x400, 0x800, 0x1000][tackle] | [0x2000, 0x4000, 0x8000][press] | 0x50000
    for k, yes, no in ((free, 0x200000, 0x100000), (fr, 0x800000, 0x400000), (rwb, 0x2000000, 0x1000000), (hold, 0x8000000, 0x4000000),
                       (ls, 0x20000000, 0x10000000), (tb, 1 << 32, 2 << 32), (cross, 4 << 32, 8 << 32)):
        v |= yes if k else no
    return format(v, 'x')

def team(ment='N', pas=1, tackle='N', press=0, off=0, ca=0, mbb=0):
    """Team instructions: mentality N / D / A, passing 1 mixed 2 short 3 direct 4 long, tackling N / E / H, pressing,
    offside trap, counter attack, men behind ball."""
    v = {'N': 0x20000, 'D': 0x8000, 'A': 0x10000}[ment] | {1: 1, 2: 2, 3: 4, 4: 8}[pas] | {'N': 0x10, 'E': 0x20, 'H': 0x40}[tackle]
    for k, yes, no in ((press, 0x100, 0x80), (off, 0x400, 0x200), (ca, 0x1000, 0x800), (mbb, 0x4000, 0x2000)):
        v |= yes if k else no
    return format(v, 'x')

DEFAULT = ins()
assert (DEFAULT, team()) == ('a15552221', '22a91')

def role(p):
    return {0x40: 'F', 0x20: 'AM', 0x10: 'M', 8: 'DM'}.get(p & 0x7f) or ('B' if p & 0x880 else 'D')

def roles(formation, by_role={}, no_fr=('D',)):
    """Instructions per slot: forward runs for every role but `no_fr`, plus the extras of `by_role`, e.g. {'M': {'rwb': 1}}."""
    return ','.join(ins(**{'fr': int(role(int(p, 16)) not in no_fr), **by_role.get(role(int(p, 16)), {})}) for p in FORMATIONS[formation].split(','))

def side(formation, tm=None, instructions=DEFAULT, squad='R 13', attrs=''):
    """squad: R = attributes that fit the position, U = the same everywhere; the number is the level (13 = CA 120, +15 per
    level). attrs: `slot.attribute=value,..`, slot 1..10 in the order of the formation."""
    return f'{FORMATIONS[formation]}|{tm or team()}|{instructions}|{squad}|{attrs}'

def opponents(squad='R 13'):
    return [side(f, team(m), roles(f, no_fr=('D', 'B')), squad) for f, m in (('4-4-2', 'N'), ('4-5-1', 'N'), ('3-5-2', 'N'), ('4-3-3 wingers', 'A'))]

def run(jobs, procs=4):
    """jobs: (name, matches, seed, sideA, sideB). Returns {name: [totals, per-slot lists]} and the errors."""
    q, res, errors, lock = queue.Queue(), {}, [], threading.Lock()
    for j in jobs: q.put(j)
    def work():
        p = None
        while True:
            try: j = q.get_nowait()
            except queue.Empty: break
            if p is None: p = subprocess.Popen(CMD, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=ENV, cwd=os.path.dirname(CMD[-1]), text=True)
            p.stdin.write(';'.join(map(str, j)) + '\n'); p.stdin.flush()
            l = p.stdout.readline()
            while l.startswith('ODD'):
                errors.append(l.strip()); l = p.stdout.readline()
            if l.count(';') < 16:
                errors.append((j[0], l.strip()[:300])); p.kill(); p = None; continue
            f = l.strip().split(';')
            v, lists = [int(x) for x in f[1:11]], [[int(y) for y in x.split(',')] for x in f[11:]]
            lists[3] = [y * v[0] for y in lists[3]]
            with lock:
                r = res.setdefault(j[0], [[0] * 10, [[0] * len(x) for x in lists]])
                r[0] = [x + y for x, y in zip(r[0], v)]
                r[1] = [[x + y for x, y in zip(a, b)] for a, b in zip(r[1], lists)]
        if p: p.stdin.close(); p.wait()
    threads = [threading.Thread(target=work) for _ in range(procs)]
    for t in threads: t.start()
    for t in threads: t.join()
    return res, errors

def summary(r):
    n, w, d, l, gf, ga, sh, sha, so, soa = r[0]
    pts = (3 * w + d) / n
    return dict(n=n, pts=pts, se=math.sqrt(((9 * w + d) / n - pts * pts) / n), gf=gf / n, ga=ga / n, sh=sh / n, sha=sha / n, w=w / n, d=d / n)

def goals(r, slot):
    """Goals per match of one slot and the standard error."""
    n = r[0][0]; g = r[1][0][slot] / n
    return g, math.sqrt(g / n)

def evaluate(variants, per, seed, out, opp=None):
    """Plays every variant `per` times against each opponent, prints the table, writes build/out/<out>.json."""
    jobs = []
    for k, v in variants.items():
        for i, o in enumerate(opp or opponents()):
            jobs += [(k, min(50, per - c), seed * 7919 + zlib.crc32(f'{k}#{i}@{c}'.encode()) % 100000, v, o) for c in range(0, per, 50)]
    r, errors = run(jobs)
    os.makedirs(OUT, exist_ok=True)
    json.dump(r, open(os.path.join(OUT, out + '.json'), 'w'))
    for k in sorted(r, key=lambda k: -summary(r[k])['pts']):
        s = summary(r[k])
        print(f"{k:36s} n {s['n']:5d} pts {s['pts']:.2f} ±{s['se']:.2f} goals {s['gf']:.2f}-{s['ga']:.2f} shots {s['sh']:.1f}-{s['sha']:.1f} W {s['w']*100:.0f}% D {s['d']*100:.0f}%")
    if errors: print('ERRORS', len(errors), errors[:3])
    return r
