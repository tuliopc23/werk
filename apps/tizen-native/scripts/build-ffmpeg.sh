#!/bin/sh
# The small static FFmpeg that converts DTS and TrueHD and reads subtitles
# (LGPL: no GPL or non-free parts, no network). After
# iqui27/nuvio-native-legacy tools/build-dts-ffmpeg.sh.
# Usage: build-ffmpeg.sh host|arm
set -eu
VERSION=7.1.5
SHA256=de668509caf9e35e3cd162473441fdb29538c6d96ed080292b3cf9e6fc5d558f
target=${1:?host or arm}
root="$(cd "$(dirname "$0")/.." && pwd)/target/ffmpeg"
prefix="$root/$target"
stamp=$(cat "$0" | shasum -a 256 | cut -d' ' -f1)
[ "$(cat "$prefix/.stamp" 2>/dev/null || true)" = "$stamp" ] && exit 0
mkdir -p "$root/src"
archive="$root/src/ffmpeg-$VERSION.tar.xz"
[ -f "$archive" ] || curl -fsSL "https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz" -o "$archive"
printf '%s  %s\n' "$SHA256" "$archive" | shasum -a 256 -c - >/dev/null
[ -d "$root/src/ffmpeg-$VERSION" ] || tar -xf "$archive" -C "$root/src"
rm -rf "$prefix" "$root/obj-$target"
mkdir -p "$root/obj-$target" "$prefix"
cd "$root/obj-$target"
if [ "$target" = arm ]; then
  # Wrappers, as configure takes one word for each tool.
  cc="zig cc -target arm-linux-gnueabi.2.24 -mcpu=cortex_a53 -mfloat-abi=softfp"
  printf '#!/bin/sh\nexec %s "$@"\n' "$cc" >cc.sh
  printf '#!/bin/sh\nexec zig ar "$@"\n' >ar.sh
  printf '#!/bin/sh\nexec zig ranlib "$@"\n' >ranlib.sh
  chmod +x cc.sh ar.sh ranlib.sh
  set -- --enable-cross-compile --arch=arm --target-os=linux \
    --cc="$PWD/cc.sh" --ar="$PWD/ar.sh" --ranlib="$PWD/ranlib.sh" --nm=nm \
    --disable-stripping
else
  set --
fi
"../src/ffmpeg-$VERSION/configure" "$@" --prefix="$prefix" \
  --disable-everything --disable-autodetect --disable-shared --enable-static \
  --enable-pic --disable-programs --disable-doc --disable-debug --disable-network \
  --disable-avdevice --disable-avfilter --disable-swscale --disable-postproc \
  --enable-protocol=file \
  --enable-decoder=dca,truehd,mlp,pgssub,ass,ssa,subrip,movtext,webvtt \
  --enable-encoder=ac3,aac --enable-muxer=mpegts,matroska,mp4 \
  --enable-demuxer=matroska,mov,mpegts --enable-parser=dca,mlp,ac3,h264,hevc,aac \
  --enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,dca_core,truehd_core \
  --extra-cflags=-O2 >configure.log
# zig links a stub for sysctl that the TV's C library has no header for.
if [ "$target" = arm ]; then
  sed 's/^#define HAVE_SYSCTL 1/#define HAVE_SYSCTL 0/' config.h >config.tmp && mv config.tmp config.h
fi
make -j8 >make.log 2>&1
make install >>make.log 2>&1
cp "../src/ffmpeg-$VERSION/COPYING.LGPLv2.1" "$prefix/"
printf '%s' "$stamp" >"$prefix/.stamp"
