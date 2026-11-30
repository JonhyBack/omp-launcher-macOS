# Builds a fast (SSE2, no x87) drop-in vorbisFile.dll (libogg + libvorbis + vorbisfile in one DLL) for GTA SA.
# Requires mingw-w64 (brew install mingw-w64), curl, shasum. Tarballs are downloaded to build/ and SHA-256 verified
# (hashes from downloads.xiph.org/releases/{ogg,vorbis}/SHA256SUMS, identical on ftp.osuosl.org/pub/xiph/releases).

CC      := i686-w64-mingw32-gcc
OUT     := vorbisFile.dll
B       := build
OGG     := libogg-1.3.5
OGG_SHA := 0eb4b4b9420a0f51db142ba3f9c64b333f826532dc0f48c6410ae51f4799b664
VB      := libvorbis-1.3.7
VB_SHA  := 0e982409a9c3fc82ee06e08205b1355e5c6aa4c36bca58146ef399621b0ce5ab
OGGSRC  := $(B)/$(OGG)
VBSRC   := $(B)/$(VB)

VBFILES := mdct smallft block envelope window lsp lpc analysis synthesis psy info floor1 floor0 res0 mapping0 \
           registry codebook sharedbook lookup bitrate vorbisfile
SRCS    := $(OGGSRC)/src/bitwise.c $(OGGSRC)/src/framing.c $(addprefix $(VBSRC)/lib/,$(addsuffix .c,$(VBFILES)))

# -ffile-prefix-map strips build paths; --no-insert-timestamp zeroes the PE timestamp.
CFLAGS  := -O2 -msse2 -mfpmath=sse -s -w -DNDEBUG -I$(B)/inc -I$(OGGSRC)/include -I$(VBSRC)/include -I$(VBSRC)/lib \
           -ffile-prefix-map=$(CURDIR)=. -fno-ident
LDFLAGS := -shared -static-libgcc -Wl,--no-insert-timestamp -Wl,--enable-stdcall-fixup

$(OUT): $(B)/.src qsort_shim.c $(B)/vorbisFile.def Makefile
	$(CC) $(CFLAGS) -o $@ $(SRCS) qsort_shim.c $(B)/vorbisFile.def $(LDFLAGS)

# Export list = the ov_* names of ../samp-loader/loader.def (cdecl, undecorated).
$(B)/vorbisFile.def: ../samp-loader/loader.def
	@mkdir -p $(B)
	( echo 'LIBRARY vorbisFile.dll'; echo EXPORTS; sed -n 's/^\(ov_[a-z_]*\)=.*/\1/p' $< ) > $@

$(B)/.src:
	@mkdir -p $(B)/inc/ogg
	curl -fsSL -o $(B)/$(OGG).tar.gz https://downloads.xiph.org/releases/ogg/$(OGG).tar.gz
	curl -fsSL -o $(B)/$(VB).tar.gz https://downloads.xiph.org/releases/vorbis/$(VB).tar.gz
	echo "$(OGG_SHA)  $(B)/$(OGG).tar.gz" | shasum -a 256 -c -
	echo "$(VB_SHA)  $(B)/$(VB).tar.gz" | shasum -a 256 -c -
	tar -xzf $(B)/$(OGG).tar.gz -C $(B)
	tar -xzf $(B)/$(VB).tar.gz -C $(B)
	printf '#ifndef _OGG_CONFIG_TYPES_H\n#define _OGG_CONFIG_TYPES_H\n#include <stdint.h>\ntypedef int16_t ogg_int16_t;\ntypedef uint16_t ogg_uint16_t;\ntypedef int32_t ogg_int32_t;\ntypedef uint32_t ogg_uint32_t;\ntypedef int64_t ogg_int64_t;\ntypedef uint64_t ogg_uint64_t;\n#endif\n' > $(B)/inc/ogg/config_types.h
	touch $@

clean:
	rm -rf $(B) $(OUT)

.PHONY: clean
