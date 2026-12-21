#ifndef WERK_TIZEN_H
#define WERK_TIZEN_H

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef enum WerkSfx {
  Chime = 0,
  Focus = 1,
  Confirm = 2,
  Back = 3,
} WerkSfx;

typedef enum WerkKey {
  Up = 0,
  Down = 1,
  Left = 2,
  Right = 3,
  Enter = 4,
  Back = 5,
  Play = 6,
  Pause = 7,
  PlayPause = 8,
  Stop = 9,
  FastForward = 10,
  Rewind = 11,
  ChannelUp = 12,
  ChannelDown = 13,
  PreviousChannel = 14,
  Info = 15,
  Guide = 16,
  Red = 17,
  Green = 18,
  Yellow = 19,
  Blue = 20,
  Exit = 21,
} WerkKey;

typedef enum WerkLifecycle {
  Pause = 0,
  Resume = 1,
  LowMemory = 2,
  Terminate = 3,
} WerkLifecycle;

typedef struct WerkApp WerkApp;

typedef struct WerkHostConfig {
  const char *data_dir;
  const char *cache_dir;
  const char *res_dir;
  const char *tizen_version;
  const char *model_name;
  const char *device_id;
  uint32_t width;
  uint32_t height;
  float scale;
} WerkHostConfig;

typedef struct WerkHostCallbacks {
  void *user_data;
  const void *(*gl_get_proc_address)(void*, const char*);
  bool (*gl_make_current)(void*);
  bool (*gl_swap_buffers)(void*);
  void (*request_redraw)(void*);
  void (*sfx_play)(void*, enum WerkSfx);
  void (*app_exit)(void*);
  void (*player_open)(void*, const char*, const char*, const char*, int32_t, bool);
  void (*player_set_paused)(void*, bool);
  void (*player_seek)(void*, int32_t);
  void (*player_set_audio_track)(void*, int32_t);
  void (*player_set_display_mode)(void*, uint8_t);
  void (*player_set_speed)(void*, float);
  void (*player_stop)(void*);
} WerkHostCallbacks;

/**
 * Initializes the Rust + Slint 1.19.1 FemtoVG runtime on Tizen 4.0-5.5.
 *
 * # Safety
 * `cfg` and `cbs` must be valid non-null pointers for the duration of this call.
 */
struct WerkApp *werk_init(const struct WerkHostConfig *cfg, const struct WerkHostCallbacks *cbs);

/**
 * Handles EGL surface resize, ignoring Samsung's degenerate `1x1` first-frame reports.
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`.
 */
void werk_resize(struct WerkApp *app, uint32_t width, uint32_t height, float scale);

/**
 * Renders one frame of the Slint FemtoVG scene and drives the branded boot gate.
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`.
 */
void werk_render_frame(struct WerkApp *app);

/**
 * Pushes hardware AVPlay position/duration ticks to update OSD progress, custom Slint subtitles,
 * Skip Intro/Credits, Up-Next countdown, and 15s Jellyfin playback scrobbling.
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`.
 */
void werk_player_tick(struct WerkApp *app, int32_t position_ms, int32_t duration_ms);

/**
 * Invoked by the Tizen AVPlay host when a hardware decode or stream error occurs,
 * automatically advancing `FailoverQueue` to the next ranked Q60T stream.
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`; `error_msg` may be null or a valid C string.
 */
void werk_player_error(struct WerkApp *app,
                       const char *error_msg);

/**
 * Dispatches Samsung remote key events into the Slint UI.
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`.
 */
void werk_on_key(struct WerkApp *app, enum WerkKey key, bool pressed);

/**
 * Handles Tizen application lifecycle events (Pause, Resume, LowMemory, Terminate).
 *
 * # Safety
 * `app` must be a valid pointer returned by `werk_init`.
 */
void werk_lifecycle(struct WerkApp *app, enum WerkLifecycle event);

/**
 * Destroys the WerkApp instance cleanly on termination.
 *
 * # Safety
 * `app` must be null or a valid pointer returned by `werk_init`, called at most once.
 */
void werk_destroy(struct WerkApp *app);

#endif  /* WERK_TIZEN_H */
