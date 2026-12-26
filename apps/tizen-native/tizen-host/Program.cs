using System;
using System.IO;
using ElmSharp;
using Tizen.Applications;
using Tizen.Multimedia;

namespace WerkTizen
{
    /// The app's life and the TV's player. The window, the remote and
    /// everything drawn belong to the native library.
    internal sealed class App : CoreUIApplication
    {
        private Window _video;
        private TvPlayer _player;
        private Native _native;
        private Keyboard _keyboard;
        private AudioStreamPolicy _audioPolicy;

        private void AcquireAudioFocus()
        {
            try
            {
                if (_audioPolicy == null)
                    _audioPolicy = new AudioStreamPolicy(AudioStreamType.Media);
                _audioPolicy.AcquireFocus(AudioStreamFocusOptions.Playback, AudioStreamBehaviors.NoResume, "werk");
                HostLog.Write("audio focus acquired");
            }
            catch (Exception e)
            {
                HostLog.Write("audio focus acquire: " + e.Message);
            }
        }

        private void ReleaseAudioFocus()
        {
            try
            {
                _audioPolicy?.ReleaseFocus(AudioStreamFocusOptions.Playback, AudioStreamBehaviors.NoResume, "werk");
            }
            catch (Exception e)
            {
                HostLog.Write("audio focus release: " + e.Message);
            }
        }

        protected override void OnCreate()
        {
            base.OnCreate();
            Elementary.Initialize();
            Elementary.ThemeOverlay();
            HostLog.Start(DirectoryInfo.Data);
            AcquireAudioFocus();
            try
            {
                // Shown first, as a window shown later goes above it.
                _video = new Window("video") { Alpha = true };
                _video.Show();
                _video.Lower();
                _player = new TvPlayer(_video);
                _player.Event += (kind, a, b, text) => _native?.PlayerEvent(kind, a, b, text);

                string root = Path.GetDirectoryName(DirectoryInfo.Resource.TrimEnd('/'));
                _native = new Native(Path.Combine(root, "lib", "libwerk_tizen.so"));
                HostLog.Write("library loaded by " + _native.LoadedBy);
                var sounds = new SfxBridge(() => _player.IsActive);
                var screen = _video.ScreenSize;
                _keyboard = new Keyboard(text => _native.TextEntered(text), () => { });
                bool started = _native.Start(
                    DirectoryInfo.Data,
                    DirectoryInfo.Resource,
                    Info("http://tizen.org/system/tizenid"),
                    Info("http://tizen.org/system/model_name"),
                    screen.Width,
                    screen.Height,
#if INSPECTABLE
                    true,
#else
                    false,
#endif
                    TizenMajor(),
                    _player.Command,
                    () => EcoreMainloop.PostAndWakeUp(Exit),
                    sounds.Play,
                    (text, kind) => EcoreMainloop.PostAndWakeUp(() => _keyboard.Show(text, kind)));
                if (!started) ShowError("The app could not start. See native.log.");
            }
            catch (Exception e)
            {
                HostLog.Write("start: " + e);
                ShowError(e.Message);
            }
        }

        protected override void OnResume()
        {
            base.OnResume();
            AcquireAudioFocus();
            _native?.Resume();
            _player?.Resume();
        }

        protected override void OnPause()
        {
            _keyboard?.Close();
            _player?.Suspend();
            _native?.Pause();
            ReleaseAudioFocus();
            base.OnPause();
        }

        protected override void OnTerminate()
        {
            ReleaseAudioFocus();
            _audioPolicy?.Dispose();
            _audioPolicy = null;
            _player?.Dispose();
            base.OnTerminate();
        }

        private static int TizenMajor()
        {
            string version = Info("http://tizen.org/feature/platform.version");
            return int.TryParse(version.Split('.')[0], out int major) ? major : 0;
        }

        private static string Info(string key) =>
            Tizen.System.Information.TryGetValue(key, out string value) ? value : "";

        private void ShowError(string reason)
        {
            var window = new Window("error");
            window.BackButtonPressed += (s, e) => Exit();
            var background = new ElmSharp.Rectangle(window) { Color = new Color(20, 20, 19, 255) };
            background.Resize(1920, 1080);
            background.Show();
            var label = new Label(window)
            {
                Text = "<font_size=34 color=#F3F2EE>Werk could not start:<br>" + reason.Replace("&", "&amp;").Replace("<", "&lt;") + "</font_size>",
                LineWrapType = WrapType.Word,
            };
            label.Resize(1720, 900);
            label.Move(100, 100);
            label.Show();
            window.Show();
        }

        private static void Main(string[] args) => new App().Run(args);
    }
}
