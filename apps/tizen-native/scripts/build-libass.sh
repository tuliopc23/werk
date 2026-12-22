#!/bin/sh
# Static libass, with the FreeType, FriBidi and HarfBuzz it needs, for styled
# subtitles. All system font lookup is off: fonts come from the app and the file.
# Usage: build-libass.sh host|arm
set -eu
target=${1:?host or arm}
root="$(cd "$(dirname "$0")/.." && pwd)/target/libass"
prefix="$root/$target"
stamp=$(cat "$0" | shasum -a 256 | cut -d' ' -f1)
[ "$(cat "$prefix/.stamp" 2>/dev/null || true)" = "$stamp" ] && exit 0
mkdir -p "$root/src"

fetch() { # name url sha256
  [ -f "$root/src/$1" ] || curl -fsSL "$2" -o "$root/src/$1"
  printf '%s  %s\n' "$3" "$root/src/$1" | shasum -a 256 -c - >/dev/null
  tar -xf "$root/src/$1" -C "$root/src"
}
fetch freetype-2.13.3.tar.xz \
  https://downloads.sourceforge.net/project/freetype/freetype2/2.13.3/freetype-2.13.3.tar.xz \
  0550350666d427c74daeb85d5ac7bb353acba5f76956395995311a9c6f063289
fetch fribidi-1.0.16.tar.xz \
  https://github.com/fribidi/fribidi/releases/download/v1.0.16/fribidi-1.0.16.tar.xz \
  1b1cde5b235d40479e91be2f0e88a309e3214c8ab470ec8a2744d82a5a9ea05c
fetch harfbuzz-10.4.0.tar.xz \
  https://github.com/harfbuzz/harfbuzz/releases/download/10.4.0/harfbuzz-10.4.0.tar.xz \
  480b6d25014169300669aa1fc39fb356c142d5028324ea52b3a27648b9beaad8
fetch libass-0.17.4.tar.xz \
  https://github.com/libass/libass/releases/download/0.17.4/libass-0.17.4.tar.xz \
  78f1179b838d025e9c26e8fef33f8092f65611444ffa1bfc0cfac6a33511a05a

obj="$root/obj-$target"
rm -rf "$prefix" "$obj"
mkdir -p "$obj" "$prefix/lib/pkgconfig" "$prefix/include/harfbuzz"
if [ "$target" = arm ]; then
  flags="-target arm-linux-gnueabi.2.24 -mcpu=cortex_a53 -mfloat-abi=softfp"
  printf '#!/bin/sh\nexec zig cc %s "$@"\n' "$flags" >"$obj/cc"
  printf '#!/bin/sh\nexec zig c++ %s "$@"\n' "$flags" >"$obj/cxx"
  printf '#!/bin/sh\nexec zig ar "$@"\n' >"$obj/ar"
  printf '#!/bin/sh\nexec zig ranlib "$@"\n' >"$obj/ranlib"
  chmod +x "$obj/cc" "$obj/cxx" "$obj/ar" "$obj/ranlib"
  CC="$obj/cc" CXX="$obj/cxx" AR="$obj/ar" RANLIB="$obj/ranlib"
  host=--host=arm-linux-gnueabi
else
  CC=cc CXX=c++ AR=ar RANLIB=ranlib
  host=
fi
export CC AR RANLIB
export CFLAGS="-O2 -fPIC" PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
static="--prefix=$prefix --disable-shared --enable-static --with-pic"

build() { # directory, then configure's options
  name=$1
  shift
  mkdir -p "$obj/$name"
  (cd "$obj/$name" && "$root/src/$name/configure" $host $static "$@" >configure.log &&
    make -j8 >make.log 2>&1 && make install >>make.log 2>&1)
}
build freetype-2.13.3 --without-zlib --without-png --without-bzip2 \
  --without-harfbuzz --without-brotli
build fribidi-1.0.16

# HarfBuzz is one file, and needs no C++ runtime built this way: without
# HAVE_PTHREAD it takes std::mutex, which the TV may not have.
hb="$root/src/harfbuzz-10.4.0/src"
# shellcheck disable=SC2086
"$CXX" $CFLAGS -std=c++11 -fno-exceptions -fno-rtti -fno-threadsafe-statics \
  -DHAVE_FREETYPE=1 -DHAVE_PTHREAD=1 -pthread -I"$prefix/include/freetype2" -c "$hb/harfbuzz.cc" -o "$obj/harfbuzz.o"
"$AR" rcs "$prefix/lib/libharfbuzz.a" "$obj/harfbuzz.o"
cp "$hb"/hb*.h "$prefix/include/harfbuzz/"
cat >"$prefix/lib/pkgconfig/harfbuzz.pc" <<PC
Name: harfbuzz
Description: text shaping
Version: 10.4.0
Libs: -L$prefix/lib -lharfbuzz
Cflags: -I$prefix/include/harfbuzz
PC

build libass-0.17.4 --disable-fontconfig --disable-require-system-font-provider \
  --disable-asm --disable-libunibreak $([ "$target" = host ] && echo --disable-coretext)
cp "$root/src/libass-0.17.4/COPYING" "$prefix/COPYING.libass"
printf '%s' "$stamp" >"$prefix/.stamp"
