// Acceleration math for cursor movement.
//
// Uses a power-curve formula with optional time-based acceleration:
//   base = base_speed * |normalized_stick|^exponent
//   time_mult = min(1.0 + elapsed_seconds * acceleration_rate, max_acceleration)
//   output_speed = base * modifier * time_mult

use std::time::Instant;

/// Compute the pixel-per-tick displacement for one axis.
///
/// * `raw` – stick value in [-32768, 32767]
/// * `deadzone` – fraction in [0, 1) below which input is ignored
/// * `base_speed` – max pixels per tick at full deflection
/// * `exponent` – curve shape (1.0 = linear, >1 = slow start, <1 = fast start)
/// * `modifier` – multiplier (e.g. 0.3 for slow-mode, 2.0 for fast-mode)
pub fn compute_displacement(
    raw: i16,
    deadzone: f64,
    base_speed: f64,
    exponent: f64,
    modifier: f64,
) -> f64 {
    let max = if raw < 0 { 32768.0 } else { 32767.0 };
    let normalized = (raw as f64) / max; // [-1, 1]
    let abs_norm = normalized.abs();

    if abs_norm < deadzone {
        return 0.0;
    }

    // Re-map so that the edge of the deadzone is 0 and full deflection is 1
    let remapped = (abs_norm - deadzone) / (1.0 - deadzone);
    let curved = remapped.powf(exponent);
    let speed = base_speed * curved * modifier * normalized.signum();
    speed
}

/// Tracks time-based acceleration state.
///
/// When the joystick is held outside the deadzone continuously, a time
/// multiplier ramps up from 1.0, increasing cursor speed over time.
/// Returns to 1.0 when the stick returns to center.
pub struct AccelerationState {
    active_since: Option<Instant>,
}

impl Default for AccelerationState {
    fn default() -> Self {
        Self { active_since: None }
    }
}

impl AccelerationState {
    /// Update and return the current time-based acceleration multiplier.
    ///
    /// * `stick_active` – true if stick magnitude is above deadzone
    /// * `rate` – multiplier increase per second (e.g. 2.0)
    /// * `max_mult` – cap on the time multiplier (e.g. 3.0)
    pub fn update(&mut self, stick_active: bool, rate: f64, max_mult: f64) -> f64 {
        if !stick_active {
            self.active_since = None;
            return 1.0;
        }
        let now = Instant::now();
        let start = *self.active_since.get_or_insert(now);
        let elapsed = now.duration_since(start).as_secs_f64();
        (1.0 + elapsed * rate).min(max_mult)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_stick_returns_zero() {
        assert_eq!(compute_displacement(0, 0.15, 10.0, 2.0, 1.0), 0.0);
    }

    #[test]
    fn inside_deadzone_returns_zero() {
        let v = (32767.0 * 0.10) as i16;
        assert_eq!(compute_displacement(v, 0.15, 10.0, 2.0, 1.0), 0.0);
    }

    #[test]
    fn full_deflection_returns_base_speed() {
        let d = compute_displacement(32767, 0.0, 10.0, 1.0, 1.0);
        assert!((d - 10.0).abs() < 0.01);
    }

    #[test]
    fn negative_direction() {
        let d = compute_displacement(-32768, 0.0, 10.0, 1.0, 1.0);
        assert!((d + 10.0).abs() < 0.01);
    }

    #[test]
    fn modifier_scales_speed() {
        let d = compute_displacement(32767, 0.0, 10.0, 1.0, 0.5);
        assert!((d - 5.0).abs() < 0.01);
    }

    #[test]
    fn acceleration_inactive_returns_one() {
        let mut accel = AccelerationState::default();
        assert_eq!(accel.update(false, 2.0, 3.0), 1.0);
    }

    #[test]
    fn acceleration_starts_at_one() {
        let mut accel = AccelerationState::default();
        let m = accel.update(true, 2.0, 3.0);
        // Just activated, elapsed ~0 → multiplier ≈ 1.0
        assert!(m >= 1.0 && m < 1.1);
    }

    #[test]
    fn acceleration_resets_on_inactive() {
        let mut accel = AccelerationState::default();
        accel.update(true, 2.0, 3.0);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = accel.update(true, 2.0, 3.0);
        // Reset
        let m = accel.update(false, 2.0, 3.0);
        assert_eq!(m, 1.0);
        // Restart — should be near 1.0 again
        let m = accel.update(true, 2.0, 3.0);
        assert!(m >= 1.0 && m < 1.1);
    }
}
