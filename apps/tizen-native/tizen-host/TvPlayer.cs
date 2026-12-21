using System;
using System.IO;
using System.Threading.Tasks;
using ElmSharp;
using Tizen.Applications;
using Tizen.Multimedia;

namespace WerkTizen
{
    /// Hardware video playback via Tizen.Multimedia.Player on a lowered ElmSharp.Window("video").
    /// Preserves battle-tested Tizen 4.0-5.5 workarounds:
    /// - User-Agent / Cookie-only headers
    /// - blank.srt binding when custom Slint subtitles are active (prevents ASS stall)
    /// - Coalesced single-flight SetPlayPositionAsync seek loop
    /// - ROI mini-player & LetterBox/CroppedFull/FullScreen display fit modes
    internal sealed class TvPlayer : IDisposable
    {
        private readonly Window _videoWindow;
        private Player _player;
        private int _loads;
        private bool _paused;
        private bool _seeking;
        private bool _loaded;
        private int? _nextSeek;
        private float _speed = 1f;
        private Tizen.Multimedia.Rectangle? _roi;

        public bool IsActive => _player != null &&
            (_player.State == PlayerState.Playing || _player.State == PlayerState.Preparing);

        public (int PositionMs, int DurationMs) GetProgress()
        {
            if (_player == null || !_loaded) return (0, 0);
            try
            {
                if (_player.State == PlayerState.Playing || _player.State == PlayerState.Paused)
                {
                    int pos = _player.GetPlayPosition();
                    int dur = _player.StreamInfo.GetDuration();
                    return (pos, dur);
                }
            }
            catch { }
            return (0, 0);
        }

        public TvPlayer(Window videoWindow)
        {
            _videoWindow = videoWindow;
        }

        public async Task LoadAsync(string rawUrl, string userAgent, string cookie, int startMs, bool useBlankSrt)
        {
            Close();
            int load = ++_loads;
            string url = Loopback.Playable(rawUrl);
            var next = new Player();
            _player = next;
            try
            {
                next.Display = new Display(_videoWindow);
                ApplyDisplayMode(next);
                if (!string.IsNullOrEmpty(userAgent)) next.UserAgent = userAgent;
                if (!string.IsNullOrEmpty(cookie)) next.Cookie = cookie;

                next.SetSource(new MediaUriSource(url));
                if (useBlankSrt)
                {
                    string blank = Path.Combine(Application.Current.DirectoryInfo.Resource, "blank.srt");
                    if (File.Exists(blank))
                    {
                        try { next.SetSubtitle(blank); }
                        catch (Exception ex) { HostLog.Write("player: blank.srt: " + ex.Message); }
                    }
                }

                await next.PrepareAsync();
                if (load != _loads) return;
                if (startMs > 0) await next.SetPlayPositionAsync(startMs, false);
                if (load != _loads) return;
                if (Math.Abs(_speed - 1f) > 0.01f) next.SetPlaybackRate(_speed);
                if (!_paused) next.Start();
                _loaded = true;
            }
            catch (Exception ex)
            {
                HostLog.Write("player: load failed: " + ex.Message);
            }
        }

        public void SetPaused(bool paused)
        {
            _paused = paused;
            if (_player == null || !_loaded) return;
            try
            {
                if (paused && _player.State == PlayerState.Playing) _player.Pause();
                else if (!paused && (_player.State == PlayerState.Paused || _player.State == PlayerState.Ready)) _player.Start();
            }
            catch (Exception ex) { HostLog.Write("player: pause: " + ex.Message); }
        }

        public async Task SeekAsync(int positionMs)
        {
            if (_player == null || _player.State == PlayerState.Idle) return;
            _nextSeek = positionMs;
            if (_seeking) return;
            int load = _loads;
            _seeking = true;
            while (_nextSeek is int target && load == _loads)
            {
                _nextSeek = null;
                try { await _player.SetPlayPositionAsync(target, false); }
                catch (Exception ex) { HostLog.Write("player: seek: " + ex.Message); }
            }
            if (load == _loads) _seeking = false;
        }

        public void SetRoi(Tizen.Multimedia.Rectangle? roi)
        {
            _roi = roi;
            if (_player != null) ApplyDisplayMode(_player);
        }

        private void ApplyDisplayMode(Player on)
        {
            try
            {
                if (_roi is Tizen.Multimedia.Rectangle box)
                {
                    on.DisplaySettings.Mode = PlayerDisplayMode.Roi;
                    on.DisplaySettings.SetRoi(box);
                }
                else
                {
                    on.DisplaySettings.Mode = PlayerDisplayMode.LetterBox;
                }
            }
            catch (Exception ex) { HostLog.Write("player: display mode: " + ex.Message); }
        }

        public void Close()
        {
            _loads++;
            _seeking = false;
            _nextSeek = null;
            _loaded = false;
            if (_player == null) return;
            var last = _player;
            _player = null;
            try
            {
                if (last.State == PlayerState.Playing || last.State == PlayerState.Paused) last.Stop();
                if (last.State == PlayerState.Ready || last.State == PlayerState.Paused) last.Unprepare();
            }
            catch (Exception ex) { HostLog.Write("player: close: " + ex.Message); }
            last.Dispose();
        }

        public void Dispose() => Close();
    }
}
