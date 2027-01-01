"""Probe a locally built pico ZIP in an isolated Wine desktop. Never run third-party archives.
Set WINEPREFIX to a disposable, initialized 64-bit test profile. Requires Xvfb and MinGW.
"""
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

env = os.environ.copy()
seed=Path(env['WINEPREFIX'])
assert (seed/'drive_c/windows/system32').is_dir()
with tempfile.TemporaryDirectory(prefix='pot-tray-test-') as directory:
    root=Path(directory)
    shutil.copytree(seed,root/'windows',symlinks=True,ignore=shutil.ignore_patterns('wineserver'))
    env['WINEPREFIX']=str(root/'windows')
    with zipfile.ZipFile(sys.argv[1]) as z:
        for name in z.namelist():
            assert name.startswith("pico/") and ".." not in Path(name).parts
            z.extract(name,root)
    app=root/'pico'
    (app/'_test_profile').touch()
    (app/'picoData').mkdir()
    (app/'picoData/setup-0.3').touch()
    (app/'picoData/hotkeys.json').write_text('["Alt+Q","Alt+W","Alt+E","Alt+R","","","","","Alt+P"]',encoding="utf-8")
    (app/'picoExports').mkdir()
    (app/'picoExports/words.csv').write_bytes(b'kept')
    # Second launch from a different portable directory, same login session.
    other=root/'Copy'
    other.mkdir()
    for name in ('pico.exe','pico.portable','WebView2Loader.dll'):
        shutil.copyfile(app/name,other/name)
    harness=app/'test.exe'
    subprocess.run([os.environ.get('MINGW_CC','x86_64-w64-mingw32-gcc'),'-Os','-Wall','-Werror',str(Path(__file__).with_suffix('.c')),'-lpsapi','-ladvapi32','-o',str(harness)],check=True)
    xvfb=subprocess.Popen([os.environ.get('XVFB','Xvfb'),'-displayfd','1','-screen','0','1024x768x24','-nolisten','tcp'],stdout=subprocess.PIPE,text=True)
    try:
        display=xvfb.stdout.readline().strip()
        if not display.isdigit():raise RuntimeError("Xvfb failed")
        env['DISPLAY']=':'+display
        subprocess.run([env['WINELOADER'],str(harness)],cwd=app,env=env,timeout=65,check=True)
        assert not (other/'picoData/profile.id').exists()
        assert (app/'picoExports/words.csv').read_bytes()==b'kept'
        left={str(f.relative_to(app)) for f in app.rglob('*') if f.is_file()}
        assert left=={'_test_profile','test.exe','picoExports/words.csv'},left
        print("All bundle files removed. Test export intact.")
    finally:
        subprocess.run([env.get('WINESERVER','wineserver'),'-k'],env=env,timeout=15)
        xvfb.terminate()
        xvfb.wait(10)
