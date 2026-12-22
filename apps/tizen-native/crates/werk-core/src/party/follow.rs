//! Keeps one player on the party's timeline. Commands run at the moment they
//! name, on the relay's clock; between them a drift is taken up by playing a
//! little faster or slower, and a larger one by a seek. The web app's
//! `lib/party/playback.ts`.

use serde_json::{Value, json};

use super::session::{Command, Timeline};

/// After a seek, the position settles before drift is measured again.
const SETTLE_MS: f64 = 1500.0;
const SEEK_COOLDOWN_MS: f64 = 2000.0;
/// A shorter stall costs only this member, who catches up after it.
const BUFFER_AFTER_MS: f64 = 3000.0;
const RESUME_MS: f64 = 5000.0;
const ACCURATE_MS: f64 = 250.0;
const NUDGE_FROM_MS: f64 = 150.0;
const NUDGE_AFTER_MS: f64 = 1000.0;
const IN_STEP_MS: f64 = 50.0;
const NUDGE: f32 = 0.03;
const SEEK_DRIFT_MS: f64 = 400.0;
/// Without changes of speed, a player seeks only this far off.
const SEEK_DRIFT_FIXED_MS: f64 = 1000.0;
/// Behind by less than this at a pause, a member plays on to it.
const CATCH_UP_MS: f64 = 3000.0;
const SEEK_LEAD_MS: f64 = 250.0;
/// How long a pause or play made here stays its own, not the user's.
const OWN_CHANGE_MS: f64 = 1500.0;

/// What the player is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Player {
    pub position_ms: f64,
    pub paused: bool,
    /// Buffering.
    pub waiting: bool,
    pub loaded: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    SetPaused(bool),
    Seek(i64),
    Rate(f32),
    /// Ask the group.
    Request(Value),
    /// How far behind the party this member plays.
    Offset(f64),
    ResumeAt(f64),
    /// A member the group waited for plays on from here.
    PlayOn {
        position_ms: f64,
        when: f64,
    },
}

pub struct Follower {
    pub playlist_item_id: String,
    /// Whether drift may be taken up by changing speed.
    pub nudges: bool,
    player: Player,
    rate: f32,
    settle_until: f64,
    last_seek_at: f64,
    /// A command waiting for its moment on the relay's clock.
    scheduled: Option<(f64, Command)>,
    buffer_at: Option<f64>,
    buffering_said: bool,
    awaiting_ready: bool,
    own: Option<(bool, f64)>,
    pause_at: Option<f64>,
    last_resume: f64,
    off_since: Option<f64>,
}

impl Follower {
    pub fn new(playlist_item_id: &str, nudges: bool, player: Player, now: f64) -> Self {
        Follower {
            playlist_item_id: playlist_item_id.to_owned(),
            nudges,
            player,
            rate: 1.0,
            settle_until: 0.0,
            last_seek_at: f64::NEG_INFINITY,
            scheduled: None,
            buffer_at: None,
            buffering_said: false,
            awaiting_ready: true,
            own: Some((true, now)),
            pause_at: None,
            last_resume: 0.0,
            off_since: None,
        }
    }

    fn set_paused(&mut self, paused: bool, now: f64, out: &mut Vec<Act>) {
        self.own = Some((paused, now));
        if self.player.paused != paused {
            self.player.paused = paused;
            out.push(Act::SetPaused(paused));
        }
    }

    fn set_rate(&mut self, rate: f32, out: &mut Vec<Act>) {
        if rate != self.rate {
            self.rate = rate;
            out.push(Act::Rate(rate));
        }
    }

    fn seek_to(&mut self, position_ms: f64, now: f64, out: &mut Vec<Act>) {
        self.off_since = None;
        self.set_rate(1.0, out);
        let position = position_ms.max(0.0);
        self.player.position_ms = position;
        self.settle_until = now + SETTLE_MS;
        self.last_seek_at = now;
        out.push(Act::Seek(position as i64));
    }

    fn seek_if_off(&mut self, position_ms: f64, now: f64, out: &mut Vec<Act>) {
        if (self.player.position_ms - position_ms).abs() > ACCURATE_MS {
            self.seek_to(position_ms, now, out);
        }
    }

    fn ready(&mut self, kind: &str, relay_now: f64, playing: bool, out: &mut Vec<Act>) {
        let position = self.player.position_ms;
        out.push(Act::Request(json!({
            "type": kind,
            "when": relay_now,
            "positionMs": position,
            "isPlaying": kind == "Buffer" || !self.player.paused,
            "playlistItemId": self.playlist_item_id,
        })));
        if kind == "Ready" && self.buffering_said && !self.player.paused && playing {
            out.push(Act::PlayOn {
                position_ms: position,
                when: relay_now,
            });
        }
        self.buffering_said = kind == "Buffer";
    }

    /// A command from the relay. `now` is monotonic, `relay_now` the relay's.
    pub fn command(&mut self, command: &Command, now: f64, relay_now: f64) -> Vec<Act> {
        let mut out = Vec::new();
        if command.playlist_item_id != self.playlist_item_id {
            return out;
        }
        self.scheduled = None;
        self.pause_at = None;
        let delay = command.when - relay_now;
        match command.command.as_str() {
            "Unpause" if delay > 0.0 => {
                self.seek_if_off(command.position_ms, now, &mut out);
                self.scheduled = Some((command.when, command.clone()));
            }
            "Unpause" => {
                let late = command.position_ms - delay;
                if (self.player.position_ms - late).abs() > ACCURATE_MS {
                    self.seek_to(late + SEEK_LEAD_MS, now, &mut out);
                }
                self.set_paused(false, now, &mut out);
            }
            "Pause" if delay > 0.0 => self.scheduled = Some((command.when, command.clone())),
            "Pause" => self.pause_on(command.position_ms, now, &mut out),
            "Seek" => {
                self.set_paused(true, now, &mut out);
                self.seek_to(command.position_ms, now, &mut out);
                self.awaiting_ready = true;
            }
            "Stop" => self.set_paused(true, now, &mut out),
            _ => {}
        }
        out
    }

    /// A member just behind plays on to where the group paused, rather than
    /// jumping.
    fn pause_on(&mut self, position_ms: f64, now: f64, out: &mut Vec<Act>) {
        let behind = position_ms - self.player.position_ms;
        if !self.player.paused && behind > ACCURATE_MS && behind < CATCH_UP_MS {
            self.pause_at = Some(position_ms);
            return;
        }
        self.pause_at = None;
        self.set_paused(true, now, out);
        self.seek_if_off(position_ms, now, out);
    }

    /// Takes where the player is now, and runs what is due. `live` is whether
    /// the relay is there.
    pub fn tick(
        &mut self,
        player: Player,
        timeline: Option<&Timeline>,
        live: bool,
        now: f64,
        relay_now: f64,
    ) -> Vec<Act> {
        let mut out = Vec::new();
        let before = std::mem::replace(&mut self.player, player);
        if !player.loaded {
            return out;
        }
        // Away from the relay the player is the user's.
        if !live {
            self.set_rate(1.0, &mut out);
            return out;
        }
        let timeline = timeline.filter(|t| t.playlist_item_id == self.playlist_item_id);
        let playing = timeline.is_some_and(|t| t.playing);
        if player.waiting && !before.waiting && playing {
            self.buffer_at = Some(now + BUFFER_AFTER_MS);
        }
        if !player.waiting {
            self.buffer_at = None;
            if before.waiting && self.buffering_said {
                self.ready("Ready", relay_now, playing, &mut out);
            }
        }
        if self.buffer_at.is_some_and(|at| now >= at) && playing {
            self.buffer_at = None;
            self.ready("Buffer", relay_now, playing, &mut out);
        }
        // A pause or play that didn't come from here came from the user.
        if before.loaded && before.paused != player.paused && timeline.is_some() {
            let ours = self
                .own
                .is_some_and(|(paused, at)| paused == player.paused && now - at < OWN_CHANGE_MS);
            if !ours && player.paused == playing {
                let kind = if player.paused { "Pause" } else { "Unpause" };
                out.push(Act::Request(json!({ "type": kind })));
            }
        }
        if self
            .scheduled
            .as_ref()
            .is_some_and(|(when, _)| relay_now >= *when)
            && let Some((_, command)) = self.scheduled.take()
        {
            if command.command == "Unpause" {
                self.set_paused(false, now, &mut out);
            } else {
                self.pause_on(command.position_ms, now, &mut out);
            }
        }
        if self.awaiting_ready && !player.waiting && now - self.last_seek_at > 300.0 {
            self.awaiting_ready = false;
            out.push(Act::Request(
                json!({"type": "IgnoreWait", "ignoreWait": false}),
            ));
            self.ready("Ready", relay_now, playing, &mut out);
        }
        let Some(timeline) = timeline else {
            return out;
        };
        if !player.paused && now - self.last_resume >= RESUME_MS {
            self.last_resume = now;
            out.push(Act::ResumeAt(self.player.position_ms));
        }
        if let Some(at) = self.pause_at {
            if self.player.position_ms >= at - IN_STEP_MS {
                self.pause_on(at, now, &mut out);
            }
            return out;
        }
        if !timeline.playing || self.player.paused || player.waiting {
            self.off_since = None;
            self.set_rate(1.0, &mut out);
            return out;
        }
        if now < self.settle_until {
            return out;
        }
        let expected = timeline.position_at(relay_now);
        let drift = self.player.position_ms - expected;
        out.push(Act::Offset(-drift));
        let limit = if self.nudges {
            SEEK_DRIFT_MS
        } else {
            SEEK_DRIFT_FIXED_MS
        };
        if drift.abs() > limit {
            if now - self.last_seek_at > SEEK_COOLDOWN_MS {
                self.seek_to(expected + SEEK_LEAD_MS, now, &mut out);
            }
            return out;
        }
        if !self.nudges {
            self.set_rate(1.0, &mut out);
            return out;
        }
        // Ahead plays slower, behind faster, until in step or past it.
        let way = if drift > 0.0 {
            1.0 - NUDGE
        } else {
            1.0 + NUDGE
        };
        if self.rate == 1.0 {
            if drift.abs() <= NUDGE_FROM_MS {
                self.off_since = None;
            } else if *self.off_since.get_or_insert(now) <= now - NUDGE_AFTER_MS {
                self.off_since = None;
                self.set_rate(way, &mut out);
            }
        } else if drift.abs() < IN_STEP_MS || self.rate != way {
            self.set_rate(1.0, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(position_ms: f64, paused: bool) -> Player {
        Player {
            position_ms,
            paused,
            waiting: false,
            loaded: true,
        }
    }

    fn timeline(position_ms: f64, playing: bool) -> Timeline {
        Timeline {
            playlist_item_id: "p".into(),
            position_ms,
            when: 0.0,
            playing,
        }
    }

    #[test]
    fn a_play_command_runs_at_its_moment() {
        let mut f = Follower::new("p", true, player(0.0, true), 0.0);
        let command = Command {
            playlist_item_id: "p".into(),
            command: "Unpause".into(),
            position_ms: 10_000.0,
            when: 500.0,
        };
        assert_eq!(f.command(&command, 0.0, 0.0), [Act::Seek(10_000)]);
        let waiting = f.tick(player(10_000.0, true), None, true, 100.0, 100.0);
        assert!(!waiting.contains(&Act::SetPaused(false)));
        let due = f.tick(player(10_000.0, true), None, true, 600.0, 600.0);
        assert!(due.contains(&Act::SetPaused(false)));
    }

    #[test]
    fn a_small_drift_is_taken_up_by_speed_and_a_large_one_by_a_seek() {
        let mut f = Follower::new("p", true, player(0.0, false), 0.0);
        let group = timeline(0.0, true);
        f.tick(
            player(9700.0, false),
            Some(&group),
            true,
            10_000.0,
            10_000.0,
        );
        let out = f.tick(
            player(10_800.0, false),
            Some(&group),
            true,
            11_100.0,
            11_100.0,
        );
        assert!(out.contains(&Act::Rate(1.03)), "{out:?}");
        let out = f.tick(
            player(2000.0, false),
            Some(&group),
            true,
            20_000.0,
            20_000.0,
        );
        assert!(out.contains(&Act::Seek(20_250)), "{out:?}");
    }

    #[test]
    fn the_users_own_pause_is_asked_of_the_group() {
        let mut f = Follower::new("p", false, player(0.0, false), 0.0);
        let group = timeline(0.0, true);
        f.tick(player(5000.0, false), Some(&group), true, 5000.0, 5000.0);
        let out = f.tick(player(5000.0, true), Some(&group), true, 5100.0, 5100.0);
        assert!(
            out.contains(&Act::Request(json!({"type": "Pause"}))),
            "{out:?}"
        );
    }
}
