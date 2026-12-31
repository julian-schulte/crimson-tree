#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>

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

static int utf8_to_wide_buf(const uint8_t *src, size_t len, WCHAR *dst, int dst_cap) {
    if (!src || len == 0) {
        if (dst_cap > 0) dst[0] = L'\0';
        return 0;
    }
    if (len > 32768) return -1;
    int wlen = MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, NULL, 0);
    if (wlen <= 0 || wlen >= dst_cap) return -1;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, dst, wlen);
    dst[wlen] = L'\0';
    return wlen;
}

/* Allocates a Win32 wide path, automatically prepending \\?\ or \\?\UNC\ for paths >= 248 chars. */
static WCHAR *alloc_win_long_path(const uint8_t *src, size_t len) {
    if (!src || len == 0 || len > 32768) return NULL;
    int wlen = MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, NULL, 0);
    if (wlen <= 0 || wlen > 32760) return NULL;

    /* Reserve room for optional "\\?\UNC\" (8 chars) + NUL */
    size_t cap = (size_t)wlen + 12;
    WCHAR *raw = (WCHAR *)HeapAlloc(GetProcessHeap(), 0, cap * sizeof(WCHAR));
    if (!raw) return NULL;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, raw, wlen);
    raw[wlen] = L'\0';

    /* Normalize forward slashes to backslashes for Win32 extended-length prefix compatibility */
    for (int i = 0; i < wlen; i++) {
        if (raw[i] == L'/') raw[i] = L'\\';
    }

    /* Already extended-length? */
    if (wlen >= 4 && raw[0] == L'\\' && raw[1] == L'\\' && (raw[2] == L'?' || raw[2] == L'.') && raw[3] == L'\\') {
        return raw;
    }

    /* Prepend \\?\ for drive paths >= 248 chars, or \\?\UNC\ for UNC paths >= 248 chars */
    if (wlen >= 248) {
        if (wlen >= 2 && raw[0] == L'\\' && raw[1] == L'\\') {
            WCHAR *ext = (WCHAR *)HeapAlloc(GetProcessHeap(), 0, ((size_t)wlen + 10) * sizeof(WCHAR));
            if (!ext) {
                HeapFree(GetProcessHeap(), 0, raw);
                return NULL;
            }
            const WCHAR prefix[] = L"\\\\?\\UNC\\";
            for (int i = 0; i < 8; i++) ext[i] = prefix[i];
            for (int i = 2; i <= wlen; i++) ext[6 + i] = raw[i];
            HeapFree(GetProcessHeap(), 0, raw);
            return ext;
        } else if (wlen >= 3 && raw[1] == L':' && raw[2] == L'\\') {
            WCHAR *ext = (WCHAR *)HeapAlloc(GetProcessHeap(), 0, ((size_t)wlen + 6) * sizeof(WCHAR));
            if (!ext) {
                HeapFree(GetProcessHeap(), 0, raw);
                return NULL;
            }
            ext[0] = L'\\'; ext[1] = L'\\'; ext[2] = L'?'; ext[3] = L'\\';
            for (int i = 0; i <= wlen; i++) ext[4 + i] = raw[i];
            HeapFree(GetProcessHeap(), 0, raw);
            return ext;
        }
    }
    return raw;
}

static int wide_to_utf8_buf(const WCHAR *src, uint8_t *dst, size_t cap) {
    if (!src || !dst || cap == 0) return -1;
    int needed = WideCharToMultiByte(CP_UTF8, 0, src, -1, NULL, 0, NULL, NULL);
    if (needed <= 0) return -1;
    if ((size_t)(needed - 1) > cap) return -1;
    int written = WideCharToMultiByte(CP_UTF8, 0, src, -1, (char *)dst, (int)cap, NULL, NULL);
    if (written <= 0) {
        /* If exact fit without NUL, call with explicit length */
        int wlen = lstrlenW(src);
        written = WideCharToMultiByte(CP_UTF8, 0, src, wlen, (char *)dst, (int)cap, NULL, NULL);
        return written > 0 ? written : -1;
    }
    return written - 1;
}

static uint64_t fallback_alloc(uint64_t logical_size, uint64_t cluster_size) {
    if (logical_size == 0) return 0;
    if (logical_size < 700ULL) return logical_size;
    if (cluster_size == 0) return logical_size;
    uint64_t rem = logical_size % cluster_size;
    return rem == 0 ? logical_size : logical_size + (cluster_size - rem);
}

/* Thread-safe Win32 physical on-disk allocated size (supports >260 char paths, NTFS sparse, compressed & cloud files). */
uint64_t ct_allocated_size(
    const uint8_t *path_utf8,
    size_t path_len,
    uint64_t logical_size,
    uint64_t cluster_size
) {
    if (logical_size == 0) return 0;
    WCHAR *wpath = alloc_win_long_path(path_utf8, path_len);
    if (!wpath) return fallback_alloc(logical_size, cluster_size);

    DWORD attr = GetFileAttributesW(wpath);
    if (attr == INVALID_FILE_ATTRIBUTES) {
        HeapFree(GetProcessHeap(), 0, wpath);
        return fallback_alloc(logical_size, cluster_size);
    }

    const DWORD special_mask = FILE_ATTRIBUTE_SPARSE_FILE
        | FILE_ATTRIBUTE_COMPRESSED
        | FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

    uint64_t result = 0;
    if ((attr & special_mask) != 0 || logical_size >= 1048576ULL) {
        SetLastError(NO_ERROR);
        DWORD hi = 0;
        DWORD lo = GetCompressedFileSizeW(wpath, &hi);
        if (lo != INVALID_FILE_SIZE || GetLastError() == NO_ERROR) {
            result = ((uint64_t)hi << 32) | (uint64_t)lo;
            HeapFree(GetProcessHeap(), 0, wpath);
            return result;
        }
    }
    HeapFree(GetProcessHeap(), 0, wpath);
    return fallback_alloc(logical_size, cluster_size);
}

/* Thread-safe Win32 real volume cluster size via GetVolumePathNameW + GetDiskFreeSpaceW. */
uint64_t ct_get_volume_cluster_size(const uint8_t *path_utf8, size_t path_len) {
    WCHAR *wpath = alloc_win_long_path(path_utf8, path_len);
    if (!wpath) return 4096ULL;

    WCHAR vol_root[MAX_PATH + 16];
    const WCHAR *query_root = wpath;
    if (GetVolumePathNameW(wpath, vol_root, MAX_PATH + 16)) {
        query_root = vol_root;
    }

    DWORD spc = 0, bps = 0, free_cl = 0, total_cl = 0;
    uint64_t cluster = 4096ULL;
    if (GetDiskFreeSpaceW(query_root, &spc, &bps, &free_cl, &total_cl)) {
        uint64_t c = (uint64_t)spc * (uint64_t)bps;
        if (c >= 512ULL && c <= 67108864ULL) {
            cluster = c;
        }
    }
    HeapFree(GetProcessHeap(), 0, wpath);
    return cluster;
}

/* Native Win32 user UI locale (e.g. "de-DE", "en-US") — replaces startup PowerShell call. */
int32_t ct_get_user_locale(uint8_t *out_buf, size_t cap) {
    if (!out_buf || cap == 0) return 0;
    WCHAR wloc[LOCALE_NAME_MAX_LENGTH];
    if (GetUserDefaultLocaleName(wloc, LOCALE_NAME_MAX_LENGTH) <= 0) {
        return 0;
    }
    int n = wide_to_utf8_buf(wloc, out_buf, cap);
    return n > 0 ? (int32_t)n : 0;
}

/* Native Win32 current working directory — replaces startup PowerShell call. */
int32_t ct_get_cwd(uint8_t *out_buf, size_t cap) {
    if (!out_buf || cap == 0) return 0;
    DWORD needed = GetCurrentDirectoryW(0, NULL);
    if (needed == 0 || needed > 32768) return 0;
    WCHAR *wbuf = (WCHAR *)HeapAlloc(GetProcessHeap(), 0, ((size_t)needed + 2) * sizeof(WCHAR));
    if (!wbuf) return 0;
    DWORD got = GetCurrentDirectoryW(needed + 1, wbuf);
    int n = 0;
    if (got > 0) {
        n = wide_to_utf8_buf(wbuf, out_buf, cap);
        if (n < 0) n = 0;
    }
    HeapFree(GetProcessHeap(), 0, wbuf);
    return (int32_t)n;
}

static size_t append_bytes(uint8_t *dst, size_t cap, size_t pos, const char *src, size_t len) {
    if (pos >= cap) return pos;
    size_t avail = cap - pos;
    size_t take = len < avail ? len : avail;
    for (size_t i = 0; i < take; i++) {
        dst[pos + i] = (uint8_t)src[i];
    }
    return pos + take;
}

static size_t append_sanitized_utf8(uint8_t *dst, size_t cap, size_t pos, const WCHAR *wsrc) {
    uint8_t tmp[512];
    int n = wide_to_utf8_buf(wsrc, tmp, sizeof(tmp));
    if (n <= 0) return pos;
    for (int i = 0; i < n && pos < cap; i++) {
        uint8_t b = tmp[i];
        if (b == '\t' || b == '\r' || b == '\n') b = ' ';
        dst[pos++] = b;
    }
    return pos;
}

/* Native Win32 drive enumeration — replaces startup PowerShell Get-PSDrive call.
   Format per line: root\tlabel\tfs_name\ttotal_bytes\tfree_bytes\tcluster_size\tis_removable\n */
int32_t ct_list_drives(uint8_t *out_buf, size_t cap) {
    if (!out_buf || cap == 0) return 0;
    WCHAR drives[1024];
    DWORD len = GetLogicalDriveStringsW(1024, drives);
    if (len == 0 || len >= 1024) return 0;

    size_t pos = 0;
    const WCHAR *p = drives;
    while (*p) {
        UINT dtype = GetDriveTypeW(p);
        if (dtype == DRIVE_FIXED || dtype == DRIVE_REMOVABLE || dtype == DRIVE_REMOTE || dtype == DRIVE_RAMDISK) {
            ULARGE_INTEGER avail, total, free_b;
            avail.QuadPart = 0; total.QuadPart = 0; free_b.QuadPart = 0;
            if (GetDiskFreeSpaceExW(p, &avail, &total, &free_b) && total.QuadPart > 0) {
                WCHAR vol_name[260];
                WCHAR fs_name[64];
                vol_name[0] = L'\0';
                fs_name[0] = L'\0';
                GetVolumeInformationW(p, vol_name, 260, NULL, NULL, NULL, fs_name, 64);

                DWORD spc = 0, bps = 0, fc = 0, tc = 0;
                uint64_t cluster = 4096ULL;
                if (GetDiskFreeSpaceW(p, &spc, &bps, &fc, &tc)) {
                    uint64_t c = (uint64_t)spc * (uint64_t)bps;
                    if (c >= 512ULL && c <= 67108864ULL) cluster = c;
                }

                int is_rem = (dtype == DRIVE_REMOVABLE) ? 1 : 0;
                char numbuf[128];
                pos = append_sanitized_utf8(out_buf, cap, pos, p);
                pos = append_bytes(out_buf, cap, pos, "\t", 1);
                pos = append_sanitized_utf8(out_buf, cap, pos, vol_name);
                pos = append_bytes(out_buf, cap, pos, "\t", 1);
                pos = append_sanitized_utf8(out_buf, cap, pos, fs_name);
                int n = snprintf(
                    numbuf,
                    sizeof(numbuf),
                    "\t%llu\t%llu\t%llu\t%d\n",
                    (unsigned long long)total.QuadPart,
                    (unsigned long long)free_b.QuadPart,
                    (unsigned long long)cluster,
                    is_rem
                );
                if (n > 0) {
                    pos = append_bytes(out_buf, cap, pos, numbuf, (size_t)n);
                }
            }
        }
        while (*p) p++;
        p++;
    }
    return (int32_t)pos;
}

/* Drag-and-Drop folder support via WM_DROPFILES subclass */
static WNDPROC g_orig_wndproc = NULL;
static HWND g_drop_hwnd = NULL;
static SRWLOCK g_drop_lock = SRWLOCK_INIT;
static uint8_t g_dropped_utf8[4096];
static int32_t g_dropped_len = 0;

static LRESULT CALLBACK drop_subclass_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_DROPFILES) {
        HDROP hdrop = (HDROP)wp;
        UINT count = DragQueryFileW(hdrop, 0xFFFFFFFF, NULL, 0);
        if (count > 0) {
            UINT wlen = DragQueryFileW(hdrop, 0, NULL, 0);
            if (wlen > 0 && wlen < 4000) {
                WCHAR *wbuf = (WCHAR *)HeapAlloc(GetProcessHeap(), 0, ((size_t)wlen + 2) * sizeof(WCHAR));
                if (wbuf) {
                    if (DragQueryFileW(hdrop, 0, wbuf, wlen + 1) > 0) {
                        /* If a file was dropped, resolve to its parent directory */
                        DWORD attr = GetFileAttributesW(wbuf);
                        if (attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) == 0) {
                            int idx = (int)wlen - 1;
                            while (idx > 0 && wbuf[idx] != L'\\' && wbuf[idx] != L'/') idx--;
                            if (idx > 0) {
                                if (idx == 2 && wbuf[1] == L':') wbuf[3] = L'\0';
                                else wbuf[idx] = L'\0';
                            }
                        }
                        AcquireSRWLockExclusive(&g_drop_lock);
                        int n = wide_to_utf8_buf(wbuf, g_dropped_utf8, sizeof(g_dropped_utf8));
                        g_dropped_len = n > 0 ? (int32_t)n : 0;
                        ReleaseSRWLockExclusive(&g_drop_lock);
                    }
                    HeapFree(GetProcessHeap(), 0, wbuf);
                }
            }
        }
        DragFinish(hdrop);
        return 0;
    }
    if (g_orig_wndproc) {
        return CallWindowProcW(g_orig_wndproc, hwnd, msg, wp, lp);
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

int32_t ct_enable_file_drop(void) {
    if (g_drop_hwnd != NULL && IsWindow(g_drop_hwnd)) return 1;
    FindWinCtx ctx;
    ctx.pid = GetCurrentProcessId();
    ctx.found = NULL;
    EnumWindows(enum_proc, (LPARAM)&ctx);
    if (!ctx.found) return 0;

    DragAcceptFiles(ctx.found, TRUE);
    WNDPROC prev = (WNDPROC)SetWindowLongPtrW(ctx.found, GWLP_WNDPROC, (LONG_PTR)drop_subclass_proc);
    if (!prev) return 0;
    g_orig_wndproc = prev;
    g_drop_hwnd = ctx.found;
    return 1;
}

int32_t ct_poll_dropped_path(uint8_t *out_buf, size_t cap) {
    if (!out_buf || cap == 0) return 0;
    int32_t len = 0;
    AcquireSRWLockExclusive(&g_drop_lock);
    if (g_dropped_len > 0) {
        size_t take = (size_t)g_dropped_len < cap ? (size_t)g_dropped_len : cap;
        for (size_t i = 0; i < take; i++) {
            out_buf[i] = g_dropped_utf8[i];
        }
        len = (int32_t)take;
        g_dropped_len = 0;
    }
    ReleaseSRWLockExclusive(&g_drop_lock);
    return len;
}

int32_t ct_set_window_icon(const uint8_t *path_utf8, size_t path_len) {
    WCHAR wpath[1024];
    if (utf8_to_wide_buf(path_utf8, path_len, wpath, 1024) <= 0) return 0;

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
    if (utf8_to_wide_buf(exe_utf8, exe_len, wexe, 1024) <= 0) return 0;
    if (args_len > 0) {
        if (utf8_to_wide_buf(args_utf8, args_len, wargs, 2048) < 0) return 0;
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

uint64_t ct_get_volume_cluster_size(const uint8_t *path_utf8, size_t path_len) {
    (void)path_utf8; (void)path_len;
    return 4096ULL;
}

int32_t ct_get_user_locale(uint8_t *out_buf, size_t cap) { (void)out_buf; (void)cap; return 0; }
int32_t ct_get_cwd(uint8_t *out_buf, size_t cap) { (void)out_buf; (void)cap; return 0; }
int32_t ct_list_drives(uint8_t *out_buf, size_t cap) { (void)out_buf; (void)cap; return 0; }
int32_t ct_enable_file_drop(void) { return 0; }
int32_t ct_poll_dropped_path(uint8_t *out_buf, size_t cap) { (void)out_buf; (void)cap; return 0; }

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
