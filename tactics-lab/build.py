"""Builds build/tactics-lab.exe. The crates rust/ and cm0102-base/ are copied to build/ and only the copies are changed:
their link arguments are for MSVC and the lab links with MinGW."""
import os, re, shutil, struct, subprocess
HERE = os.path.dirname(os.path.abspath(__file__))
B = os.path.join(HERE, 'build')
TARGET = 'i686-pc-windows-gnu'

def edit(path, *pairs):
    s = open(path, encoding='utf-8').read()
    for pattern, new in pairs:
        s, n = re.subn(pattern, new, s, flags=re.M)
        assert n, (path, pattern)
    open(path, 'w', encoding='utf-8', newline='\n').write(s)

def pack(src, dst):
    """Adds the section `.orig` over the original game's addresses (0x401000 up to our first section)."""
    d = bytearray(open(src, 'rb').read())
    pe = struct.unpack_from('<I', d, 0x3c)[0]
    n, so = struct.unpack_from('<H', d, pe + 6)[0], struct.unpack_from('<H', d, pe + 20)[0]
    opt = pe + 24
    tab, hdr = opt + so, struct.unpack_from('<I', d, opt + 60)[0]
    first = struct.unpack_from('<I', d, tab + 12)[0]
    assert tab + 40 * (n + 1) <= hdr and first >= 0x9e7000
    d[tab + 40:tab + 40 * (n + 1)] = d[tab:tab + 40 * n]
    d[tab:tab + 40] = struct.pack('<8sIIIIIIHHI', b'.orig', first - 0x1000, 0x1000, 0, 0, 0, 0, 0, 0, 0xE0000080)
    struct.pack_into('<H', d, pe + 6, n + 1)
    struct.pack_into('<I', d, opt + 32, 0x1000)
    for i in range(1, n):  # no gaps: each section's virtual size runs up to the next section
        a = tab + 40 * i
        va, nx = struct.unpack_from('<I', d, a + 12)[0], struct.unpack_from('<I', d, a + 52)[0]
        struct.pack_into('<I', d, a + 8, nx - va)
    open(dst, 'wb').write(d)

for c in ('rust', 'cm0102-base'):
    shutil.copytree(os.path.join(HERE, '..', c), os.path.join(B, c), dirs_exist_ok=True, ignore=shutil.ignore_patterns('target', '.cargo'))
edit(os.path.join(B, 'rust', 'Cargo.toml'), (r'^crate-type = .*', 'crate-type = ["rlib"]'), (r'^default = .*', 'default = []'))
edit(os.path.join(B, 'rust', 'build.rs'), (r'^.*cargo:rustc-cdylib-link-arg.*\n', ''))
subprocess.run(['cargo', 'build', '--release', '--target', TARGET], cwd=HERE, check=True, env=dict(os.environ, CARGO_TARGET_DIR=os.path.join(B, 'target'), RUSTFLAGS='-Awarnings'))
pack(os.path.join(B, 'target', TARGET, 'release', 'tactics-lab.exe'), os.path.join(B, 'tactics-lab.exe'))
print('build/tactics-lab.exe')
