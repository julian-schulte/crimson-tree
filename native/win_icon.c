#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdint.h>
#include <stddef.h>

typedef struct {
    DWORD pid;
    HWND found;
} FindWinCtx;

static BOOL CALLBACK enum_proc(HWND hwnd, LPARAM lparam) {
    FindWinCtx *ctx = (FindWinCtx *)lparam;
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid == ctx->pid && GetWindow(hwnd, GW_OWNER) == NULL) {
        if (IsWindowVisible(hwnd) || ctx->found == NULL) {
            ctx->found = hwnd;
            if (IsWindowVisible(hwnd)) return FALSE;
        }
    }
    return TRUE;
}

int32_t ct_set_window_icon(const uint8_t *path_utf8, size_t path_len) {
    if (!path_utf8 || path_len == 0 || path_len > 2048) return 0;

    int wlen = MultiByteToWideChar(CP_UTF8, 0, (const char *)path_utf8, (int)path_len, NULL, 0);
    if (wlen <= 0 || wlen >= 1024) return 0;

    WCHAR wpath[1024];
    MultiByteToWideChar(CP_UTF8, 0, (const char *)path_utf8, (int)path_len, wpath, wlen);
    wpath[wlen] = L'\0';

    HICON h_big = (HICON)LoadImageW(NULL, wpath, IMAGE_ICON, 32, 32, LR_LOADFROMFILE);
    HICON h_small = (HICON)LoadImageW(NULL, wpath, IMAGE_ICON, 16, 16, LR_LOADFROMFILE);
    if (!h_big && !h_small) return 0;

    FindWinCtx ctx;
    ctx.pid = GetCurrentProcessId();
    ctx.found = NULL;
    EnumWindows(enum_proc, (LPARAM)&ctx);
    if (!ctx.found) {
        if (h_big) DestroyIcon(h_big);
        if (h_small) DestroyIcon(h_small);
        return 0;
    }

    if (h_big) {
        SendMessageW(ctx.found, WM_SETICON, ICON_BIG, (LPARAM)h_big);
        SetClassLongPtrW(ctx.found, GCLP_HICON, (LONG_PTR)h_big);
    }
    if (h_small) {
        SendMessageW(ctx.found, WM_SETICON, ICON_SMALL, (LPARAM)h_small);
        SetClassLongPtrW(ctx.found, GCLP_HICONSM, (LONG_PTR)h_small);
    }
    return 1;
}
#else
#include <stdint.h>
#include <stddef.h>

int32_t ct_set_window_icon(const uint8_t *path_utf8, size_t path_len) {
    (void)path_utf8;
    (void)path_len;
    return 0;
}
#endif
