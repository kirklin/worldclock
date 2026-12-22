use crate::settings::{Clock, Settings};
use crate::system;

const DAY: i64 = 86_400;
const HOUR: f64 = 3600.;
const THURSDAY: i64 = 4;
const WAKE: u32 = 7 * 60;
const SLEEP: u32 = 22 * 60;
const NOTICE: f64 = 14. * DAY as f64;
pub const STEP: f64 = 15. * 60.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Work,
    Awake,
    Night,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day {
    pub start: f64,
    pub end: f64,
}

impl Day {
    pub fn containing(zone: &str, unix: f64) -> Self {
        let start = system::day_start(zone, unix);
        Self {
            start,
            end: system::day_start(zone, start + 36. * HOUR),
        }
    }

    pub fn contains(&self, unix: f64) -> bool {
        (self.start..self.end).contains(&unix)
    }

    pub fn fraction(&self, unix: f64) -> f32 {
        ((unix - self.start) / (self.end - self.start)).clamp(0., 1.) as f32
    }

    pub fn instant(&self, fraction: f32) -> f64 {
        let steps = ((self.end - self.start) * f64::from(fraction.clamp(0., 1.)) / STEP).round();
        (self.start + steps * STEP).min(self.end - STEP)
    }

    fn steps(&self) -> impl Iterator<Item = f64> + use<> {
        let start = self.start;
        let count = ((self.end - self.start) / STEP).round() as usize;
        (0..count).map(move |step| start + step as f64 * STEP)
    }
}

#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub zone: &'a str,
    pub country: Option<&'a str>,
}

impl<'a> From<&'a Clock> for Place<'a> {
    fn from(clock: &'a Clock) -> Self {
        Self {
            zone: &clock.zone,
            country: clock.country.as_deref(),
        }
    }
}

pub fn phase(place: Place, settings: &Settings, unix: f64) -> Phase {
    let local = unix.floor() as i64 + system::offset_seconds(place.zone, unix);
    let minutes = (local.rem_euclid(DAY) / 60) as u32;
    let weekday = (local.div_euclid(DAY) + THURSDAY).rem_euclid(7) as usize;
    let weekend = system::weekend(place.country.unwrap_or("001"));
    if !weekend[weekday] && (settings.work_start..settings.work_end).contains(&minutes) {
        Phase::Work
    } else if (WAKE..SLEEP).contains(&minutes) {
        Phase::Awake
    } else {
        Phase::Night
    }
}

pub fn phases(place: Place, settings: &Settings, day: Day) -> Vec<(f32, f32, Phase)> {
    let mut phases: Vec<(f32, f32, Phase)> = Vec::new();
    for unix in day.steps() {
        let phase = phase(place, settings, unix);
        let end = day.fraction(unix + STEP);
        match phases.last_mut() {
            Some(last) if last.2 == phase => last.1 = end,
            _ => phases.push((day.fraction(unix), end, phase)),
        }
    }
    phases
}

pub fn shared_work(places: &[Place], settings: &Settings, day: Day) -> Option<(f64, f64)> {
    let mut longest: Option<(f64, f64)> = None;
    let mut current: Option<(f64, f64)> = None;
    for unix in day.steps() {
        let shared = places
            .iter()
            .all(|place| phase(*place, settings, unix) == Phase::Work);
        current = shared.then(|| (current.map_or(unix, |(start, _)| start), unix + STEP));
        if let Some((start, end)) = current
            && longest.is_none_or(|(from, to)| end - start > to - from)
        {
            longest = current;
        }
    }
    longest
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Change {
    pub at: f64,
    pub seconds: i64,
}

pub fn upcoming_change(zone: &str, now: f64) -> Option<Change> {
    let at = system::next_transition(zone, now)?;
    let seconds = system::offset_seconds(zone, at + 1.) - system::offset_seconds(zone, at - 1.);
    (at - now <= NOTICE && seconds != 0).then_some(Change { at, seconds })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUESDAY_NOON_UTC: f64 = 1_797_940_800.;

    fn settings() -> Settings {
        Settings::default()
    }

    fn place(zone: &'static str, country: &'static str) -> Place<'static> {
        Place {
            zone,
            country: Some(country),
        }
    }

    #[test]
    fn phase_follows_local_time() {
        let settings = settings();
        for (zone, country, expected) in [
            ("Europe/London", "GB", Phase::Work),
            ("Asia/Shanghai", "CN", Phase::Awake),
            ("America/Los_Angeles", "US", Phase::Night),
        ] {
            let phase = phase(place(zone, country), &settings, TUESDAY_NOON_UTC);
            assert_eq!(phase, expected, "{zone}");
        }
    }

    #[test]
    fn weekend_depends_on_the_country() {
        let settings = settings();
        let friday = TUESDAY_NOON_UTC + 3. * DAY as f64 - 2. * HOUR;
        let sunday = friday + 2. * DAY as f64;
        let riyadh = place("Asia/Riyadh", "SA");
        let london = place("Europe/London", "GB");
        assert_eq!(phase(riyadh, &settings, friday), Phase::Awake);
        assert_eq!(phase(riyadh, &settings, sunday), Phase::Work);
        assert_eq!(phase(london, &settings, friday), Phase::Work);
        assert_eq!(phase(london, &settings, sunday), Phase::Awake);
    }

    #[test]
    fn phases_cover_the_day() {
        let day = Day::containing("Europe/London", TUESDAY_NOON_UTC);
        let phases = phases(place("Europe/London", "GB"), &settings(), day);
        let kinds: Vec<Phase> = phases.iter().map(|(_, _, phase)| *phase).collect();
        assert_eq!(
            kinds,
            [Phase::Night, Phase::Awake, Phase::Work, Phase::Awake, Phase::Night]
        );
        assert_eq!((phases[0].0, phases[4].1), (0., 1.));
        assert!((phases[2].0 - 9. / 24.).abs() < 0.001);
    }

    #[test]
    fn days_with_a_clock_change_have_their_real_length() {
        let spring = 1_805_050_800.;
        let day = Day::containing("America/New_York", spring);
        assert_eq!(day.end - day.start, 23. * HOUR);
        assert_eq!(day.instant(1.), day.end - STEP);
        assert_eq!(day.instant(0.), day.start);
    }

    #[test]
    fn shared_work_is_when_everyone_is_working() {
        let settings = settings();
        let day = Day::containing("America/New_York", TUESDAY_NOON_UTC);
        let new_york = place("America/New_York", "US");
        let (start, end) =
            shared_work(&[new_york, place("Europe/London", "GB")], &settings, day).unwrap();
        assert_eq!((start - day.start) / HOUR, 9.);
        assert_eq!((end - day.start) / HOUR, 13.);
        assert_eq!(
            shared_work(&[new_york, place("Asia/Tokyo", "JP")], &settings, day),
            None
        );
    }

    #[test]
    fn clock_change_is_announced_two_weeks_ahead() {
        let change = system::next_transition("Europe/London", TUESDAY_NOON_UTC).unwrap();
        assert_eq!(upcoming_change("Europe/London", TUESDAY_NOON_UTC), None);
        assert_eq!(
            upcoming_change("Europe/London", change - 13. * DAY as f64),
            Some(Change {
                at: change,
                seconds: 3600
            })
        );
        assert_eq!(upcoming_change("Asia/Tokyo", change), None);
    }
}
