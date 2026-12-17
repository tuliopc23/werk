cmake_minimum_required(VERSION 3.22.1)
project(werk_exoplayer C)

# ass/ holds the public headers of the libs AAR's libass.so, which the library loads.
add_library(werk_ass SHARED
    subtitles/ass_surface.c subtitles/masks.c subtitles/blend.c subtitles/gl.c subtitles/gl_masks.c)
target_compile_options(werk_ass PRIVATE -O3 -Wall -fvisibility=hidden)
target_link_libraries(werk_ass PRIVATE android dl log EGL GLESv2)

add_library(werk_dolby_vision SHARED dolby_vision.c)
target_compile_options(werk_dolby_vision PRIVATE -O3 -Wall)
target_link_libraries(werk_dolby_vision PRIVATE dl)

add_library(werk_stream_cache SHARED stream_cache.c)
target_compile_options(werk_stream_cache PRIVATE -O3 -Wall)

add_library(werk_sound SHARED sound_shaper.c)
target_compile_options(werk_sound PRIVATE -O3 -Wall)
target_link_libraries(werk_sound PRIVATE m)

add_library(werk_upscaler SHARED upscaler.c)
target_compile_options(werk_upscaler PRIVATE -O3 -Wall)
target_link_libraries(werk_upscaler PRIVATE log GLESv3)
