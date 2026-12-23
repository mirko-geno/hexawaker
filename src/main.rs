use std::{
    env,
    path::PathBuf,
    process::ExitCode,
    thread::sleep,
    time::{Duration, Instant},
};
use burn_flex::Flex;
use chrono::Local;

use hexawaker::{
    alarm::{AlarmLogic, Player},
    camera::Camera,
    config::Config,
    debug_println,
    model,
    sleep_person_yolo26n,
};

/// How often the clock is checked during sleep hours. Sleeping straight until the end
/// would miss changes to the system clock.
const SLEEP_POLL: Duration = Duration::from_secs(20);


fn main() -> ExitCode {
    let path = env::args_os().nth(1).map_or("hexawaker.toml".into(), PathBuf::from);
    let config = match Config::load(&path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Error: {error}");
            return ExitCode::FAILURE;
        }
    };

    type Backend = Flex;
    let device = Default::default();

    let model = sleep_person_yolo26n::Model::<Backend>::from_embedded(&device);
    debug_println!("Model loaded!");

    let interval = Duration::from_millis(config.detection.interval_ms);
    let mut camera = Camera::new(config.camera);
    let mut player = Player::new(config.alarm.player, config.alarm.sound);
    let mut logic = AlarmLogic::new(
        Duration::from_secs(config.alarm.trigger_seconds),
        Duration::from_secs(config.alarm.release_seconds),
    );

    loop {
        if config.schedule.is_sleep_time(Local::now().time()) {
            debug_println!("It's sleep time");
            logic.reset();
            player.set_playing(false);
            camera.close();
            sleep(SLEEP_POLL);
            continue
        }

        // Without a frame the alarm stays as it was: a broken camera is not a way out
        if let Some(image) = camera.capture() {
            let captured_at = Instant::now();
            let detections = model::analyze_image(&device, &model, &image);
            debug_println!("Got {} detections in {:?}", detections.len(), captured_at.elapsed());

            if let Some(path) = &config.detection.debug_image {
                model::save_detections(&image, &detections, path);
            }

            player.set_playing(logic.observe(!detections.is_empty(), captured_at));
        }

        sleep(interval);
    }
}
