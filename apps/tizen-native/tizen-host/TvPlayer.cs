using System;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using ElmSharp;
using Tizen.Applications;
using Tizen.Multimedia;

namespace WerkTizen
{
    /// The TV's own player on the video window below the interface.
    ///
    /// What Tizen 4 and 5 sets need, learnt there the hard way (the Nuvio
    /// legacy build does the same):
    /// - only User-Agent and Cookie headers can be given;
    /// - reading the position and letting a player go can take seconds, so
    ///   neither is done on the main thread, and no player is made until the
    ///   last one is gone;
    /// - Dispose alone tears a player down: Stop and Unprepare can hang;
    /// - "completed" counts only once the player says it is back at Ready;
    /// - one seek at a time, the newest target winning;
    /// - audio tracks may be listed only after playback has begun.
    ///
    /// Commands and events are numbers shared with the native library.
    internal sealed class TvPlayer : IDisposable
    {
        private const int Loaded = 0, Position = 1, Buffering = 2, Paused = 3, Ended = 4, Failed = 5, Tracks = 6, Cue = 7;
        private const int SeekTimeoutMs = 15000;

        private readonly Window _window;
        private readonly string _blankSrt;
        private readonly IntPtr _timer;
        private Player _player;
        private int _session;
        private bool _ready;
        private bool _paused;
        private bool _awake;
        private bool _seeking;
        private long? _nextSeek;
        private string _source;
        private long _position;
        private int? _audio;
        private float _speed = 1f;
        private float _volume = 1f;
        private PlayerDisplayMode _fit = PlayerDisplayMode.LetterBox;

        /// Kind, two numbers and a text, always raised on the main thread.
        public event Action<int, long, long, string> Event;

        public bool IsActive => _player != null;

        public TvPlayer(Window window)
        {
            _window = window;
            string blank = System.IO.Path.Combine(Application.Current.DirectoryInfo.Resource, "blank.srt");
            _blankSrt = System.IO.File.Exists(blank) ? blank : null;
            _timer = EcoreMainloop.AddTimer(0.5, () => { Poll(); return true; });
        }

        public void Command(int kind, long number, string text)
        {
            switch (kind)
            {
                case 0:
                    _source = text;
                    _position = number;
                    _nextSeek = null;
                    _ = LoadAsync(text, number);
                    break;
                case 1: SetPaused(number != 0); break;
                case 2: _ = SeekAsync(number); break;
                case 3: _speed = Math.Clamp(number / 100f, 0.5f, 2f); Apply("speed", p => p.SetPlaybackRate(_speed)); break;
                case 4:
                    _fit = number == 1 ? PlayerDisplayMode.CroppedFull
                        : number == 2 ? PlayerDisplayMode.FullScreen
                        : PlayerDisplayMode.LetterBox;
                    Try("fit", () => { if (_player != null) _player.DisplaySettings.Mode = _fit; });
                    break;
                case 5:
                    _audio = (int)number;
                    Apply("audio track", p => p.AudioTrackInfo.Selected = (int)number);
                    break;
                case 6:
                    _volume = Math.Clamp(number / 100f, 0f, 1f);
                    Apply("volume", p => p.Volume = _volume);
                    break;
                case 7: Close(); break;
                case 8:
                    if (number >= 0) Apply("subtitle track", p => p.SubtitleTrackInfo.Selected = (int)number);
                    else if (_blankSrt != null) Apply("blank subtitle", p => p.SetSubtitle(_blankSrt));
                    break;
            }
        }

        /// The app went off the screen: the picture stops with it.
        public void Suspend()
        {
            if (_player == null) return;
            SetPaused(true);
            Raise(Paused, 1);
        }

        /// Back on the screen: the TV may have taken the decoder away while the
        /// app was off it, and then the stream is opened again where it was.
        public void Resume()
        {
            var player = _player;
            if (player == null || !_ready || _source == null) return;
            bool lost = true;
            Try("state", () => lost = player.State == PlayerState.Idle);
            if (!lost) return;
            _ = LoadAsync(_source, _position);
            _paused = true;
        }

        private async Task LoadAsync(string text, long startMs)
        {
            Close();
            int session = _session;
            _paused = false;
            _audio = null;
            _volume = 1f;
            try
            {
                var lines = (text ?? "").Split('\n');
                if (lines.Length == 0 || string.IsNullOrEmpty(lines[0])) return;
                if (session != _session) return;
                var next = new Player();
                _player = next;
                Listen(next, session);
                for (int i = 1; i < lines.Length; i++)
                {
                    int colon = lines[i].IndexOf(':');
                    if (colon <= 0) continue;
                    string name = lines[i].Substring(0, colon).Trim(), value = lines[i].Substring(colon + 1).Trim();
                    if (name.Equals("User-Agent", StringComparison.OrdinalIgnoreCase)) next.UserAgent = value;
                    else if (name.Equals("Cookie", StringComparison.OrdinalIgnoreCase)) next.Cookie = value;
                    else HostLog.Write("player: header the TV's player cannot send: " + name);
                }
                next.Display = new Display(_window);
                next.DisplaySettings.Mode = _fit;
                next.SetSource(new MediaUriSource(Loopback.Playable(lines[0])));
                // On Tizen 4/5, active embedded ASS/PGS tracks stall PrepareAsync,
                // GetPlayPosition and SetPlayPositionAsync; blank.srt neutralizes them.
                if (_blankSrt != null) Try("blank subtitle", () => next.SetSubtitle(_blankSrt));

                await next.PrepareAsync();
                if (session != _session) return;
                if (startMs > 0)
                {
                    try { await next.SetPlayPositionAsync((int)startMs, false); }
                    catch (Exception e) { HostLog.Write("player: resume: " + e.Message); }
                    if (session != _session) return;
                }
                int duration = 0;
                Try("duration", () => duration = next.StreamInfo.GetDuration());
                if (!_paused) next.Start();
                Awake(!_paused);
                _ready = true;
                if (_audio is int track) Try("audio track", () => next.AudioTrackInfo.Selected = track);
                if (Math.Abs(_speed - 1f) > 0.01f) Try("speed", () => next.SetPlaybackRate(_speed));
                Try("volume", () => next.Volume = _volume);
                Raise(Tracks, text: Names(next));
                Raise(Loaded, duration);
                if (startMs > 0) Raise(Position, startMs, duration);
                Raise(Buffering, 0);
                Raise(Paused, _paused ? 1 : 0);
                // A seek asked for while the video was still loading.
                if (_nextSeek is long asked) _ = SeekAsync(asked);
                // Some containers and playlists list their tracks only once
                // playback has begun: read them once more.
                await Task.Delay(2000);
                if (session == _session) Raise(Tracks, text: Names(next));
            }
            catch (Exception e)
            {
                HostLog.Write("player: load: " + e);
                if (session == _session) Raise(Failed, text: e.Message);
            }
        }

        /// The audio and then the subtitle tracks in the file, by language.
        private static string Names(Player player)
        {
            string List(Func<int> count, Func<int, string> language)
            {
                var names = new System.Collections.Generic.List<string>();
                Try("tracks", () =>
                {
                    for (int i = 0, n = count(); i < n; i++)
                    {
                        string name = "";
                        Try("track language", () => name = language(i));
                        names.Add(string.IsNullOrEmpty(name) || name == "und" ? "Track " + (i + 1) : name);
                    }
                });
                return string.Join("\t", names);
            }
            return List(() => player.AudioTrackInfo.GetCount(), i => player.AudioTrackInfo.GetLanguageCode(i))
                + "\n"
                + List(() => player.SubtitleTrackInfo.GetCount(), i => player.SubtitleTrackInfo.GetLanguageCode(i));
        }

        private void Listen(Player player, int session)
        {
            void OnMain(Action action) => EcoreMainloop.PostAndWakeUp(() => { if (session == _session) action(); });
            player.ErrorOccurred += (_, e) => OnMain(() =>
            {
                HostLog.Write("player: error: " + e.Error);
                Awake(false);
                Raise(Failed, text: e.Error.ToString());
            });
            player.PlaybackCompleted += (_, e) => OnMain(() =>
                Try("completed", () =>
                {
                    if (player.State != PlayerState.Ready) return;
                    Awake(false);
                    Raise(Ended);
                }));
            player.BufferingProgressChanged += (_, e) => OnMain(() => Raise(Buffering, e.Percent < 100 ? 1 : 0));
            player.SubtitleUpdated += (_, e) => OnMain(() => Raise(Cue, e.Duration, text: e.Text ?? ""));
            player.PlaybackInterrupted += (_, e) => OnMain(() =>
            {
                HostLog.Write("player: interrupted: " + e.Reason);
                Awake(false);
                Raise(Paused, 1);
            });
        }

        private void Poll()
        {
            var player = _player;
            if (player == null || !_ready || _seeking) return;
            try
            {
                if (player.State != PlayerState.Playing) return;
                int position = player.GetPlayPosition();
                int duration = player.StreamInfo.GetDuration();
                if (position < 0) return;
                _position = position;
                Raise(Position, position, duration);
            }
            catch (Exception e) { HostLog.Write("player: position: " + e.Message); }
        }

        private void SetPaused(bool paused)
        {
            _paused = paused;
            if (_ready) Awake(!paused);
            Apply("pause", p =>
            {
                if (paused && p.State == PlayerState.Playing) p.Pause();
                else if (!paused && (p.State == PlayerState.Paused || p.State == PlayerState.Ready)) p.Start();
            });
        }

        private async Task SeekAsync(long positionMs)
        {
            _nextSeek = positionMs;
            var player = _player;
            if (player == null || !_ready || _seeking) return;
            int session = _session;
            _seeking = true;
            try
            {
                while (_nextSeek is long target && session == _session)
                {
                    _nextSeek = null;
                    try
                    {
                        var seek = player.SetPlayPositionAsync((int)target, false);
                        if (await Task.WhenAny(seek, Task.Delay(SeekTimeoutMs)) != seek)
                        {
                            if (session == _session) Raise(Failed, text: "The TV's player did not answer a seek.");
                            return;
                        }
                        await seek;
                        if (session == _session) Raise(Position, target);
                    }
                    catch (Exception e) { HostLog.Write("player: seek: " + e.Message); }
                }
            }
            finally
            {
                if (session == _session) _seeking = false;
            }
        }

        /// The screen saver stays away while the picture moves.
        private void Awake(bool awake)
        {
            if (awake == _awake) return;
            _awake = awake;
            Try("screen saver", () =>
            {
                int error = awake ? RequestLock(DisplayLock, 0) : ReleaseLock(DisplayLock);
                if (error != 0) HostLog.Write("player: screen saver: error " + error);
            });
        }

        // The platform's display lock, which .NET for Tizen 4 doesn't offer.
        private const int DisplayLock = 1;

        [DllImport("libcapi-system-device.so.0", EntryPoint = "device_power_request_lock")]
        private static extern int RequestLock(int type, int timeoutMs);

        [DllImport("libcapi-system-device.so.0", EntryPoint = "device_power_release_lock")]
        private static extern int ReleaseLock(int type);

        private void Apply(string what, Action<Player> change)
        {
            var player = _player;
            if (player != null && _ready) Try(what, () => change(player));
        }

        private static void Try(string what, Action action)
        {
            try { action(); }
            catch (Exception e) { HostLog.Write("player: " + what + ": " + e.Message); }
        }

        private void Raise(int kind, long a = 0, long b = 0, string text = "") => Event?.Invoke(kind, a, b, text);

        private void Close()
        {
            _session++;
            Awake(false);
            _ready = _seeking = false;
            _nextSeek = null;
            var last = _player;
            _player = null;
            if (last == null) return;
            // All Player calls stay on the Ecore main thread so native player_h
            // is never touched concurrently with player_destroy.
            Try("mute", () => last.Muted = true);
            Try("display", () => last.Display = null);
            Try("dispose", last.Dispose);
        }

        public void Dispose()
        {
            if (_timer != IntPtr.Zero) EcoreMainloop.RemoveTimer(_timer);
            Close();
        }
    }
}
