//! Everything that can be wrong with a rescue point.
use crate::Pt;

/// Same point, but further apart than this: check the position.
pub const MAX_DISTANCE_M: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Issue {
    /// In the official list, no OSM object found.
    MissingInOsm,
    /// Code is not from Limburg, so outside the area of the Overpass query.
    NotChecked,
    /// In OSM, not in the official list.
    OnlyInOsm,
    /// Second OSM object for a code that is already matched.
    DuplicateInOsm,
    /// OSM has a different code than the official list.
    WrongCode,
    /// OSM object has no `ref`.
    MissingCode,
    /// Right digits, wrong notation (spaces, `+`, ...).
    CodeFormat,
    /// More than `MAX_DISTANCE_M` apart.
    TooFar,
    /// No `highway=emergency_access_point`.
    MissingHighwayKey,
    /// No `emergency=access_point`.
    MissingEmergencyKey,
}

impl Issue {
    pub fn name(self) -> &'static str {
        match self {
            Issue::MissingInOsm => "missing_in_osm",
            Issue::NotChecked => "not_checked",
            Issue::OnlyInOsm => "only_in_osm",
            Issue::DuplicateInOsm => "duplicate_in_osm",
            Issue::WrongCode => "wrong_code",
            Issue::MissingCode => "missing_code",
            Issue::CodeFormat => "code_format",
            Issue::TooFar => "too_far",
            Issue::MissingHighwayKey => "missing_highway_key",
            Issue::MissingEmergencyKey => "missing_emergency_key",
        }
    }
}

/// Issues of an official point without an OSM match.
pub fn unmatched_official(o: &Pt) -> Vec<Issue> {
    // Codes in Belgian Limburg start with 32-71, 32-72 or 32-73.
    let limburg = ["3271", "3272", "3273"].iter().any(|p| o.code.starts_with(p));
    vec![if limburg { Issue::MissingInOsm } else { Issue::NotChecked }]
}

/// Issues of an OSM object without an official match.
pub fn unmatched_osm(m: &Pt, official: &[Pt]) -> Vec<Issue> {
    let known = !m.code.is_empty() && official.iter().any(|o| o.code == m.code);
    let mut v = vec![if known { Issue::DuplicateInOsm } else { Issue::OnlyInOsm }];
    v.extend(keys(m));
    v
}

/// Issues of a matched pair.
pub fn matched(o: &Pt, m: &Pt, distance_m: f64) -> Vec<Issue> {
    let mut v = Vec::new();
    if m.code.is_empty() {
        v.push(Issue::MissingCode);
    } else if m.code != o.code {
        v.push(Issue::WrongCode);
    } else if m.raw != o.raw {
        v.push(Issue::CodeFormat);
    }
    if distance_m > MAX_DISTANCE_M {
        v.push(Issue::TooFar);
    }
    v.extend(keys(m));
    v
}

fn keys(m: &Pt) -> Vec<Issue> {
    let mut v = Vec::new();
    if !m.highway { v.push(Issue::MissingHighwayKey); }
    if !m.emergency { v.push(Issue::MissingEmergencyKey); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::Point;

    fn pt(raw: &str, highway: bool, emergency: bool) -> Pt {
        Pt { code: crate::digits(raw), raw: raw.into(), label: String::new(),
             pos: Point::new(5.0, 51.0), highway, emergency,
             edited: String::new(), checked: String::new() }
    }

    #[test]
    fn several_issues_at_once() {
        let o = pt("32-72-040-132", false, false);
        assert_eq!(matched(&o, &pt("32-72-440-132", true, false), 50.1),
            [Issue::WrongCode, Issue::TooFar, Issue::MissingEmergencyKey]);
        assert_eq!(matched(&o, &pt("32 72 040 132", true, true), 5.0), [Issue::CodeFormat]);
        assert_eq!(matched(&o, &pt("", true, true), 50.0), [Issue::MissingCode]);
        assert!(matched(&o, &pt("32-72-040-132", true, true), 50.0).is_empty());
    }

    #[test]
    fn unmatched_points() {
        let o = pt("32-72-040-132", false, false);
        assert_eq!(unmatched_official(&o), [Issue::MissingInOsm]);
        assert_eq!(unmatched_official(&pt("32-63-088-005", false, false)), [Issue::NotChecked]);
        assert_eq!(unmatched_osm(&pt("32-72-040-132", true, true), &[o]), [Issue::DuplicateInOsm]);
        assert_eq!(unmatched_osm(&pt("", true, true), &[]), [Issue::OnlyInOsm]);
    }
}
