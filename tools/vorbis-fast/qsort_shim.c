/* Wine lacks api-ms-win-crt-utility, so the UCRT qsort import would fail to load; ship our own. */
#include <stdlib.h>
#include <string.h>
/* shortcut: shell sort with a 64-byte element buffer; libvorbis only sorts small structs, upgrade if sz > 64 */
void qsort(void *b, size_t n, size_t sz, int (*c)(const void *, const void *)) {
  char *a = b, t[64];
  size_t g, i, j;
  for (g = n / 2; g; g /= 2)
    for (i = g; i < n; i++) {
      memcpy(t, a + i * sz, sz);
      for (j = i; j >= g && c(a + (j - g) * sz, t) > 0; j -= g) memcpy(a + j * sz, a + (j - g) * sz, sz);
      memcpy(a + j * sz, t, sz);
    }
}
