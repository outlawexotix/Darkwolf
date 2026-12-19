"""Stage the Chromium runtime listed by GN for the Windows installer."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'chromium/src/out/DarkwolfNinja'
parser = argparse.ArgumentParser()
parser.add_argument('--deps', required=True, type=Path, help='GN desc runtime_deps output')
parser.add_argument('--output', required=True, type=Path, help='New staging directory')
parser.add_argument('--resume', action='store_true', help='Resume a .work/package-* staging directory')
args = parser.parse_args()
stage = args.output.resolve()
if args.resume:
    if stage.parent != ROOT / '.work' or not stage.name.startswith('package-') or not stage.is_dir():
        raise SystemExit('Only existing .work/package-* directories can be resumed.')
else:
    if stage.exists():
        raise SystemExit('Staging directory already exists. Choose a new directory.')
    stage.mkdir(parents=True)
skip = {'.pdb','.lib','.obj','.stamp','.map','.ts','.mts','.md','.py','.info'}
paths = set()
for line in args.deps.read_text(encoding='utf-8-sig').splitlines():
    name = line.strip().removeprefix('./')
    if not name: continue
    rel = PurePosixPath(name)
    if rel.is_absolute() or '..' in rel.parts or ':' in name:
        raise SystemExit(f'Unsafe runtime dependency: {name}')
    if rel.suffix.lower() not in skip:
        paths.add(rel)
def copy_runtime(rel):
    source = OUT.joinpath(*rel.parts)
    if not source.is_file():
        return str(rel)
    dest = stage.joinpath(*rel.parts)
    if args.resume and dest.is_file() and dest.stat().st_size == source.stat().st_size:
        return None
    dest.parent.mkdir(parents=True,exist_ok=True)
    shutil.copy2(source,dest)
    return None
missing = []
with ThreadPoolExecutor(max_workers=12) as pool:
    for count, result in enumerate(pool.map(copy_runtime,sorted(paths,key=str)),1):
        if result: missing.append(result)
        if count % 1000 == 0: print(f'Staged {count}/{len(paths)}',flush=True)
if missing:
    print('Missing GN runtime files:', *missing[:30], sep='\n', file=sys.stderr)
    raise SystemExit(f'{len(missing)} files missing. Build the chrome target before staging.')
for name in ('chrome.exe','chrome.dll','chrome_elf.dll','resources.pak','icudtl.dat','Darkwolf.exe','darkwolf-updater.exe'):
    if not (OUT/name).is_file(): raise SystemExit(f'Missing required build output: {name}')
shutil.copy2(OUT/'Darkwolf.exe',stage/'Darkwolf.exe')
shutil.copy2(OUT/'darkwolf-updater.exe',stage/'darkwolf-updater.exe')
shutil.copy2(ROOT/'target/release/darkwolf-chatgpt-auth.exe',stage/'darkwolf-chatgpt-auth.exe')
shutil.copy2(ROOT/'darkwolf/google-auth/target/release/darkwolf-google-auth.exe',stage/'darkwolf-google-auth.exe')
shutil.copy2(ROOT/'assets/darkwolf.ico',stage/'darkwolf.ico')
shutil.copytree(ROOT/'licenses',stage/'licenses')
shutil.copy2(ROOT/'docs/THIRD_PARTY_NOTICES.md',stage/'THIRD_PARTY_NOTICES.md')
probe = stage/'plugins/native-probe'
(probe/'host').mkdir(parents=True, exist_ok=True)
(probe/'extension').mkdir(exist_ok=True)
for source, destination in (
    (ROOT/'darkwolf/native-host/target/release/darkwolf-native-probe.exe', probe/'host/darkwolf-native-probe.exe'),
    (ROOT/'darkwolf/native-host/register-windows.ps1', probe/'host/register-windows.ps1'),
    (ROOT/'darkwolf/native-host/INSTALL.md', probe/'README.md'),
):
    shutil.copy2(source, destination)
for name in ('manifest.json', 'popup.css', 'popup.html', 'popup.js'):
    shutil.copy2(ROOT/'darkwolf/extensions/native-probe'/name, probe/'extension'/name)
mcp = stage/'plugins/mcp'
mcp.mkdir(parents=True, exist_ok=True)
shutil.copy2(ROOT/'darkwolf/mcp-bridge/target/release/darkwolf-mcp.exe', mcp/'darkwolf-mcp.exe')
shutil.copy2(ROOT/'docs/MCP.md', mcp/'README.md')
subprocess.run([sys.executable,str(ROOT/'scripts/set-windows-icon.py'),str(stage/'chrome.exe'),
                str(ROOT/'assets/darkwolf.ico'),'--chromium'],check=True)
subprocess.run([sys.executable,str(ROOT/'scripts/set-windows-icon.py'),str(stage/'chrome.dll'),
                str(ROOT/'assets/darkwolf.ico'),'--chromium-dll'],check=True)
subprocess.run([sys.executable,str(ROOT/'scripts/verify-windows-icons.py'),str(stage),
                str(ROOT/'assets/darkwolf.ico')],check=True)
print(f'Staged {len(paths)} runtime entries at {stage}',flush=True)
