use std::{fs, path::{Path, PathBuf}};

use chrono::NaiveTime;
use serde::{Deserialize, Deserializer, de::Error};


#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schedule: Schedule,
    pub camera: CameraConfig,
    pub detection: DetectionConfig,
    pub alarm: AlarmConfig,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    #[serde(deserialize_with = "hour_minute")]
    pub sleep_start: NaiveTime,
    #[serde(deserialize_with = "hour_minute")]
    pub sleep_end: NaiveTime,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraConfig {
    pub device: PathBuf,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectionConfig {
    pub interval_ms: u64,
    pub debug_image: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlarmConfig {
    pub sound: PathBuf,
    pub player: Vec<String>,
    pub trigger_seconds: u64,
    pub release_seconds: u64,
}


impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let config: Self = toml::from_str(&text)
            .map_err(|error| format!("invalid config {}: {error}", path.display()))?;

        // Fail at startup rather than silently in the morning
        if config.alarm.player.is_empty() {
            return Err("alarm.player cannot be empty".into());
        }
        if !config.alarm.sound.is_file() {
            return Err(format!("alarm sound not found: {}", config.alarm.sound.display()));
        }

        Ok(config)
    }
}


impl Schedule {
    /// Whether `now` falls within the sleep hours. The start is inclusive and the end
    /// exclusive, so `23:00..07:00` means from 23:00 through 06:59.
    pub fn is_sleep_time(&self, now: NaiveTime) -> bool {
        if self.sleep_start <= self.sleep_end {
            self.sleep_start <= now && now < self.sleep_end
        } else {
            // A range such as 23:00..07:00 crosses midnight.
            self.sleep_start <= now || now < self.sleep_end
        }
    }
}


fn hour_minute<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NaiveTime, D::Error> {
    let text = String::deserialize(deserializer)?;
    NaiveTime::parse_from_str(&text, "%H:%M")
        .map_err(|_| D::Error::custom(format!("expected a time such as \"06:30\", got \"{text}\"")))
}


#[cfg(test)]
mod tests {
    use super::*;

    fn is_sleep_time(start: &str, end: &str, now: &str) -> bool {
        let time = |text| NaiveTime::parse_from_str(text, "%H:%M").unwrap();
        Schedule { sleep_start: time(start), sleep_end: time(end) }.is_sleep_time(time(now))
    }

    #[test]
    fn range_crossing_midnight() {
        assert!(!is_sleep_time("21:30", "06:00", "21:29"));
        assert!(is_sleep_time("21:30", "06:00", "21:30"));
        assert!(is_sleep_time("21:30", "06:00", "00:00"));
        assert!(is_sleep_time("21:30", "06:00", "05:59"));
        assert!(!is_sleep_time("21:30", "06:00", "06:00"));
    }

    #[test]
    fn range_within_a_day() {
        assert!(!is_sleep_time("01:00", "09:00", "00:59"));
        assert!(is_sleep_time("01:00", "09:00", "01:00"));
        assert!(!is_sleep_time("01:00", "09:00", "09:00"));
    }

    #[test]
    fn shipped_config_is_valid() {
        let config: Config = toml::from_str(include_str!("../hexawaker.toml")).unwrap();
        assert_eq!(config.schedule.sleep_start, NaiveTime::from_hms_opt(21, 30, 0).unwrap());
    }

    #[test]
    fn invalid_time_is_rejected() {
        let text = include_str!("../hexawaker.toml").replace("06:00", "25:00");
        assert!(toml::from_str::<Config>(&text).is_err());
    }
}
