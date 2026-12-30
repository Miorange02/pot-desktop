// Build with MinGW-w64. Always operate relative to this executable, never the caller's directory.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <wincred.h>
#include <wchar.h>
#include <strsafe.h>

static int ask(const wchar_t *msg, UINT style) {
    return MessageBoxW(NULL, msg, L"Pot · 卸载便携版", style | MB_SETFOREGROUND);
}

static BOOL missing(void) {
    DWORD e = GetLastError();
    return e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND;
}

static BOOL discard(const wchar_t *file) {
    return DeleteFileW(file) || missing();
}

static BOOL directory(const wchar_t *name) {
    DWORD attr = GetFileAttributesW(name);
    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) &&
        !(attr & FILE_ATTRIBUTE_REPARSE_POINT);
}

// Only the dedicated WebView profile is recursive. Never follow junctions.
static BOOL remove_profile(const wchar_t *folder) {
    WIN32_FIND_DATAW item;
    wchar_t path[1024];
    if (GetFileAttributesW(folder) == INVALID_FILE_ATTRIBUTES) return missing();
    if (!directory(folder) || FAILED(StringCchPrintfW(path, 1024, L"%ls\\*", folder))) return FALSE;
    HANDLE search = FindFirstFileW(path, &item);
    if (search == INVALID_HANDLE_VALUE) return missing() && RemoveDirectoryW(folder);
    BOOL ok = TRUE;
    do {
        if (!wcscmp(item.cFileName, L".") || !wcscmp(item.cFileName, L"..")) continue;
        if ((item.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) ||
            FAILED(StringCchPrintfW(path, 1024, L"%ls\\%ls", folder, item.cFileName))) {
            ok = FALSE;
            continue;
        }
        if (item.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) ok &= remove_profile(path);
        else ok &= discard(path);
    } while (FindNextFileW(search, &item));
    if (GetLastError() != ERROR_NO_MORE_FILES) ok = FALSE;
    FindClose(search);
    return ok && RemoveDirectoryW(folder);
}

static BOOL clear_secrets(void) {
    char id[33] = {0};
    DWORD len = 0;
    HANDLE f = CreateFileW(L"PotData\\profile.id", GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (f == INVALID_HANDLE_VALUE) return missing();
    BOOL valid = ReadFile(f, id, sizeof id, &len, NULL) && len == 32;
    CloseHandle(f);
    if (!valid) return FALSE;
    for (int i=0; i<32; i++)
        if (!((id[i]>='0' && id[i]<='9') || (id[i]>='a' && id[i]<='f'))) return FALSE;
    char filter[64];
    if (FAILED(StringCchPrintfA(filter, 64, "Pot.Reader.%s.*", id))) return FALSE;
    PCREDENTIALA *list;
    DWORD count;
    if (!CredEnumerateA(filter, 0, &count, &list)) return GetLastError() == ERROR_NOT_FOUND;
    BOOL ok = TRUE;
    for (DWORD i=0; i<count; i++)
        if (list[i]->Type == CRED_TYPE_GENERIC) ok &= !!CredDeleteA(list[i]->TargetName, CRED_TYPE_GENERIC, 0);
    CredFree(list);
    return ok;
}

static BOOL cleanup_self(void) {
    wchar_t shell[MAX_PATH];
    UINT n = GetSystemDirectoryW(shell, MAX_PATH);
    if (!n || n>=MAX_PATH || FAILED(StringCchCatW(shell, MAX_PATH, L"\\cmd.exe"))) return FALSE;
    // The directory is inherited as cwd. No user path is interpolated into the command.
    wchar_t cmd[] = L"cmd.exe /D /Q /C for /L %i in (1,1,500) do @if exist uninstall.exe del /q uninstall.exe 2>nul";
    STARTUPINFOW si = {.cb=sizeof si};
    PROCESS_INFORMATION pi;
    if (!CreateProcessW(shell,cmd,NULL,NULL,FALSE,CREATE_NO_WINDOW,NULL,NULL,&si,&pi)) return FALSE;
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    return TRUE;
}

int WINAPI wWinMain(HINSTANCE app, HINSTANCE prev, PWSTR args, int show) {
    wchar_t dir[MAX_PATH], msg[640];
    DWORD size = GetModuleFileNameW(NULL,dir,MAX_PATH);
    if (!size || size>=MAX_PATH) return 1;
    wchar_t *file = wcsrchr(dir,L'\\');
    if (!file || _wcsicmp(file+1,L"uninstall.exe")) return 1;
    *file = 0;
    if (!SetCurrentDirectoryW(dir) || GetFileAttributesW(L"Pot.portable") == INVALID_FILE_ATTRIBUTES) {
        ask(L"请从 Pot 便携版解压目录运行卸载程序。", MB_ICONERROR);
        return 1;
    }
    StringCchPrintfW(msg,640,L"确定卸载此目录的 Pot、加载器和随包文档？\n\n%ls\n\n下一步可以选择保留个人数据。", dir);
    if (ask(msg,MB_OKCANCEL|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDOK) return 0;
    int mode=ask(L"同时清除这份 Pot 的偏好、快捷键、历史、生词本、WebView 缓存和本机密钥？\n\n是  ·  清除数据（不可恢复）\n否  ·  保留数据，方便以后继续使用\n取消  ·  不卸载", MB_YESNOCANCEL|MB_ICONWARNING|MB_DEFBUTTON2);
    if (mode==IDCANCEL || !mode) return 0;
    if (!discard(L"pot.exe")) {
        ask(L"无法移除程序。请在托盘中退出 Pot，稍后再试。", MB_ICONWARNING);
        return 1;
    }
    BOOL ok = discard(L"WebView2Loader.dll");
    ok &= discard(L"使用说明.txt");
    ok &= discard(L"LICENSE.txt");
    if (directory(L"licenses")) {
        ok &= discard(L"licenses\\svelte.txt");
        ok &= discard(L"licenses\\@lucide-svelte.txt");
        ok &= discard(L"licenses\\@tauri-apps-api.txt");
        RemoveDirectoryW(L"licenses");
    }
    if (mode==IDYES && GetFileAttributesW(L"PotData")!=INVALID_FILE_ATTRIBUTES) {
        if (!directory(L"PotData")) ok=FALSE;
        else {
            ok &= clear_secrets();
            ok &= remove_profile(L"PotData\\WebView");
            ok &= discard(L"PotData\\hotkeys.json");
            ok &= discard(L"PotData\\setup-0.3");
            if (ok) ok &= discard(L"PotData\\profile.id");
            RemoveDirectoryW(L"PotData");
        }
    }
    if (!ok || !discard(L"Pot.portable")) {
        ask(L"部分文件或凭据未清理。请关闭占用文件的程序后再次运行卸载程序。",MB_ICONWARNING);
        return 1;
    }
    ask(mode==IDYES ? L"已卸载 Pot 并清除个人数据。" : L"已卸载 Pot，个人数据已保留。",MB_OK);
    if (!cleanup_self()) ask(L"可手动删除 uninstall.exe。", MB_OK);
    return 0;
}
