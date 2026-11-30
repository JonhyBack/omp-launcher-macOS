/*
 * omp-keyfix.dll - GTA SA keys with a Cyrillic macOS input source.
 *
 * GTATranslateKey maps unlisted WM_KEYDOWN VKs with MapVirtualKey(vk, MAPVK_VK_TO_CHAR)
 * and drops results > 0xFF. Wine's winemac.drv runs UCKeyTranslate on the current Mac
 * layout, so VK 'W' yields U+0426 and ';' yields U+0436, and the key is lost. This IAT
 * hook on the main exe returns the VK itself for A-Z / 0-9 (as Windows does), leaves
 * results <= 0xFF alone (Latin layouts), and maps > 0xFF results of the OEM punctuation
 * keys to their US-layout character, preserving the dead-key bit (bit 31).
 */
#include <windows.h>

static UINT (WINAPI *real_A)(UINT, UINT);
static UINT (WINAPI *real_W)(UINT, UINT);
static UINT (WINAPI *real_ExA)(UINT, UINT, HKL);

static UINT us_char(UINT vk)
{
    switch (vk) {
    case VK_OEM_1:      return ';';
    case VK_OEM_PLUS:   return '=';
    case VK_OEM_COMMA:  return ',';
    case VK_OEM_MINUS:  return '-';
    case VK_OEM_PERIOD: return '.';
    case VK_OEM_2:      return '/';
    case VK_OEM_3:      return '`';
    case VK_OEM_4:      return '[';
    case VK_OEM_5:      return '\\';
    case VK_OEM_6:      return ']';
    case VK_OEM_7:      return '\'';
    case VK_OEM_102:    return '\\';
    }
    return 0;
}

static int direct(UINT c, UINT t)
{
    return t == MAPVK_VK_TO_CHAR && ((c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9'));
}

/* r = real result; only called for MAPVK_VK_TO_CHAR */
static UINT fix(UINT c, UINT r)
{
    UINT u;
    if ((r & 0xFFFF) <= 0xFF) return r;
    u = us_char(c);
    return u ? (u | (r & 0x80000000u)) : r;
}

static UINT WINAPI hook_A(UINT c, UINT t)
{
    if (direct(c, t)) return c;
    return t == MAPVK_VK_TO_CHAR ? fix(c, real_A(c, t)) : real_A(c, t);
}
static UINT WINAPI hook_W(UINT c, UINT t)
{
    if (direct(c, t)) return c;
    return t == MAPVK_VK_TO_CHAR ? fix(c, real_W(c, t)) : real_W(c, t);
}
static UINT WINAPI hook_ExA(UINT c, UINT t, HKL l)
{
    if (direct(c, t)) return c;
    return t == MAPVK_VK_TO_CHAR ? fix(c, real_ExA(c, t, l)) : real_ExA(c, t, l);
}

static void patch(void **slot, void *hook, void **real)
{
    DWORD old;
    if (!VirtualProtect(slot, sizeof(void *), PAGE_READWRITE, &old)) return;
    *real = *slot;
    *slot = hook;
    VirtualProtect(slot, sizeof(void *), old, &old);
}

static void install(void)
{
    BYTE *base = (BYTE *)GetModuleHandleA(NULL);
    IMAGE_NT_HEADERS *nt = (IMAGE_NT_HEADERS *)(base + ((IMAGE_DOS_HEADER *)base)->e_lfanew);
    IMAGE_DATA_DIRECTORY dd = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *d = (IMAGE_IMPORT_DESCRIPTOR *)(base + dd.VirtualAddress);
    int done = 0;

    if (!dd.VirtualAddress) return;
    for (; d->Name; d++) {
        IMAGE_THUNK_DATA *names, *iat;
        HMODULE u32 = NULL;
        if (lstrcmpiA((char *)(base + d->Name), "user32.dll")) continue;
        names = (IMAGE_THUNK_DATA *)(base + (d->OriginalFirstThunk ? d->OriginalFirstThunk : d->FirstThunk));
        iat = (IMAGE_THUNK_DATA *)(base + d->FirstThunk);
        for (; names->u1.AddressOfData; names++, iat++) {
            void **slot = (void **)&iat->u1.Function;
            const char *n = NULL;
            if (d->OriginalFirstThunk) {
                if (names->u1.Ordinal & IMAGE_ORDINAL_FLAG32) continue;
                n = (const char *)((IMAGE_IMPORT_BY_NAME *)(base + names->u1.AddressOfData))->Name;
            }
            if (!n) { /* unbound-name fallback: match slot against exports */
                if (!u32) u32 = GetModuleHandleA("user32.dll");
                if (*slot == (void *)GetProcAddress(u32, "MapVirtualKeyA")) n = "MapVirtualKeyA";
                else if (*slot == (void *)GetProcAddress(u32, "MapVirtualKeyW")) n = "MapVirtualKeyW";
                else if (*slot == (void *)GetProcAddress(u32, "MapVirtualKeyExA")) n = "MapVirtualKeyExA";
                else continue;
            }
            if (!lstrcmpA(n, "MapVirtualKeyA")) { patch(slot, hook_A, (void **)&real_A); done++; }
            else if (!lstrcmpA(n, "MapVirtualKeyW")) { patch(slot, hook_W, (void **)&real_W); done++; }
            else if (!lstrcmpA(n, "MapVirtualKeyExA")) { patch(slot, hook_ExA, (void **)&real_ExA); done++; }
        }
    }
    if (!done) OutputDebugStringA("omp-keyfix: no MapVirtualKey import found\n");
}

BOOL WINAPI DllMain(HINSTANCE h, DWORD reason, LPVOID r)
{
    (void)r;
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(h);
        install();
    }
    return TRUE;
}
