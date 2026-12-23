use chrono::{Datelike, Duration, NaiveDateTime};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ALLOWED_SPEEDS: [u8; 5] = [0, 1, 2, 5, 10];

#[derive(Debug, Error)]
pub enum ClockError {
    #[error("Invalid clock speed: {0}. Allowed values are 0, 1, 2, 5, 10")]
    InvalidSpeed(u8),
    #[error("Invalid start date format: {0}. Expected YYYY-MM-DDTHH:MM:SS")]
    InvalidStartDate(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldClock {
    pub current_date: String,
    pub current_time: String,
    pub iso_timestamp: String,
    pub speed: u8,
    pub paused: bool,
    pub day_of_year: u32,
}

#[derive(Debug, Clone)]
pub struct SimulationClock {
    current: NaiveDateTime,
    speed: u8,
    paused: bool,
    accumulator_seconds: f64,
    base_game_minutes_per_real_second: f64,
}

impl SimulationClock {
    pub fn from_iso(
        iso: &str,
        speed: u8,
        paused: bool,
        base_game_minutes_per_real_second: f64,
    ) -> Result<Self, ClockError> {
        if !ALLOWED_SPEEDS.contains(&speed) {
            return Err(ClockError::InvalidSpeed(speed));
        }
        let current = NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S")
            .map_err(|_| ClockError::InvalidStartDate(iso.to_string()))?;

        let effective_paused = paused || speed == 0;
        let effective_speed = if effective_paused { 0 } else { speed };

        Ok(Self {
            current,
            speed: effective_speed,
            paused: effective_paused,
            accumulator_seconds: 0.0,
            base_game_minutes_per_real_second,
        })
    }

    pub fn set_speed(&mut self, speed: u8) -> Result<(), ClockError> {
        if !ALLOWED_SPEEDS.contains(&speed) {
            return Err(ClockError::InvalidSpeed(speed));
        }
        self.speed = speed;
        self.paused = speed == 0;
        if self.paused {
            self.accumulator_seconds = 0.0;
        }
        Ok(())
    }

    /// Advances the authoritative world clock using delta time and an internal accumulator.
    /// Completely decoupled from client FPS or tick cadence.
    /// Returns the number of simulated in-game seconds advanced on this step.
    pub fn advance(&mut self, real_delta_seconds: f64) -> f64 {
        if self.paused
            || self.speed == 0
            || !real_delta_seconds.is_finite()
            || real_delta_seconds <= 0.0
        {
            return 0.0;
        }
        let game_seconds = real_delta_seconds
            * (self.speed as f64)
            * self.base_game_minutes_per_real_second
            * 60.0;
        self.accumulator_seconds += game_seconds;

        let whole_seconds = self.accumulator_seconds.floor() as i64;
        if whole_seconds > 0 {
            self.accumulator_seconds -= whole_seconds as f64;
            self.current += Duration::seconds(whole_seconds);
        }
        game_seconds
    }

    pub fn current_datetime(&self) -> NaiveDateTime {
        self.current
    }

    pub fn current_hour_fraction(&self) -> f32 {
        use chrono::Timelike;
        self.current.hour() as f32 + (self.current.minute() as f32 / 60.0)
    }

    pub fn speed(&self) -> u8 {
        self.speed
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn iso_string(&self) -> String {
        self.current.format("%Y-%m-%dT%H:%M:%S").to_string()
    }

    pub fn to_view(&self) -> WorldClock {
        WorldClock {
            current_date: self.current.format("%Y-%m-%d").to_string(),
            current_time: self.current.format("%H:%M").to_string(),
            iso_timestamp: self.iso_string(),
            speed: self.speed,
            paused: self.paused,
            day_of_year: self.current.ordinal(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_advances_and_rolls_over_midnight() {
        let mut clock = SimulationClock::from_iso("0844-04-01T23:58:00", 1, false, 1.0).unwrap();
        // 3 real seconds at 1x with 1 game-minute/real-sec => +3 game minutes => 00:01 next day
        clock.advance(3.0);
        let view = clock.to_view();
        assert_eq!(view.current_date, "0844-04-02");
        assert_eq!(view.current_time, "00:01");
    }

    #[test]
    fn clock_stops_when_paused() {
        let mut clock = SimulationClock::from_iso("0844-04-01T08:00:00", 1, false, 1.0).unwrap();
        clock.set_speed(0).unwrap();
        assert!(clock.is_paused());
        clock.advance(10.0);
        assert_eq!(clock.to_view().current_time, "08:00");
    }

    #[test]
    fn clock_rejects_invalid_speed() {
        let mut clock = SimulationClock::from_iso("0844-04-01T08:00:00", 1, false, 1.0).unwrap();
        assert!(clock.set_speed(3).is_err());
        assert!(clock.set_speed(99).is_err());
    }

    #[test]
    fn clock_supports_all_valid_speeds() {
        for &spd in &[1u8, 2, 5, 10] {
            let mut clock =
                SimulationClock::from_iso("0844-04-01T08:00:00", spd, false, 1.0).unwrap();
            clock.advance(1.0);
            let expected_min = format!("08:{:02}", spd);
            assert_eq!(clock.to_view().current_time, expected_min);
        }
    }
}
