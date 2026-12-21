using System;
using System.IO;
using Tizen.Applications;
using Tizen.Multimedia;

namespace WerkTizen
{
    /// Native UI sound effects via Tizen.Multimedia.WavPlayer.
    /// Hard safety gate: automatically mutes while TvPlayer is active (Playing/Preparing)
    /// so WavPlayer never steals audio focus or stalls hardware video playback.
    internal sealed class SfxBridge
    {
        private readonly string _sfxDir;
        private readonly Func<bool> _isVideoActive;
        public bool Enabled { get; set; } = true;

        public SfxBridge(Func<bool> isVideoActive)
        {
            _sfxDir = Path.Combine(Application.Current.DirectoryInfo.Resource, "sfx");
            _isVideoActive = isVideoActive;
        }

        public void Play(byte sfxId)
        {
            if (!Enabled) return;
            // Never contend for audio focus while hardware video player is active
            if (sfxId != 0 && _isVideoActive()) return;

            string file = sfxId switch
            {
                0 => "werk-chime.wav",
                1 => "focus.wav",
                2 => "confirm.wav",
                3 => "back.wav",
                _ => null
            };
            if (file == null) return;

            string path = Path.Combine(_sfxDir, file);
            if (!File.Exists(path)) return;

            try
            {
                using var policy = new AudioStreamPolicy(AudioStreamType.Media);
                _ = WavPlayer.StartAsync(path, policy);
            }
            catch (Exception ex)
            {
                HostLog.Write("sfx: " + ex.Message);
            }
        }
    }
}
