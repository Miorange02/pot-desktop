"""Package the Windows GNU release built from desktop/, including the native uninstaller."""

from pathlib import Path
import json
import os
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile

root = Path(__file__).resolve().parents[1]
target = root / "src-tauri/target/x86_64-pc-windows-gnu/release"
out = Path(sys.argv[1]) if len(sys.argv) > 1 else target
out.mkdir(parents=True, exist_ok=True)
version = json.loads((root / "package.json").read_text(encoding="utf8"))["version"]
archive = out / f"pico-Windows-x64-{version}-Portable.zip"
setup = out / f"pico-Windows-x64-{version}-Setup.exe"
icon = root / "src-tauri/icons/icon.ico"
resource = target / 'uninstall-icon.o'
with TemporaryDirectory() as tmp:
    rc = Path(tmp) / 'icon.rc'
    rc.write_text(f'1 ICON "{icon.as_posix()}"\n', encoding='utf-8')
    subprocess.run([os.environ.get('MINGW_WINDRES', 'x86_64-w64-mingw32-windres'),
                    str(rc), '-O', 'coff', '-o', str(resource)], check=True)
subprocess.run(
    [
        os.environ.get("MINGW_CC", "x86_64-w64-mingw32-gcc"),
        "-municode",
        "-mwindows",
        "-Os",
        "-s",
        "-Wall",
        "-finput-charset=UTF-8",
        str(root / "windows/uninstall.c"),
        str(resource),
        "-ladvapi32", "-lshell32",
        "-o",
        str(target / "uninstall.exe"),
    ],
    check=True,
)
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as package:
    for filename in ["pico.exe", "WebView2Loader.dll", "uninstall.exe"]:
        with (target / filename).open("rb") as f:
            assert f.read(2) == b"MZ"
        package.write(target / filename, "pico/" + filename)
    package.writestr("pico/pico.portable", "pico portable " + version)
    package.write(root.parent / "LICENSE", "pico/LICENSE.txt")
    instructions = (root.parent / "README.md").read_text(encoding="utf-8").split("## 开发")[0]
    package.writestr(
        "pico/使用说明.txt",
        "\ufeff"
        + instructions
        + "\nhttps://github.com/Miorange02/pot-desktop/tree/main/desktop\n",
    )
    package.write(root / "src-tauri/services/dictionary/LICENSE", "pico/licenses/ECDICT.txt")
    for notice in sorted((root/"windows/licenses").glob("*.txt")):
        package.write(notice,"pico/licenses/"+notice.name)
    for source, license in [
        ("svelte", "LICENSE.md"),
        ("@lucide/svelte", "LICENSE"),
        ("@tauri-apps/api", "LICENSE-MIT"),
    ]:
        package.write(
            root / "node_modules" / source / license,
            "pico/licenses/" + source.replace("/", "-") + ".txt",
        )
with zipfile.ZipFile(archive) as package:
    assert package.testzip() is None
    print(archive, len(package.namelist()), archive.stat().st_size)

with TemporaryDirectory() as tmp:
    with zipfile.ZipFile(archive) as package:
        package.extractall(tmp)
    source = Path(tmp) / "pico"
    (source / "pico.portable").unlink()
    (source / "pico.installed").write_text("pico installed " + version, encoding="ascii")
    subprocess.run(["makensis", "-V2", f"-DVERSION={version}", f"-DOUTPUT={setup.resolve()}",
                    f"-DSOURCE={source}", str(root / "windows/installer.nsi")], check=True)
    print(setup, setup.stat().st_size)
