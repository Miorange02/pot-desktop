// Automated smoke test. Only targets the test process started in a throwaway profile.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <wincred.h>
#include <stdio.h>
#include <psapi.h>
#include <wchar.h>
static DWORD pid;
static HWND tray, popup, dialog;
static BOOL CALLBACK inspect(HWND h, LPARAM verbose) {
    DWORD owner=0;
    GetWindowThreadProcessId(h,&owner);
    if (owner!=pid) return TRUE;
    WCHAR name[256]={0};
    GetClassNameW(h,name,255);
    if(verbose)printf("window %p %ls\n",(void*)h,name);
    if(!wcscmp(name,L"pico.Reader.Tray"))tray=h;
    if(!wcscmp(name,L"#32770")&&IsWindowVisible(h))dialog=h;
    if(!wcscmp(name,L"#32768")&&IsWindowVisible(h))popup=h;
    return TRUE;
}
static int hotkeys(void){
    char letters[]="QWER";
    int mask=0;
    for(int i=0;i<4;i++){
        if(RegisterHotKey(NULL,100+i,MOD_ALT,letters[i]))UnregisterHotKey(NULL,100+i);
        else mask|=1<<i;
    }
    return mask;
}
static int bound_pause(void){
    if(!RegisterHotKey(NULL,104,MOD_ALT,'P'))return 1;
    UnregisterHotKey(NULL,104);
    return 0;
}
// The Python harness runs this in an isolated Xvfb/Wine desktop with no other clients.
static int toggle(int mask){
    INPUT keys[4]={0};
    for(int i=0;i<4;i++){
        keys[i].type=INPUT_KEYBOARD;
        keys[i].ki.wVk=(i==0||i==3)?VK_MENU:'P';
        keys[i].ki.dwFlags=(i<2)?0:KEYEVENTF_KEYUP;
    }
    if(SendInput(4,keys,sizeof(INPUT))!=4)return 0;
    for(int i=0;i<120&&hotkeys()!=mask;i++)Sleep(15);
    Sleep(80);
    return (hotkeys()==mask && bound_pause());
}
static int menu(int position){
    popup=NULL;
    PostMessageW(tray,WM_APP+71,1,WM_RBUTTONUP);
    for(int i=0;i<150&&!popup;i++){Sleep(10);EnumWindows(inspect,0);}
    if(!popup) {EnumWindows(inspect,1);return 0;}
    printf("Tray context menu visible\n");
    PostMessageW(tray,WM_KEYDOWN,VK_END,0);
    Sleep(45);
    if(position==10){PostMessageW(tray,WM_KEYDOWN,VK_UP,0);Sleep(45);}
    PostMessageW(tray,WM_KEYDOWN,VK_RETURN,0);
    for(int i=0;i<100&&IsWindowVisible(popup);i++) Sleep(10);
    Sleep(250);
    return 1;
}
// Exercise the packaged uninstaller and the real Windows confirmation dialogs,
// in the *same* temporary Wine profile used for the tray test.
static int test_remove(void) {
    char profile[33]={0},target[80];
    FILE *f=fopen("picoData\\profile.id","rb");
    if(!f||fread(profile,1,32,f)!=32)return 20;
    fclose(f);
    if(strspn(profile,"0123456789abcdef")!=32)return 21;
    snprintf(target,sizeof(target),"Pot.Reader.%s.ui-test",profile);
    CREDENTIALA fake={.Type=CRED_TYPE_GENERIC,.TargetName=target,
        .CredentialBlobSize=7,.CredentialBlob=(BYTE*)"fixture",
        .Persist=CRED_PERSIST_LOCAL_MACHINE,.UserName="pico test"};
    if(!CredWriteA(&fake,0))return 22;
    PCREDENTIALA item=NULL;
    if(!CredReadA(target,CRED_TYPE_GENERIC,0,&item))return 23;
    CredFree(item);
    STARTUPINFOW si={.cb=sizeof(si)};
    PROCESS_INFORMATION pi={0};
    WCHAR cmd[]=L"uninstall.exe";
    if(!CreateProcessW(L".\\uninstall.exe",cmd,NULL,NULL,FALSE,0,NULL,NULL,&si,&pi))return 24;
    pid=pi.dwProcessId;
    int answer[]={IDOK,IDYES,IDOK};
    int result=25;
    for(int i=0;i<3;i++){
        dialog=NULL;
        for(int j=0;j<300&&!dialog;j++){Sleep(10);EnumWindows(inspect,0);}
        if(!dialog||!GetDlgItem(dialog,answer[i]))goto finish;
        printf("Uninstall dialog %d visible\n",i+1);
        PostMessageW(GetDlgItem(dialog,answer[i]),BM_CLICK,0,0);
        for(int j=0;j<100&&IsWindowVisible(dialog);j++)Sleep(10);
    }
    if(WaitForSingleObject(pi.hProcess,3000)!=WAIT_OBJECT_0)goto finish;
    DWORD code=0;
    if(!GetExitCodeProcess(pi.hProcess,&code)||code!=0)goto finish;
    result=26;
    if(CredReadA(target,CRED_TYPE_GENERIC,0,&item)){CredFree(item);goto finish;}
    if(GetLastError()!=ERROR_NOT_FOUND)goto finish;
    for(int j=0;j<250&&GetFileAttributesW(L"uninstall.exe")!=INVALID_FILE_ATTRIBUTES;j++)Sleep(15);
    printf("Removed temporary profile credential and exited normally\n");
    result=0;
finish:
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    return result;
}
// A duplicate must exit cleanly and leave the original owner and hotkeys intact.
static int relaunch(HANDLE original, LPCWSTR path) {
    STARTUPINFOW si={.cb=sizeof(si)};
    PROCESS_INFORMATION child={0};
    if(!CreateProcessW(path,NULL,NULL,NULL,FALSE,0,NULL,NULL,&si,&child))return 0;
    DWORD code=1;
    BOOL ok=WaitForSingleObject(child.hProcess,12000)==WAIT_OBJECT_0 &&
        GetExitCodeProcess(child.hProcess,&code) && code==0 &&
        WaitForSingleObject(original,150)==WAIT_TIMEOUT && IsWindow(tray) && hotkeys()==15;
    printf("Duplicate pid %lu, status %lu, original pid %lu retained: %d\n",
           child.dwProcessId,code,pid,ok);
    CloseHandle(child.hThread);
    CloseHandle(child.hProcess);
    return ok;
}
// Wine has no WebView2 runtime. The activation callback can block on its
// initialization dialog, so run the relaunch check in a fresh temporary process
// after independently exercising normal tray shutdown.
static BOOL CALLBACK check_runtime(HWND control, LPARAM found) {
    WCHAR text[512]={0};
    SendMessageW(control,WM_GETTEXT,512,(LPARAM)text);
    if(wcsstr(text,L"Could not find the WebView2 Runtime")){
        *(BOOL*)found=TRUE;
        return FALSE;
    }
    return TRUE;
}
static int test_instance(void) {
    STARTUPINFOW si={.cb=sizeof(si)};
    PROCESS_INFORMATION pi={0};
    if(!CreateProcessW(L".\\pico.exe",NULL,NULL,NULL,FALSE,0,NULL,NULL,&si,&pi))return 0;
    tray=NULL;
    pid=pi.dwProcessId;
    for(int i=0;i<400&&!tray;i++){Sleep(10);EnumWindows(inspect,0);}
    int ok=tray && relaunch(pi.hProcess,L".\\pico.exe") &&
           relaunch(pi.hProcess,L"..\\Copy\\pico.exe");
    dialog=NULL;
    EnumWindows(inspect,0);
    if(dialog){
        BOOL missing=FALSE;
        EnumChildWindows(dialog,check_runtime,(LPARAM)&missing);
        printf("Wine activation dialog confirms missing WebView2: %d\n",missing);
        if(!missing)ok=0;
    }
    TerminateProcess(pi.hProcess,0);
    WaitForSingleObject(pi.hProcess,5000);
    CloseHandle(pi.hProcess);CloseHandle(pi.hThread);
    return ok;
}
int main(void) {
    setbuf(stdout,NULL);
    STARTUPINFOW si={.cb=sizeof(si)};
    PROCESS_INFORMATION pi={0};
    if(!GetProcAddress(GetModuleHandleW(L"ntdll.dll"),"wine_get_version"))return 6;
    if(GetFileAttributesW(L"_test_profile")==INVALID_FILE_ATTRIBUTES)return 7;
    int before=hotkeys();
    printf("Before %d\n",before);
    WCHAR cmd[]=L"pico.exe";
    ULONGLONG start=GetTickCount64();
    if(!CreateProcessW(L".\\pico.exe",cmd,NULL,NULL,FALSE,0,NULL,NULL,&si,&pi))return 8;
    pid=pi.dwProcessId;
    int result=1;
    for(int i=0;i<200&&!tray;i++){
        EnumWindows(inspect,0);
        if(WaitForSingleObject(pi.hProcess,15)==WAIT_OBJECT_0)break;
    }
    printf("Tray owner ready after %llu ms, Alt QWER mask %d\n",GetTickCount64()-start,hotkeys());
    if(!tray){EnumWindows(inspect,1);goto out;}
    Sleep(200);
    PROCESS_MEMORY_COUNTERS mem={.cb=sizeof(mem)};
    if(GetProcessMemoryInfo(pi.hProcess,&mem,sizeof(mem)))printf("Working set %lu KB\n",(unsigned long)(mem.WorkingSetSize/1024));
    if(hotkeys()!=15||before||!bound_pause())goto out;
    if(!toggle(0)||!toggle(15)){printf("Alt+P did not toggle bindings, mask %d\n",hotkeys());goto out;}
    printf("Global pause shortcut suspended and restored all four bindings\n");
    if(!menu(10)||hotkeys()!=0){printf("Pause failed, mask %d\n",hotkeys());goto out;}
    printf("Paused, Alt QWER released\n");
    if(!menu(10)||hotkeys()!=15){printf("Resume failed, mask %d\n",hotkeys());goto out;}
    printf("Resumed, shortcuts bound\n");
    if(!menu(11)||WaitForSingleObject(pi.hProcess,3000)!=WAIT_OBJECT_0)goto out;
    printf("Exited from tray, mask %d\n",hotkeys());
    result=hotkeys()!=0||bound_pause();
out:;
    DWORD exit=0;GetExitCodeProcess(pi.hProcess,&exit);
    printf("App status %lu\n",exit);
    if(exit==STILL_ACTIVE)TerminateProcess(pi.hProcess,0);
    CloseHandle(pi.hProcess);CloseHandle(pi.hThread);
    if(result || exit!=0)return 1;
    if(!test_instance())return 30;
    return test_remove();
}
