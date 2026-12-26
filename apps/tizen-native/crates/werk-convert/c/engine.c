// What dts_remux.c asks of Nuvio's dts_engine.c: a demuxer over a source read
// by the application. Here the source is werk-convert's own HTTP reader.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <libavformat/avformat.h>
#include "dts_engine.h"

typedef struct WerkSource WerkSource;
extern WerkSource *werk_source_open(const char *url, const char *headers, const int *cancel, const int *interrupt, const volatile int *ext_cancel);
extern int werk_source_read(WerkSource *, unsigned char *, int, const int *cancel, const int *interrupt, const volatile int *ext_cancel);
extern int64_t werk_source_seek(WerkSource *, int64_t offset, int whence);
extern int64_t werk_source_size(WerkSource *);
extern uint64_t werk_source_waited_ns(const WerkSource *);
extern void werk_source_close(WerkSource *);

#define IO_BYTES 65536

struct DtsEngine {
  AVFormatContext *fmt;
  AVIOContext *io;
  WerkSource *source;
  int cancel, interrupt;
  const volatile int *extCancel;
  char error[160];
};

static int cancelled(void *u) {
  DtsEngine *e = u;
  return __atomic_load_n(&e->cancel, __ATOMIC_RELAXED)
      || __atomic_load_n(&e->interrupt, __ATOMIC_RELAXED)
      || (e->extCancel && __atomic_load_n(e->extCancel, __ATOMIC_RELAXED));
}

void dts_engine_set_ext_cancel(DtsEngine *e, const volatile int *ext) {
  if (e) e->extCancel = ext;
}

static int readSource(void *u, uint8_t *data, int n) {
  DtsEngine *e = u;
  int got = werk_source_read(e->source, data, n, &e->cancel, &e->interrupt, e->extCancel);
  return got > 0 ? got : got == 0 ? AVERROR_EOF : cancelled(e) ? AVERROR_EXIT : AVERROR(EIO);
}

static int64_t seekSource(void *u, int64_t offset, int whence) {
  DtsEngine *e = u;
  if (whence & AVSEEK_SIZE) return werk_source_size(e->source);
  return werk_source_seek(e->source, offset, whence & ~AVSEEK_FORCE);
}

static void closeMedia(DtsEngine *e) {
  avformat_close_input(&e->fmt);
  if (e->io) { av_freep(&e->io->buffer); avio_context_free(&e->io); }
  if (e->source) { werk_source_close(e->source); e->source = NULL; }
}

static int fail(DtsEngine *e, const char *what) {
  snprintf(e->error, sizeof e->error, "%s", what);
  closeMedia(e);
  return -1;
}

DtsEngine *dts_engine_create(void) {
  av_log_set_level(AV_LOG_QUIET);   // FFmpeg's messages may quote addresses
  return calloc(1, sizeof(DtsEngine));
}

int dts_engine_open_demux(DtsEngine *e, const char *url, const char *headers) {
  if (!e || !url) return -1;
  closeMedia(e);
  e->error[0] = 0;
  e->source = werk_source_open(url, headers ? headers : "", &e->cancel, &e->interrupt, e->extCancel);
  if (!e->source) return fail(e, "Source open");
  e->fmt = avformat_alloc_context();
  unsigned char *buffer = av_malloc(IO_BYTES);
  if (!e->fmt || !buffer) { av_free(buffer); return fail(e, "Demux allocation"); }
  e->io = avio_alloc_context(buffer, IO_BYTES, 0, e, readSource, NULL, seekSource);
  if (!e->io) { av_free(buffer); return fail(e, "IO allocation"); }
  e->fmt->pb = e->io;
  e->fmt->flags |= AVFMT_FLAG_CUSTOM_IO;
  e->fmt->interrupt_callback = (AVIOInterruptCB){cancelled, e};
  AVDictionary *options = NULL;
  av_dict_set(&options, "format_whitelist", "matroska,webm,mov", 0);
  av_dict_set(&options, "probesize", "1048576", 0);
  int opened = avformat_open_input(&e->fmt, NULL, NULL, &options);
  av_dict_free(&options);
  if (opened < 0) return fail(e, "Container open");
  if (e->fmt->duration <= 0) {
    // MOV fills only the streams' durations when packets are read directly.
    int64_t longest = 0;
    for (unsigned i = 0; i < e->fmt->nb_streams; i++) {
      AVStream *s = e->fmt->streams[i];
      if (s->duration > 0) longest = FFMAX(longest, av_rescale_q(s->duration, s->time_base, AV_TIME_BASE_Q));
    }
    if (longest > 0) e->fmt->duration = longest;
  }
  if (e->fmt->duration <= 0) return fail(e, "Finite VOD duration required");
  return 0;
}

void *dts_engine_avformat(DtsEngine *e) { return e ? e->fmt : NULL; }
int64_t dts_engine_size(DtsEngine *e) { return e && e->source ? werk_source_size(e->source) : -1; }
const char *dts_engine_error(DtsEngine *e) { return e && e->error[0] ? e->error : "Source failed"; }
void dts_engine_cancel(DtsEngine *e) { if (e) __atomic_store_n(&e->cancel, 1, __ATOMIC_RELAXED); }
void dts_engine_interrupt(DtsEngine *e, int on) { if (e) __atomic_store_n(&e->interrupt, on != 0, __ATOMIC_RELAXED); }

void dts_engine_metrics(DtsEngine *e, DtsEngineMetrics *out) {
  memset(out, 0, sizeof *out);
  if (e && e->source) out->range_blocked_ns = werk_source_waited_ns(e->source);
}

void dts_engine_destroy(DtsEngine *e) {
  if (!e) return;
  closeMedia(e);
  free(e);
}
