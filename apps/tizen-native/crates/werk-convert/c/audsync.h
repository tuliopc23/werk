// The one thing the remuxer takes from Nuvio's audio sync.
static inline int audsync_offset_ms(int ms) { return ms < -5000 ? -5000 : ms > 5000 ? 5000 : ms; }
