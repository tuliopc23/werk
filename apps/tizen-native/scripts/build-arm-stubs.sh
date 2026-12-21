#!/usr/bin/env bash
set -euo pipefail

STUBS="${1:-target/arm-stubs}"
mkdir -p "$STUBS/pkgconfig"

if [[ ! -f "$STUBS/libfontconfig.so" ]]; then
  cat > "$STUBS/fontconfig_stub.c" << 'EOF'
#define STUB(name) void name(void) {}
STUB(FcCharSetAddChar) STUB(FcCharSetCopy) STUB(FcCharSetCreate) STUB(FcCharSetDestroy)
STUB(FcConfigBuildFonts) STUB(FcConfigDestroy) STUB(FcConfigGetFonts) STUB(FcConfigReference)
STUB(FcConfigSubstitute) STUB(FcFontMatch) STUB(FcFontRenderPrepare) STUB(FcFontSetDestroy)
STUB(FcFontSort) STUB(FcInitLoadConfig) STUB(FcLangSetAdd) STUB(FcLangSetCopy)
STUB(FcLangSetCreate) STUB(FcLangSetDestroy) STUB(FcNameUnparse) STUB(FcPatternAddCharSet)
STUB(FcPatternAddLangSet) STUB(FcPatternAddString) STUB(FcPatternCreate) STUB(FcPatternDestroy)
STUB(FcPatternGetInteger) STUB(FcPatternGetString) STUB(FcPatternReference) STUB(FcStrFree)
STUB(FcInitLoadConfigAndFonts) STUB(FcConfigGetCurrent) STUB(FcFontList) STUB(FcObjectSetBuild)
STUB(FcObjectSetDestroy) STUB(FcPatternGetBool) STUB(FcPatternGetDouble) STUB(FcPatternGetCharSet)
STUB(FcPatternGetLangSet) STUB(FcDefaultSubstitute) STUB(FcConfigAppFontAddFile) STUB(FcConfigAppFontAddDir)
STUB(FcConfigGetConfigDirs) STUB(FcStrListNext) STUB(FcStrListDone) STUB(FcConfigGetFontDirs)
STUB(FcPatternAddInteger) STUB(FcPatternAddDouble) STUB(FcPatternAddBool) STUB(FcObjectSetCreate)
STUB(FcObjectSetAdd) STUB(FcFontSetCreate) STUB(FcFontSetAdd) STUB(FcCharSetHasChar)
STUB(FcLangSetContains) STUB(FcLangSetHasLang) STUB(FcConfigUptoDate) STUB(FcInitReinitialize)
EOF
  zig cc -target arm-linux-gnueabi.2.24 -shared -Wl,-soname,libfontconfig.so.1 "$STUBS/fontconfig_stub.c" -o "$STUBS/libfontconfig.so"
fi

ABS_STUBS="$(cd "$STUBS" && pwd)"
cat > "$ABS_STUBS/pkgconfig/fontconfig.pc" << EOF
prefix=$ABS_STUBS
libdir=$ABS_STUBS
Name: Fontconfig
Description: Tizen ARMv7 link-only fontconfig stub
Version: 2.13.0
Libs: -L$ABS_STUBS -lfontconfig
EOF
