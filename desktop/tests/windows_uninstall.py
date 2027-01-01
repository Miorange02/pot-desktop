"""MinGW + Wine smoke tests of the uninstaller against generated temporary profiles.

Needs an isolated WINEPREFIX and a 64-bit WINELOADER. The test binary stubs
only the confirmation dialogs. Never distribute this test executable.
"""
import os
from pathlib import Path
import subprocess
import tempfile
import time

root=Path(__file__).resolve().parents[1]
loader=os.environ['WINELOADER']
assert os.environ.get('WINEPREFIX') and Path(loader).is_file()
driver=r'''
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
static int response(HWND w, const wchar_t *msg, const wchar_t *title, UINT style) {
    if(GetFileAttributesW(L"_POT_TEMP_TEST_")==INVALID_FILE_ATTRIBUTES) return IDCANCEL;
    if((style & MB_TYPEMASK)==MB_OKCANCEL)return IDOK;
    if((style & MB_TYPEMASK)==MB_YESNOCANCEL){
        if(GetFileAttributesW(L"cancel")!=INVALID_FILE_ATTRIBUTES)return IDCANCEL;
        if(GetFileAttributesW(L"clear")!=INVALID_FILE_ATTRIBUTES)return IDYES;
        return IDNO;
    }
    return IDOK;
}
#define MessageBoxW response
#include "uninstall.c"
'''
with tempfile.TemporaryDirectory(prefix='pot-smoke-') as temp:
    base=Path(temp)
    harness=base/'driver.c'
    harness.write_text(driver,encoding='utf8')
    subprocess.run([os.environ.get('MINGW_CC','x86_64-w64-mingw32-gcc'),'-Wall','-Werror','-municode','-mwindows','-Os','-finput-charset=UTF-8','-I',str(root/'windows'),str(harness),'-ladvapi32','-lshell32','-o',str(base/'driver.exe')],check=True)
    for mode in ['cancel','wrong-marker','keep','clear','installed']:
        profile=base/('pico test & 便携 '+mode)
        profile.mkdir()
        def create(name,data=b'fixture'):
            path=profile/name
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(data)
            return path
        program=['pico.exe','WebView2Loader.dll','LICENSE.txt','使用说明.txt','licenses/ECDICT.txt','licenses/QuickJS.txt','licenses/rquickjs.txt','licenses/zip.txt','licenses/selection.txt','licenses/enigo.txt','licenses/arboard.txt','licenses/winreg.txt']
        user=['picoExports/custom.csv','readme.keep','licenses/my-license.txt','picoData/notes.txt','picoData/Plugins/personal.potext','picoData/Plugins/plugin-mine.potext']
        data=['picoData/Plugins/plugin-'+'2'*32+'.potext','picoData/setup-0.3','picoData/WebView/Default/Cache/record','picoData/hotkeys.tmp','picoData/hotkeys.json']
        for item in program+user+data+[mode,'_POT_TEMP_TEST_']:create(item)
        create('picoData/profile.id',b'0'*32)
        marker='pico.installed' if mode=='installed' else 'pico.portable'
        create(marker,b'pico installed 0.9.7' if mode=='installed' else b'not a portable profile' if mode=='wrong-marker' else b'pico portable 0.9.0')
        exe=create('uninstall.exe',(base/'driver.exe').read_bytes())
        result=subprocess.run([loader,str(exe)],cwd=base,timeout=60)
        assert result.returncode==int(mode=='wrong-marker'),(mode,result.returncode)
        removed=mode in ('clear','keep','installed')
        for name in program+[marker]:
            assert (profile/name).exists()!=removed,(mode,name)
        for name in data+['picoData/profile.id']:
            assert (profile/name).exists()==(mode!='clear'),(mode,name)
        assert all((profile/name).read_bytes()==b'fixture' for name in user)
        if removed:
            for _ in range(50):
                if not exe.exists():break
                time.sleep(0.05)
        assert exe.exists()!=removed,(mode,'self cleanup')
        print('OK',mode,flush=True)
