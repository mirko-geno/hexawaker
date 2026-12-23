use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};


/// Decides when the alarm should sound. It works with elapsed time instead of a number
/// of frames because inference time depends on the hardware.
pub struct AlarmLogic {
    trigger: Duration,
    release: Duration,
    lying_since: Option<Instant>,
    absent_since: Option<Instant>,
    ringing: bool,
}

impl AlarmLogic {
    pub fn new(trigger: Duration, release: Duration) -> Self {
        Self { trigger, release, lying_since: None, absent_since: None, ringing: false }
    }

    /// Registers what was seen in one frame and returns whether the alarm should sound.
    pub fn observe(&mut self, lying: bool, now: Instant) -> bool {
        if lying {
            self.absent_since = None;
            let since = *self.lying_since.get_or_insert(now);
            if now - since >= self.trigger {
                self.ringing = true;
            }
        } else {
            // Shorter absences are treated as missed detections
            let since = *self.absent_since.get_or_insert(now);
            if now - since >= self.release {
                self.lying_since = None;
                self.ringing = false;
            }
        }

        self.ringing
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.trigger, self.release);
    }
}


/// Loops a sound on a separate thread, so there are no gaps while the model is running.
pub struct Player {
    command: Vec<String>,
    sound: PathBuf,
    playing: Option<(Sender<()>, JoinHandle<()>)>,
}

impl Player {
    pub fn new(command: Vec<String>, sound: PathBuf) -> Self {
        Self { command, sound, playing: None }
    }

    pub fn set_playing(&mut self, play: bool) {
        if play && self.playing.is_none() {
            eprintln!("Alarm on");
            let (stop, stopped) = mpsc::channel();
            let command = self.command.clone();
            let sound = self.sound.clone();
            let thread = thread::spawn(move || play_loop(&command, &sound, &stopped));
            self.playing = Some((stop, thread));
        } else if !play && let Some((stop, thread)) = self.playing.take() {
            // Dropping the sender is the signal to stop
            drop(stop);
            let _ = thread.join();
            eprintln!("Alarm off");
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.set_playing(false);
    }
}


fn play_loop(command: &[String], sound: &Path, stopped: &Receiver<()>) {
    const POLL: Duration = Duration::from_millis(50);
    const RETRY: Duration = Duration::from_secs(1);

    let should_stop = |wait| {
        !matches!(stopped.recv_timeout(wait), Err(RecvTimeoutError::Timeout))
    };
    let mut failing = false;

    loop {
        let result = Command::new(&command[0])
            .args(&command[1..])
            .arg(sound)
            .stdin(Stdio::null())
            .spawn()
            .and_then(|mut child| {
                loop {
                    if let Some(status) = child.try_wait()? {
                        return Ok(Some(status));
                    }
                    if should_stop(POLL) {
                        kill(&mut child);
                        return Ok(None);
                    }
                }
            });

        let failure = match result {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => None,
            Ok(Some(status)) => Some(status.to_string()),
            Err(error) => Some(error.to_string()),
        };

        // The speaker may be disconnected: keep trying, but log it only once
        if let Some(failure) = &failure {
            if !failing {
                eprintln!("Cannot play the alarm, retrying: {failure}");
            }
            if should_stop(RETRY) {
                return;
            }
        }
        failing = failure.is_some();
    }
}


fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `(second, lying)` observations and returns the state after each one.
    fn run(observations: &[(u64, bool)]) -> Vec<bool> {
        let start = Instant::now();
        let mut logic = AlarmLogic::new(Duration::from_secs(30), Duration::from_secs(10));
        observations.iter()
            .map(|&(second, lying)| logic.observe(lying, start + Duration::from_secs(second)))
            .collect()
    }

    #[test]
    fn rings_after_trigger_time() {
        assert_eq!(run(&[(0, true), (29, true), (30, true)]), [false, false, true]);
    }

    #[test]
    fn short_misses_do_not_restart_the_count() {
        assert_eq!(run(&[(0, true), (15, false), (20, true), (30, true)]),
            [false, false, false, true]);
    }

    #[test]
    fn getting_up_restarts_the_count() {
        assert_eq!(run(&[(0, true), (5, false), (15, false), (20, true), (40, true), (50, true)]),
            [false, false, false, false, false, true]);
    }

    #[test]
    fn stops_only_after_release_time_and_rings_again() {
        assert_eq!(
            run(&[(0, true), (30, true), (31, false), (40, false), (41, false),
                (50, true), (80, true)]),
            [false, true, true, true, false, false, true]);
    }

    #[test]
    fn a_miss_while_ringing_does_not_count_towards_a_later_release() {
        assert_eq!(run(&[(0, true), (30, true), (35, false), (40, true), (46, false)]),
            [false, true, true, true, true]);
    }

    #[test]
    fn stopping_kills_the_player_right_away() {
        let mut player = Player::new(vec!["sleep".into()], "60".into());
        player.set_playing(true);
        thread::sleep(Duration::from_millis(200));

        let start = Instant::now();
        player.set_playing(false);
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_missing_player_can_still_be_stopped() {
        let mut player = Player::new(vec!["/nonexistent".into()], "x".into());
        player.set_playing(true);
        thread::sleep(Duration::from_millis(200));
        player.set_playing(false);
    }
}
