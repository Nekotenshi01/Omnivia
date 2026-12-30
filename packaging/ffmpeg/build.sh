#!/bin/sh
# Construit un ffmpeg réduit au décodage audio, sous LGPL 2.1 ou plus récent.
# Usage : build.sh SOURCES_FFMPEG DOSSIER_DE_TRAVAIL [windows]
# SOURCES_FFMPEG : dépôt https://github.com/FFmpeg/FFmpeg, étiquette n8.0.
# Aucune option --enable-gpl ni --enable-nonfree, aucune bibliothèque externe.
set -eu
src=$(cd "$1" && pwd)
mkdir -p "$2"
cd "$2"
if [ "${3:-}" = windows ]; then
    cross="--arch=x86_64 --target-os=mingw32 --cross-prefix=x86_64-w64-mingw32- --extra-ldflags=-static"
else
    cross=""
fi
# shellcheck disable=SC2086
"$src/configure" $cross \
    --disable-everything --disable-autodetect --disable-doc --disable-debug --disable-network \
    --disable-ffplay --disable-ffprobe --disable-avdevice --disable-swscale --enable-small \
    --enable-protocol=file \
    --enable-demuxer=mp3,ogg,wav,flac,aac,mov,asf,aiff \
    --enable-parser=mpegaudio,vorbis,opus,flac,aac \
    --enable-decoder='mp3float,vorbis,opus,flac,aac,aac_latm,alac,wmav1,wmav2,wmapro,wmalossless,wmavoice,pcm_*,adpcm_ms,adpcm_ima_wav' \
    --enable-encoder=pcm_s16le \
    --enable-muxer=wav \
    --enable-filter=aresample,aformat,anull
make -j"$(nproc)" >make.log 2>&1 || { tail -30 make.log; exit 1; }
