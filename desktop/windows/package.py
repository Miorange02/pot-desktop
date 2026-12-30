"""Package the Windows GNU release built from desktop/, including the native uninstaller."""

from pathlib import Path
import json
import os
import subprocess
import sys
import zipfile

root = Path(__file__).resolve().parents[1]
target = root / "src-tauri/target/x86_64-pc-windows-gnu/release"
out = Path(sys.argv[1]) if len(sys.argv) > 1 else target
out.mkdir(parents=True, exist_ok=True)
version = json.loads((root / "package.json").read_text(encoding="utf8"))["version"]
archive = out / f"Pot-Windows-x64-{version}-Portable.zip"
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
        "-ladvapi32",
        "-o",
        str(target / "uninstall.exe"),
    ],
    check=True,
)
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as package:
    for filename in ["pot.exe", "WebView2Loader.dll", "uninstall.exe"]:
        with (target / filename).open("rb") as f:
            assert f.read(2) == b"MZ"
        package.write(target / filename, "Pot/" + filename)
    package.writestr("Pot/Pot.portable", "Pot portable " + version)
    package.write(root.parent / "LICENSE", "Pot/LICENSE.txt")
    instructions = (root / "README.md").read_text(encoding="utf-8").split("## 开发")[0]
    package.writestr(
        "Pot/使用说明.txt",
        "\ufeff"
        + instructions
        + "\nhttps://github.com/Miorange02/pot-desktop/tree/mio-rewrite/desktop\n",
    )
    for source, license in [
        ("svelte", "LICENSE.md"),
        ("@lucide/svelte", "LICENSE"),
        ("@tauri-apps/api", "LICENSE-MIT"),
    ]:
        package.write(
            root / "node_modules" / source / license,
            "Pot/licenses/" + source.replace("/", "-") + ".txt",
        )
with zipfile.ZipFile(archive) as package:
    assert package.testzip() is None
    print(archive, len(package.namelist()), archive.stat().st_size)
