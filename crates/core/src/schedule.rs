//! Quand lancer une sauvegarde. Les heures sont celles de l'ordinateur.

use jiff::{civil::Date, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "every", rename_all = "snake_case")]
pub enum Schedule {
    #[default]
    Manual,
    Hour {
        minute: i8,
    },
    Day {
        hour: i8,
        minute: i8,
    },
    /// 1 pour lundi, 7 pour dimanche.
    Week {
        weekday: i8,
        hour: i8,
        minute: i8,
    },
    /// Le dernier jour du mois si `day` n'existe pas ce mois-là.
    Month {
        day: i8,
        hour: i8,
        minute: i8,
    },
}

impl Schedule {
    pub fn is_valid(&self) -> bool {
        let time = |h: i8, m: i8| (0..24).contains(&h) && (0..60).contains(&m);
        match *self {
            Schedule::Manual => true,
            Schedule::Hour { minute } => time(0, minute),
            Schedule::Day { hour, minute } => time(hour, minute),
            Schedule::Week {
                weekday,
                hour,
                minute,
            } => (1..=7).contains(&weekday) && time(hour, minute),
            Schedule::Month { day, hour, minute } => (1..=31).contains(&day) && time(hour, minute),
        }
    }

    /// Jours entre deux moments prévus, au plus.
    pub fn period_days(&self) -> i64 {
        match self {
            Schedule::Manual | Schedule::Hour { .. } | Schedule::Day { .. } => 1,
            Schedule::Week { .. } => 7,
            Schedule::Month { .. } => 31,
        }
    }

    /// Moment prévu dans la période de `now`, décalée de `shift` périodes.
    fn slot(&self, now: &ZonedDateTime, shift: i32) -> Option<ZonedDateTime> {
        let at = |date: Date, h: i8, m: i8| {
            date.at(h, m, 0, 0)
                .to_zoned_datetime(now.time_zone().clone())
                .ok()
        };
        let today = now.date();
        match *self {
            Schedule::Manual => None,
            Schedule::Hour { minute } => now
                .with()
                .minute(minute)
                .second(0)
                .subsec_nanosecond(0)
                .build()
                .ok()?
                .checked_add(shift.hours())
                .ok(),
            Schedule::Day { hour, minute } => {
                at(today.checked_add(shift.days()).ok()?, hour, minute)
            }
            Schedule::Week {
                weekday,
                hour,
                minute,
            } => {
                let gap = i32::from(weekday) - i32::from(today.weekday().to_monday_one_offset());
                at(
                    today.checked_add((gap + 7 * shift).days()).ok()?,
                    hour,
                    minute,
                )
            }
            Schedule::Month { day, hour, minute } => {
                let month = today.first_of_month().checked_add(shift.months()).ok()?;
                let day = day.min(month.days_in_month());
                at(month.with().day(day).build().ok()?, hour, minute)
            }
        }
    }

    /// Dernier moment prévu, au plus tard maintenant.
    pub fn latest(&self, now: &ZonedDateTime) -> Option<ZonedDateTime> {
        [1, 0, -1, -2]
            .iter()
            .filter_map(|s| self.slot(now, *s))
            .find(|z| z <= now)
    }

    /// Prochain moment prévu, après maintenant.
    pub fn next(&self, now: &ZonedDateTime) -> Option<ZonedDateTime> {
        [-1, 0, 1, 2]
            .iter()
            .filter_map(|s| self.slot(now, *s))
            .find(|z| z > now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> ZonedDateTime {
        format!("{s}[America/Toronto]").parse().unwrap()
    }

    fn check(s: Schedule, now: &str, latest: &str, next: &str) {
        assert!(s.is_valid());
        assert_eq!(s.latest(&z(now)), Some(z(latest)), "dernier, {s:?}, {now}");
        assert_eq!(s.next(&z(now)), Some(z(next)), "prochain, {s:?}, {now}");
    }

    #[test]
    fn finds_the_moments_around_now() {
        let day = Schedule::Day {
            hour: 20,
            minute: 30,
        };
        check(
            day,
            "2026-12-31T20:29:59",
            "2026-12-30T20:30:00",
            "2026-12-31T20:30:00",
        );
        check(
            day,
            "2026-12-31T20:30:00",
            "2026-12-31T20:30:00",
            "2027-01-01T20:30:00",
        );
        check(
            Schedule::Hour { minute: 15 },
            "2026-12-31T00:05:00",
            "2026-12-30T23:15:00",
            "2026-12-31T00:15:00",
        );
        // Le 31 décembre 2026 est un jeudi.
        check(
            Schedule::Week {
                weekday: 5,
                hour: 8,
                minute: 0,
            },
            "2026-12-31T12:00:00",
            "2026-12-25T08:00:00",
            "2027-01-01T08:00:00",
        );
        check(
            Schedule::Month {
                day: 31,
                hour: 1,
                minute: 0,
            },
            "2027-02-10T12:00:00",
            "2027-01-31T01:00:00",
            "2027-02-28T01:00:00",
        );
    }

    #[test]
    fn survives_the_missing_hour_of_spring() {
        let s = Schedule::Day {
            hour: 2,
            minute: 30,
        };
        let next = s.next(&z("2027-03-14T00:00:00")).unwrap();
        assert_eq!(next, z("2027-03-14T03:30:00"));
    }

    #[test]
    fn refuses_impossible_moments() {
        assert!(!Schedule::Day {
            hour: 24,
            minute: 0
        }
        .is_valid());
        assert!(!Schedule::Hour { minute: -1 }.is_valid());
        assert!(!Schedule::Week {
            weekday: 0,
            hour: 1,
            minute: 0
        }
        .is_valid());
        assert!(!Schedule::Month {
            day: 32,
            hour: 1,
            minute: 0
        }
        .is_valid());
        assert_eq!(Schedule::Manual.next(&z("2026-12-31T00:00:00")), None);
    }
}
