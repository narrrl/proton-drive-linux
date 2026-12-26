//! Epoch seconds: the clock, and the conversion at the SDK boundary.

use std::time::{SystemTime, UNIX_EPOCH};

use proton_drive_rs::ModificationTime;

/// Current wall-clock time as epoch seconds (0 if the clock is before the epoch).
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A UTC modification time, or `None` when outside the SDK's supported range.
pub fn modification_time(seconds: i64) -> Option<ModificationTime> {
    chrono::DateTime::from_timestamp(seconds, 0).map(|time| time.fixed_offset())
}

/// `seconds` as Drive keeps the time a file claims to have, or `None` when
/// outside the SDK's supported range.
pub fn claimed_time(seconds: i64) -> Option<String> {
    modification_time(seconds).map(|time| time.to_rfc3339())
}

/// Epoch seconds of a time a file on Drive claims to have. `None` for text that
/// is no such time, since any client may have written it.
pub fn claimed_secs(claimed: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(claimed)
        .ok()
        .map(|time| time.timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_seconds_preserve_the_instant_including_before_1970() {
        for seconds in [-1, 0, 1_709_208_000, 1_782_482_460] {
            let time = modification_time(seconds).unwrap();
            assert_eq!(time.timestamp(), seconds);
            assert_eq!(time.offset().local_minus_utc(), 0);
            assert_eq!(time.timestamp_subsec_nanos(), 0);
        }
        assert_eq!(
            modification_time(-1).unwrap().to_rfc3339(),
            "1969-12-31T23:59:59+00:00"
        );
    }

    #[test]
    fn a_claimed_time_reads_back_as_it_was_written() {
        for seconds in [-1, 0, 1_600_000_000] {
            let claimed = claimed_time(seconds).unwrap();
            assert_eq!(claimed_secs(&claimed), Some(seconds));
        }
        assert_eq!(claimed_time(i64::MAX), None);
        // As other clients write it: with a fraction, and an offset.
        assert_eq!(
            claimed_secs("2020-09-13T14:26:40.123+02:00"),
            Some(1_600_000_000)
        );
        assert_eq!(claimed_secs("yesterday"), None);
    }

    #[test]
    fn out_of_range_seconds_omit_the_timestamp() {
        assert!(modification_time(i64::MIN).is_none());
        assert!(modification_time(i64::MAX).is_none());
    }
}
