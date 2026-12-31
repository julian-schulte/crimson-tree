#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <stdint.h>
#include <stddef.h>

#ifndef FILE_ATTRIBUTE_RECALL_ON_OPEN
#define FILE_ATTRIBUTE_RECALL_ON_OPEN 0x00040000
#endif
#ifndef FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
#define FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS 0x00400000
#endif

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

static int utf8_to_wide(const uint8_t *src, size_t len, WCHAR *dst, int dst_cap) {
    if (!src || len == 0) {
        if (dst_cap > 0) dst[0] = L'\0';
        return 0;
    }
    if (len > 4096) return -1;
    int wlen = MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, NULL, 0);
    if (wlen <= 0 || wlen >= dst_cap) return -1;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, dst, wlen);
    dst[wlen] = L'\0';
    return wlen;
}

static uint64_t fallback_alloc(uint64_t logical_size, uint64_t cluster_size) {
    if (logical_size == 0) return 0;
    if (logical_size < 700ULL) return logical_size;
    if (cluster_size == 0) return logical_size;
    uint64_t rem = logical_size % cluster_size;
    return rem == 0 ? logical_size : logical_size + (cluster_size - rem);
}

/* Thread-safe Win32 physical on-disk allocated size (handles NTFS sparse, compressed, and cloud files). */
uint64_t ct_allocated_size(
    const uint8_t *path_utf8,
    size_t path_len,
    uint64_t logical_size,
    uint64_t cluster_size
) {
    if (logical_size == 0) return 0;
    WCHAR wpath[1024];
    int wlen = utf8_to_wide(path_utf8, path_len, wpath, 1024);
    if (wlen <= 0) return fallback_alloc(logical_size, cluster_size);

    DWORD attr = GetFileAttributesW(wpath);
    if (attr == INVALID_FILE_ATTRIBUTES) {
        return fallback_alloc(logical_size, cluster_size);
    }

    const DWORD special_mask = FILE_ATTRIBUTE_SPARSE_FILE
        | FILE_ATTRIBUTE_COMPRESSED
        | FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

    if ((attr & special_mask) != 0 || logical_size >= 1048576ULL) {
        SetLastError(NO_ERROR);
        DWORD hi = 0;
        DWORD lo = GetCompressedFileSizeW(wpath, &hi);
        if (lo != INVALID_FILE_SIZE || GetLastError() == NO_ERROR) {
            return ((uint64_t)hi << 32) | (uint64_t)lo;
        }
    }
    return fallback_alloc(logical_size, cluster_size);
}

int32_t ct_set_window_icon(const uint8_t *path_utf8, size_t path_len) {
    WCHAR wpath[1024];
    if (utf8_to_wide(path_utf8, path_len, wpath, 1024) <= 0) return 0;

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

int32_t ct_is_admin(void) {
    HANDLE token = NULL;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) {
        return 0;
    }
    TOKEN_ELEVATION elev;
    elev.TokenIsElevated = 0;
    DWORD out_len = 0;
    BOOL ok = GetTokenInformation(token, TokenElevation, &elev, sizeof(elev), &out_len);
    CloseHandle(token);
    return (ok && elev.TokenIsElevated != 0) ? 1 : 0;
}

int32_t ct_relaunch_admin(
    const uint8_t *exe_utf8,
    size_t exe_len,
    const uint8_t *args_utf8,
    size_t args_len,
    int32_t wait_for_exit
) {
    WCHAR wexe[1024];
    WCHAR wargs[2048];
    if (utf8_to_wide(exe_utf8, exe_len, wexe, 1024) <= 0) return 0;
    if (args_len > 0) {
        if (utf8_to_wide(args_utf8, args_len, wargs, 2048) < 0) return 0;
    } else {
        wargs[0] = L'\0';
    }

    SHELLEXECUTEINFOW sei;
    ZeroMemory(&sei, sizeof(sei));
    sei.cbSize = sizeof(sei);
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.hwnd = NULL;
    sei.lpVerb = L"runas";
    sei.lpFile = wexe;
    sei.lpParameters = (wargs[0] != L'\0') ? wargs : NULL;
    sei.nShow = SW_SHOWNORMAL;

    if (!ShellExecuteExW(&sei)) {
        return 0;
    }
    if (sei.hProcess) {
        if (wait_for_exit != 0) {
            WaitForSingleObject(sei.hProcess, INFINITE);
        }
        CloseHandle(sei.hProcess);
    }
    return 1;
}
#else
#include <stdint.h>
#include <stddef.h>

uint64_t ct_allocated_size(const uint8_t *path_utf8, size_t path_len, uint64_t logical_size, uint64_t cluster_size) {
    (void)path_utf8; (void)path_len;
    if (logical_size == 0 || cluster_size == 0) return logical_size;
    uint64_t rem = logical_size % cluster_size;
    return rem == 0 ? logical_size : logical_size + (cluster_size - rem);
}

int32_t ct_set_window_icon(const uint8_t *path_utf8, size_t path_len) {
    (void)path_utf8; (void)path_len;
    return 0;
}

int32_t ct_is_admin(void) { return 0; }

int32_t ct_relaunch_admin(const uint8_t *exe_utf8, size_t exe_len, const uint8_t *args_utf8, size_t args_len, int32_t wait_for_exit) {
    (void)exe_utf8; (void)exe_len; (void)args_utf8; (void)args_len; (void)wait_for_exit;
    return 0;
}
#endif
