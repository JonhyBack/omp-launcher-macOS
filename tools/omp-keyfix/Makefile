# Builds omp-keyfix.dll (32-bit, GTA SA is i686). Requires mingw-w64 (brew install mingw-w64).
CC      := i686-w64-mingw32-gcc
OUT     := omp-keyfix.dll
SRC     := keyfix.c

CFLAGS  := -O2 -s -Wall
LDFLAGS := -shared -static -static-libgcc -nostartfiles -Wl,-e,_DllMain@12 -Wl,--no-insert-timestamp

$(OUT): $(SRC)
	$(CC) $(CFLAGS) -o $(OUT) $(SRC) $(LDFLAGS)

clean:
	rm -f $(OUT)

.PHONY: clean
