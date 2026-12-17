//! Local-time formatting for the Clock module.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl LocalTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Self {
        Self {
            hour,
            minute,
            second,
        }
    }
}

pub fn format_clock(t: LocalTime, use_24h: bool) -> String {
    let h = t.hour % 24;
    let (m, s) = (t.minute % 60, t.second % 60);
    if use_24h {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        let suffix = if h < 12 { "AM" } else { "PM" };
        let h12 = match h % 12 {
            0 => 12,
            x => x,
        };
        format!("{h12}:{m:02}:{s:02} {suffix}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_and_noon_in_12h() {
        assert_eq!(format_clock(LocalTime::new(0, 5, 9), false), "12:05:09 AM");
        assert_eq!(format_clock(LocalTime::new(12, 0, 0), false), "12:00:00 PM");
        assert_eq!(format_clock(LocalTime::new(11, 59, 59), false), "11:59:59 AM");
        assert_eq!(format_clock(LocalTime::new(23, 59, 59), false), "11:59:59 PM");
    }

    #[test]
    fn twenty_four_hour_form() {
        assert_eq!(format_clock(LocalTime::new(0, 5, 9), true), "00:05:09");
        assert_eq!(format_clock(LocalTime::new(23, 59, 59), true), "23:59:59");
    }

    #[test]
    fn out_of_range_fields_wrap() {
        assert_eq!(format_clock(LocalTime::new(24, 60, 60), true), "00:00:00");
    }
}
