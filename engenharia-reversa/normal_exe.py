r"""The standalone exe in the normal game: no CM_* variable, no simulation, no game.cfg (docs/EXE_INDEPENDENTE.md).

The other proofs (comparar_exe.py, prova_save_exe.py) run in simulation mode, which hooks routines of its own (the fixed
clock, time(), the disk and the RAM): a routine only the simulation hooks never reaches the normal game's trap there
(18/12/2026: time(), 0x946ebb, stopped the exe right after the hall of fame). Here the exe opens as a player opens it:
- `novo`: a new game from auto_setup.cfg (holiday manager, the game's own feature), running for --segundos;
- `carga`: -load a copy of a save (it waits on the Continue screen, as for a player) for --segundos.
Fails on an `exe: STOP`/`exe: FATAL` line, a game message box (`msgbox`) or the exe leaving before the time.
It runs in a folder of its own copied from the clean installation (--origem, without the exes, logs and game.cfg),
on a desktop of its own (CreateDesktop): a real window, never on the Lucas's screen. The folder is kept between runs
(1.2 GB); each run deletes game.cfg, ddraw.log, the .bin and the .tmp first and auto_setup.cfg at the end.

- `config`: no game.cfg, the Game Settings screen; in 800x600 it clicks Sound Off and Ok (PostMessage) and checks that
  the game writes game.cfg (novo and carga start from --game-cfg, the test preferences with the sound off).

Usage: python normal_exe.py [--1080] [--teste config|novo|carga|todos] [--sav SAVE] [--segundos 300] [--cdb]
                            [--dll [--puro [--gdi]]] [--exe-rust exe/target/.../cm0102-rust.exe] [--pasta FOLDER]
--dll: the reference, the original exe with our ddraw.dll; --original with CM_ORIGINAL=1 (the 1080's own code: its
reference picture); --puro without the DLL; --gdi the GDI exe (photographable). The standalone exe runs without
-windowed (it opens in a window by default) and fails on a frame of the wrong size (1920x1080 in the 1080 mode).

The portable proof (the exe is portable by itself, without patch_portatil.py): --cdb logs every registry key the game
opens (`REG` lines in cdb.txt) and fails on the game's own key (Sports Interactive, whose Location is the installed
folder); --pasta-cfg DIR writes DIR as the user folder in game.cfg and fails unless the save folder the game holds in
memory (Config +0xf) is the test folder; --mesa NAME lets two runs open at once, each in its own folder and on its own
desktop (the single-instance mutex takes the exe's path).
"""
import argparse
import ctypes
import ctypes.wintypes as wt
import glob
import os
import re
import shutil
import sys
import time

import laboratorio
import simular

R = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ALVO = os.path.join('target', 'i686-pc-windows-msvc', 'release')
ORIGEM = r'D:\Sistemas\clz_testes\CM0102_Rust'
PASTA = r'D:\Sistemas\clz_testes\exe_normal'
SAV = r'D:\Sistemas\CM0102\jogo\FeriasTesteSave.sav'
CDB = r'C:\Program Files (x86)\Windows Kits\10\Debuggers\x86\cdb.exe'
LIXO = ('game.cfg', 'ddraw.log', '*.bin', '*.tmp', 'auto_setup.cfg', 'quick_start.cfg', '*.exe', '*.sav', '*.dll')

k32 = ctypes.WinDLL('kernel32', use_last_error=True)
u32 = ctypes.WinDLL('user32', use_last_error=True)


class STARTUPINFO(ctypes.Structure):
    _fields_ = [('cb', wt.DWORD), ('lpReserved', wt.LPWSTR), ('lpDesktop', wt.LPWSTR), ('lpTitle', wt.LPWSTR),
                ('dwX', wt.DWORD), ('dwY', wt.DWORD), ('dwXSize', wt.DWORD), ('dwYSize', wt.DWORD),
                ('dwXCountChars', wt.DWORD), ('dwYCountChars', wt.DWORD), ('dwFillAttribute', wt.DWORD),
                ('dwFlags', wt.DWORD), ('wShowWindow', wt.WORD), ('cbReserved2', wt.WORD),
                ('lpReserved2', ctypes.c_void_p), ('hStdInput', wt.HANDLE), ('hStdOutput', wt.HANDLE), ('hStdError', wt.HANDLE)]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [('hProcess', wt.HANDLE), ('hThread', wt.HANDLE), ('dwProcessId', wt.DWORD), ('dwThreadId', wt.DWORD)]


u32.CreateDesktopW.restype = wt.HANDLE
u32.CreateDesktopW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, ctypes.c_void_p, wt.DWORD, wt.DWORD, ctypes.c_void_p]


def abrir_escondido(linha, pasta, ambiente):
    """CreateProcessW on a desktop of its own; returns (process handle, desktop handle)."""
    mesa = u32.CreateDesktopW(MESA, None, None, 0, 0x10000000, None)  # GENERIC_ALL
    if not mesa:
        simular.falha('CreateDesktop failed (%d)' % ctypes.get_last_error())
    si = STARTUPINFO(cb=ctypes.sizeof(STARTUPINFO), lpDesktop=MESA)
    pi = PROCESS_INFORMATION()
    bloco = ctypes.create_unicode_buffer(''.join('%s=%s\0' % kv for kv in sorted(ambiente.items())) + '\0')
    if not k32.CreateProcessW(None, ctypes.create_unicode_buffer(linha), None, None, False, 0x400,  # UNICODE_ENVIRONMENT
                              bloco, pasta, ctypes.byref(si), ctypes.byref(pi)):
        simular.falha('CreateProcess failed (%d)' % ctypes.get_last_error())
    k32.CloseHandle(pi.hThread)
    return pi.hProcess, mesa


def janela(pid):
    """The biggest window on the test desktop, or None. Only the game runs there; under cdb the window is the child's,
    not `pid`'s, so the desktop decides (pid is kept for the callers)."""
    achadas = []
    tipo = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)

    def cada(hwnd, _):
        achadas.append(hwnd)
        return True
    mesa = u32.OpenDesktopW(MESA, 0, False, 0x10000000)
    u32.EnumDesktopWindows(mesa, tipo(cada), 0)
    u32.CloseDesktop(mesa)

    def area(hwnd):
        r = wt.RECT()
        u32.GetWindowRect(hwnd, ctypes.byref(r))
        return (r.right - r.left) * (r.bottom - r.top)
    return max(achadas, key=area) if achadas else None


PASTA_CFG = None  # --pasta-cfg
MESA = 'cm0102_normal_exe'  # the test desktop (--mesa: two runs at the same time, each on its own)
MIL_E_OITENTA = False  # the clicks in the 1080 mode
LAYOUT = (800, 600)  # what the clicks are measured in outside the 1080 mode
ESCALA = True  # False: the GDI exe draws its 800x600 frame 1:1 in the client area


def clicar(pid, x, y, over=False):
    """A left click at (x, y) of the game's 800x600 frame, by PostMessage (the Lucas's mouse is not touched)."""
    hwnd = janela(pid)
    r = wt.RECT()
    u32.GetClientRect(hwnd, ctypes.byref(r))
    if MIL_E_OITENTA:  # the 800 x 600 layout on the 1920 x 1080 frame, as the 1080 exe's stubs (display.rs scale_*_1080)
        x = x * 0x15e >> 8 if x <= 0x5a else ((x - 0x5a) * 0x28a + 0x7f00) >> 8
        y = y * 0x1cc >> 8
        largura, altura = 1920, 1080
    else:
        largura, altura = LAYOUT
    cx, cy = (x * r.right // largura, y * r.bottom // altura) if ESCALA else (x, y)
    ponto = cy << 16 | cx
    for msg, w in ((0x200, 0), (0x201, 1), (0x202, 0))[:1 if over else 3]:  # WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP
        u32.PostMessageW(hwnd, msg, w, ponto)
        time.sleep(0.3)


def foto(pid, arquivo):
    """The game window (PrintWindow, it works on a desktop of its own) saved as PNG; False when there is none."""
    from PIL import Image
    hwnd = janela(pid)
    if not hwnd:
        return False
    r = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(r))
    w, h = r.right - r.left, r.bottom - r.top
    print('window %#x %dx%d' % (hwnd, w, h))
    if not w or not h:
        return False
    g32 = ctypes.WinDLL('gdi32')
    tela = u32.GetDC(hwnd)
    dc = g32.CreateCompatibleDC(tela)
    bmp = g32.CreateCompatibleBitmap(tela, w, h)
    g32.SelectObject(dc, bmp)
    u32.PrintWindow(hwnd, dc, 2)  # PW_RENDERFULLCONTENT
    cab = (ctypes.c_uint32 * 10)(40, w, (-h) & 0xffffffff, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
    buf = ctypes.create_string_buffer(w * h * 4)
    g32.GetDIBits(dc, bmp, 0, h, buf, cab, 0)
    Image.frombuffer('RGBA', (w, h), buf, 'raw', 'BGRA', 0, 1).convert('RGB').save(arquivo)
    g32.DeleteObject(bmp)
    g32.DeleteDC(dc)
    u32.ReleaseDC(hwnd, tela)
    return True


def pasta_dos_saves(pid):
    """The save folder the game uses, read from its memory: the Config (pointer at 0xae3138), its data folder (+0xf,
    0x104 bytes; the save and load dialogs take it). The standalone exe maps the original image at 0x400000."""
    janela_pid = wt.DWORD()
    u32.GetWindowThreadProcessId(janela(pid), ctypes.byref(janela_pid))  # under cdb: the game, not the debugger
    h = k32.OpenProcess(0x10, False, janela_pid.value)  # PROCESS_VM_READ
    try:
        config, buf, lido = ctypes.c_uint32(), ctypes.create_string_buffer(0x104), ctypes.c_size_t()
        k32.ReadProcessMemory(h, ctypes.c_void_p(0xae3138), ctypes.byref(config), 4, ctypes.byref(lido))
        if not k32.ReadProcessMemory(h, ctypes.c_void_p(config.value + 0xf), buf, 0x104, ctypes.byref(lido)):
            return None
        return buf.value.decode('mbcs')
    finally:
        k32.CloseHandle(h)


def limpar(pasta):
    for padrao in LIXO:
        for f in glob.glob(os.path.join(pasta, padrao)):
            for tentativa in range(30):  # under cdb the game dies a few seconds after the debugger
                try:
                    os.remove(f)
                    break
                except PermissionError:
                    if tentativa == 29:
                        raise
                    time.sleep(1)


def preparar(pasta, origem):
    if os.path.isdir(os.path.join(pasta, 'Data')):
        return
    print('copying %s to %s' % (origem, pasta))
    shutil.copytree(origem, pasta, ignore=lambda d, nomes: [n for n in nomes if any(glob.fnmatch.fnmatch(n, p) for p in LIXO)])


def rodar(pasta, exe, extra, segundos, rotulo, cliques=(), cdb=None, variaveis=None):
    """One run; returns (ok, text)."""
    raiz = os.environ.get('SystemRoot', r'C:\Windows')
    ambiente = {'SystemRoot': raiz, 'windir': raiz, 'PATH': raiz + r'\system32;' + raiz, 'TEMP': os.environ['TEMP'],
                'TMP': os.environ['TEMP'], 'USERPROFILE': os.environ.get('USERPROFILE', ''),
                'SystemDrive': os.environ.get('SystemDrive', 'C:')}
    ambiente.update(variaveis or {})
    # the sampling profile (branch desempenho): passed on only when asked
    if os.environ.get('CM_PERFIL'):
        ambiente['CM_PERFIL'] = os.environ['CM_PERFIL']
    log = os.path.join(pasta, 'ddraw.log')
    # the standalone exe opens in a window by default (no -windowed: that is the proof); the original exes need it
    linha = '"%s"%s %s' % (os.path.join(pasta, exe), '' if 'rust' in exe else ' -windowed', extra)
    if cdb:  # the crash under the debugger: registers, stack and a full dump in the folder (cdb.txt, queda.dmp)
        fim = '.lastevent;r;kv 40;.dump /ma /o %s;q' % os.path.join(pasta, 'queda.dmp').replace('\\', '\\\\')
        # access violations; Rust's panics (fast fail); every registry key the process opens goes to cdb.txt
        # (`REG <key>`: the portable proof looks for the game's own key there)
        roteiro = os.path.join(pasta, 'cdb_comandos.txt')
        with open(roteiro, 'w') as f:
            f.write('sxd -c2 "%s" av\nsxd -c2 "%s" c0000409\n' % (fim, fim))
            f.write('bp KERNELBASE!RegOpenKeyExA ".printf \\"REG %ma\\\\n\\", poi(@esp+8);gc"\n')
            f.write('bp KERNELBASE!RegOpenKeyExW ".printf \\"REG %mu\\\\n\\", poi(@esp+8);gc"\n')
            f.write('g\n')
        linha = '"%s" -y "%s" -logo "%s" -cf "%s" %s' % (cdb[0], cdb[1], os.path.join(pasta, 'cdb.txt'), roteiro, linha)
    processo, mesa = abrir_escondido(linha, pasta, ambiente)
    t0, erro = time.time(), None
    cliques = list(cliques)  # [(seconds after the start, x, y)] in the 800x600 frame
    try:
        while time.time() - t0 < segundos:
            while cliques and time.time() - t0 >= cliques[0][0]:
                clicar(k32.GetProcessId(processo), *cliques.pop(0)[1:])
            if k32.WaitForSingleObject(processo, 5000) == 0:
                codigo = wt.DWORD()
                k32.GetExitCodeProcess(processo, ctypes.byref(codigo))
                erro = 'the exe left after %.0f s (code %d)' % (time.time() - t0, codigo.value)
                break
            texto = open(log, encoding='utf-8', errors='replace').read() if os.path.exists(log) else ''
            m = re.search(r'^(exe: (?:STOP|FATAL) .*|msgbox .*)$', texto, re.M)
            if m:
                erro = m.group(1)
                break
    finally:
        tirou, criados, saves = False, [], None
        try:
            tirou = foto(k32.GetProcessId(processo), os.path.join(pasta, 'foto_%s_%s.png' % (exe, rotulo)))
            if PASTA_CFG:
                saves = pasta_dos_saves(k32.GetProcessId(processo))
        except Exception as e:  # the photo must not keep the game running
            print('photo failed:', repr(e))
        try:
            criados = sorted(os.path.basename(f) for p in ('game.cfg', '*.bin', '*.tmp') for f in glob.glob(os.path.join(pasta, p)))
        except Exception as e:  # the photo must not keep the game running
            print('photo failed:', repr(e))
        k32.TerminateProcess(processo, 0)
        k32.WaitForSingleObject(processo, 10000)
        k32.CloseHandle(processo)
        u32.CloseDesktop(mesa)
    texto = open(log, encoding='utf-8', errors='replace').read() if os.path.exists(log) else ''
    if not erro:
        m = re.search(r'^(exe: (?:STOP|FATAL) .*|msgbox .*)$', texto, re.M)
        erro = m and m.group(1)
    shutil.copy2(log, os.path.join(pasta, 'ddraw_%s_%s.txt' % (exe, rotulo))) if os.path.exists(log) else None
    resumo = '; window %s; written: %d .tmp, %s' % ('photographed' if tirou else 'NOT FOUND', sum(f.endswith('.tmp') for f in criados),
                                                    ' '.join(f for f in criados if not f.endswith('.tmp')))
    # the frame the game draws on: 1920 x 1080 in the 1080 mode, 800 x 600 otherwise (a 1080 exe on an 800 x 600 frame
    # is the defect of 18/12/2026: it opened the display with the 800 x 600 numbers)
    quadros = re.findall(r'^video: superficie quadro (\d+)x(\d+)', texto, re.M)
    esperado = ('1920', '1080') if '1080' in exe else ('800', '600')
    if not quadros or quadros[-1] != esperado:
        erro = erro or 'frame %s, expected %s' % ('x'.join(quadros[-1]) if quadros else 'none', 'x'.join(esperado))
    if cdb:  # portable: the game's own registry key (Location, the installed folder) is never opened
        chaves = open(os.path.join(pasta, 'cdb.txt'), encoding='utf-8', errors='replace').read()
        resumo += '; %d registry keys opened' % chaves.count('REG ')
        if 'sports interactive' in chaves.lower():
            erro = erro or 'the game opened its registry key (Sports Interactive)'
    if PASTA_CFG:  # portable: the folder written in game.cfg is ignored, the saves stay in the game folder
        resumo += '; save folder %r' % saves
        if saves is None or os.path.normcase(os.path.abspath(saves)).startswith(os.path.normcase(os.path.abspath(PASTA_CFG))) \
                or not os.path.normcase(os.path.abspath(saves)).startswith(os.path.normcase(pasta)):
            erro = erro or 'the save folder is %r, not in the game folder' % saves
    if re.search(r'^game mutex: .*', texto, re.M):
        resumo += '; ' + re.search(r'^game mutex: (.*)', texto, re.M).group(1)
    return erro is None and tirou, (erro or 'ran %d s, no STOP (%d log lines)' % (segundos, texto.count('\n'))) + resumo


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--1080', dest='mil_e_oitenta', action='store_true')
    ap.add_argument('--teste', choices=['config', 'novo', 'carga', 'todos'], default='todos')
    ap.add_argument('--game-cfg', default=r'D:\Sistemas\CM0102\copias\bancada9\jogo_testes\game.cfg',
                    help='the preferences of novo and carga (sound off: no sound on the speakers)')
    ap.add_argument('--sav', default=SAV)
    ap.add_argument('--segundos', type=int, default=300)
    ap.add_argument('--exe-rust', default=os.path.join(R, 'exe', ALVO, 'cm0102-rust.exe'))
    ap.add_argument('--origem', default=ORIGEM)
    ap.add_argument('--pasta', default=PASTA)
    ap.add_argument('--dll', action='store_true', help='the reference: the original exe (cm0102-portatil.exe or cm0102-1080.exe, '
                    'from --originais) with the Rust ddraw.dll, in the same conditions')
    ap.add_argument('--cdb', action='store_true', help='under cdb (the Windows Kits x86 debugger): a crash leaves cdb.txt and queda.dmp')
    ap.add_argument('--original', action='store_true', help='with --dll: CM_ORIGINAL=1, every routine stays the original '
                    '(the 1080 exe\'s own code with our video layer: the reference picture of the 1080)')
    ap.add_argument('--puro', action='store_true', help='with --dll: the original exe alone, without our ddraw.dll (its own video)')
    ap.add_argument('--gdi', action='store_true', help='with --dll: the GDI exe (cm0102_GDI-portatil.exe), whose own video '
                    'draws through GDI and can be photographed on the test desktop (the DirectDraw one cannot)')
    ap.add_argument('--mesa', default='cm0102_normal_exe', help='the test desktop: two runs at the same time need two names')
    ap.add_argument('--pasta-cfg', help='novo and carga: game.cfg keeps this folder as the user folder (portable: ignored, '
                    'the saves stay in the game folder; the folder exists and has no save)')
    ap.add_argument('--originais', default=r'D:\Sistemas\CM0102\copias\bancada9\jogo_testes')
    a = ap.parse_args()
    exe = 'cm0102-rust-1080.exe' if a.mil_e_oitenta else 'cm0102-rust.exe'
    origem_exe = a.exe_rust
    if a.dll:
        exe = 'cm0102-1080.exe' if a.mil_e_oitenta else ('cm0102_GDI-portatil.exe' if a.gdi else 'cm0102-portatil.exe')
        origem_exe = os.path.join(a.originais, exe)
    pasta = os.path.abspath(a.pasta)
    if os.path.normcase(pasta) == os.path.normcase(os.path.abspath(a.origem)):
        simular.falha('the test folder must not be the clean installation itself')
    ok_lab, motivo = laboratorio.pode_rodar()
    if not ok_lab:
        simular.falha('not started: ' + motivo)
    preparar(pasta, a.origem)
    global ESCALA, MIL_E_OITENTA, MESA, PASTA_CFG
    ESCALA, MIL_E_OITENTA, MESA, PASTA_CFG = not a.gdi, a.mil_e_oitenta, a.mesa, a.pasta_cfg
    resultado = 0
    with laboratorio.Trava('CM0102 normal_exe.py'):
        for teste in (('config', 'novo', 'carga') if a.teste == 'todos' else (a.teste,)):
            limpar(pasta)
            shutil.copy2(origem_exe, os.path.join(pasta, exe))
            if a.dll and not a.puro:
                shutil.copy2(os.path.join(R, 'rust', ALVO, 'ddraw.dll'), os.path.join(pasta, 'ddraw.dll'))
            try:
                cliques = ()
                if teste == 'config':
                    extra = ''
                    # Game Settings (no game.cfg): Sound Off, then Ok (800 x 600 layout); the game writes game.cfg
                    cliques = ((40, 521, 295), (42, 660, 524))
                else:
                    shutil.copy2(a.game_cfg, os.path.join(pasta, 'game.cfg'))
                    if a.pasta_cfg:  # the user folder field: magic, options, language (4 each), currency (1), auto save (2)
                        os.makedirs(a.pasta_cfg, exist_ok=True)
                        with open(os.path.join(pasta, 'game.cfg'), 'r+b') as f:
                            f.seek(15)
                            f.write(a.pasta_cfg.encode('mbcs').ljust(0x104, b'\0')[:0x104])
                if teste == 'novo':
                    with open(os.path.join(pasta, 'auto_setup.cfg'), 'w', newline='\r\n') as f:
                        f.write('\n'.join(simular.linhas_carreira()) + '\n')
                    extra = ''
                elif teste == 'carga':
                    shutil.copy2(a.sav, os.path.join(pasta, 'teste.sav'))
                    extra = '-load teste.sav'
                ok, texto = rodar(pasta, exe, extra, a.segundos, teste, cliques,
                                  (CDB, os.path.dirname(a.exe_rust)) if a.cdb else None,
                                  {'CM_ORIGINAL': '1'} if a.original else None)
                if cliques and 'game.cfg' not in texto:
                    ok, texto = False, texto + ' (the game did not write game.cfg after Ok)'
            finally:
                limpar(pasta)
            print('%s %s: %s %s' % (exe, teste, 'OK' if ok else 'FAILED', texto))
            resultado |= not ok
    return resultado


if __name__ == '__main__':
    sys.exit(main())
