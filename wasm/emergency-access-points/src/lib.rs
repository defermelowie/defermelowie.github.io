//! Compare the official list of rescue points with OpenStreetMap data.
//! Shared by the command-line tool (`main.rs`) and the wasm module.
mod issues;
mod qr;

use anyhow::{bail, ensure, Context, Result};
use geo::{Distance, Haversine, Point};
use serde_json::{json, Value};
use std::fmt;
use wasm_bindgen::prelude::*;

pub use issues::Issue;

const QUERY: &str = include_str!("limburg.overpassql");
const OFFICIAL: &str = include_str!("../data/Reddingspunten_EPSG_4326.geojson");
/// Without a matching code, pair points up to this distance.
const NEAR_M: f64 = 75.0;

#[derive(Clone)]
pub struct Pt {
    code: String, // digits only
    raw: String,
    label: String,
    pos: Point<f64>,
    highway: bool,   // highway=emergency_access_point
    emergency: bool, // emergency=access_point
    edited: String,  // last edit in OSM, any kind
    checked: String, // latest survey date in the OSM tags
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

fn official() -> Result<Vec<Pt>> {
    let v: Value = serde_json::from_str(OFFICIAL)?;
    v["features"].as_array().context("no features")?.iter().map(|f| {
        let p = &f["properties"];
        let s = |k: &str| p[k].as_str().unwrap_or("").trim().to_string();
        let pos = Point::new(s("Long").parse()?, s("Lat").parse()?);
        let raw = s("Name");
        Ok(Pt { code: digits(&raw), raw, label: format!("{} ({})", s("Beschrijving"), s("gemeente")), pos,
            highway: false, emergency: false,
            edited: String::new(), checked: String::new() })
    }).collect()
}

fn osm(v: &Value) -> Result<Vec<Pt>> {
    v["elements"].as_array().context("no elements")?.iter().map(|e| {
        // ways and relations carry their position under "center"
        let c = if e["lat"].is_number() { e } else { &e["center"] };
        let pos = Point::new(c["lon"].as_f64().context("lon")?, c["lat"].as_f64().context("lat")?);
        let raw = e["tags"]["ref"].as_str().unwrap_or("").to_string();
        let label = format!("{}/{}", e["type"].as_str().unwrap_or("node"), e["id"]);
        let tag = |k: &str| e["tags"][k].as_str().unwrap_or("");
        let checked = tag("check_date").max(tag("survey:date")).to_string();
        let edited = e["timestamp"].as_str().unwrap_or("").to_string();
        Ok(Pt { code: digits(&raw), raw, label, pos, edited, checked,
            highway: e["tags"]["highway"] == "emergency_access_point",
            emergency: e["tags"]["emergency"] == "access_point" })
    }).collect()
}

/// Take pairs closest-first, using every point at most once.
fn pair(off: &[Pt], osm: &[Pt], a: &mut [Option<(usize, f64)>], used: &mut [bool],
        ok: impl Fn(&Pt, &Pt, f64) -> bool) {
    let mut c = Vec::new();
    for (i, o) in off.iter().enumerate().filter(|(i, _)| a[*i].is_none()) {
        for (j, m) in osm.iter().enumerate().filter(|(j, _)| !used[*j]) {
            let d = Haversine.distance(o.pos, m.pos);
            if ok(o, m, d) { c.push((d, i, j)); }
        }
    }
    c.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (d, i, j) in c {
        if a[i].is_none() && !used[j] { a[i] = Some((j, d)); used[j] = true; }
    }
}

/// One point: official, in OSM, or a matched pair of both.
pub struct Row {
    pub issues: Vec<Issue>,
    pub official: Option<Pt>,
    pub osm: Option<Pt>,
    pub distance_m: Option<f64>,
}

impl Row {
    fn issue_names(&self) -> Vec<&'static str> {
        self.issues.iter().map(|i| i.name()).collect()
    }

    fn osm_url(&self) -> Option<String> {
        self.osm.as_ref().map(|m| format!("https://www.openstreetmap.org/{}", m.label))
    }

    fn to_json(&self) -> Value {
        let (o, m) = (self.official.as_ref(), self.osm.as_ref());
        json!({
            "issues": self.issue_names(),
            "official_ref": o.map(|o| &o.raw),
            "osm_ref": m.map(|m| &m.raw),
            "distance_m": self.distance_m,
            "description": o.map(|o| &o.label),
            "official_lat": o.map(|o| o.pos.y()),
            "official_lon": o.map(|o| o.pos.x()),
            "osm_lat": m.map(|m| m.pos.y()),
            "osm_lon": m.map(|m| m.pos.x()),
            "osm_url": self.osm_url(),
            "osm_last_edit": m.map(|m| &m.edited),
            "osm_check_date": m.map(|m| &m.checked),
        })
    }
}

/// One line: code, issues, then whatever is known about the point.
impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (o, m) = (self.official.as_ref(), self.osm.as_ref());
        let code = o.or(m).map_or("", |p| &p.raw);
        let names = self.issue_names().join(";");
        write!(f, "{}  {}", if code.is_empty() { "(no code)" } else { code },
            if names.is_empty() { "ok" } else { &names })?;
        if let (Some(o), Some(m)) = (o, m) {
            if !m.raw.is_empty() && m.raw != o.raw { write!(f, "  osm: {}", m.raw)?; }
        }
        if let Some(d) = self.distance_m { write!(f, "  {d:.1} m")?; }
        if let Some(o) = o {
            write!(f, "  {}", o.label)?;
            if m.is_none() { write!(f, "  {},{}", o.pos.y(), o.pos.x())?; }
        }
        if let Some(url) = self.osm_url() { write!(f, "  {url}")?; }
        Ok(())
    }
}

/// Remove `{{style: ... }}`, which only overpass-turbo understands.
fn strip_style(query: &str) -> Result<String> {
    let mut q = query.to_string();
    while let Some(start) = q.find("{{style:") {
        let len = q[start..].find("}}").context("unclosed {{style: block")?;
        q.replace_range(start..start + len + 2, "");
    }
    ensure!(!q.contains("{{"), "query still has an overpass-turbo {{{{...}}}} shortcut");
    Ok(q.trim().to_string())
}

/// The Overpass query that `compare` expects the result of.
pub fn query() -> Result<String> {
    strip_style(QUERY)
}

/// Overpass reports timeouts as HTTP 200 plus a "remark", with partial data.
fn check(v: &Value) -> Result<()> {
    if let Some(r) = v["remark"].as_str() {
        bail!("Overpass result is incomplete: {r}");
    }
    let n = v["elements"].as_array().context("no elements in Overpass result")?.len();
    ensure!(n > 0, "Overpass returned no features");
    Ok(())
}

/// Compare the official list with an Overpass result.
pub fn compare(data: &Value) -> Result<Vec<Row>> {
    check(data)?;
    let off = official()?;
    let osm = osm(data)?;

    let mut a = vec![None; off.len()];
    let mut used = vec![false; osm.len()];
    pair(&off, &osm, &mut a, &mut used, |o, m, _| !o.code.is_empty() && o.code == m.code);
    pair(&off, &osm, &mut a, &mut used, |_, _, d| d <= NEAR_M);

    let mut rows = Vec::new();
    for (o, m) in off.iter().zip(&a) {
        let (issues, m, distance_m) = match m {
            Some((j, d)) => (issues::matched(o, &osm[*j], *d), Some(osm[*j].clone()), Some(*d)),
            None => (issues::unmatched_official(o), None, None),
        };
        rows.push(Row { issues, official: Some(o.clone()), osm: m, distance_m });
    }
    for (m, _) in osm.iter().zip(&used).filter(|(_, u)| !**u) {
        rows.push(Row { issues: issues::unmatched_osm(m, &off), official: None,
            osm: Some(m.clone()), distance_m: None });
    }
    Ok(rows)
}

fn compare_text(overpass_json: &str) -> Result<String> {
    let rows = compare(&serde_json::from_str(overpass_json)?)?;
    Ok(Value::from(rows.iter().map(Row::to_json).collect::<Vec<_>>()).to_string())
}

/// For JavaScript: the query to send to Overpass.
#[wasm_bindgen(js_name = query)]
pub fn query_js() -> Result<String, JsError> {
    query().map_err(|e| JsError::new(&format!("{e:#}")))
}

/// For JavaScript: takes the Overpass response text, returns a JSON array of rows.
#[wasm_bindgen(js_name = compare)]
pub fn compare_js(overpass_json: &str) -> Result<String, JsError> {
    compare_text(overpass_json).map_err(|e| JsError::new(&format!("{e:#}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_query_is_valid() {
        assert!(query().unwrap().ends_with("out center meta;"));
    }

    #[test]
    fn style_is_removed() {
        let q = "node(1);out;\n{{style: node { color: red; } }}";
        assert_eq!(strip_style(q).unwrap(), "node(1);out;");
    }

    #[test]
    fn other_shortcuts_are_rejected() {
        assert!(strip_style("node({{bbox}});out;").is_err());
    }

    #[test]
    fn partial_and_empty_results_are_rejected() {
        assert!(check(&json!({"remark": "timed out", "elements": [1]})).is_err());
        assert!(check(&json!({"elements": []})).is_err());
        assert!(check(&json!({"elements": [1]})).is_ok());
    }

    #[test]
    fn first_official_point_matches() {
        let text = json!({"elements": [{"type": "node", "id": 1,
            "lat": 50.7232928227, "lon": 5.8641084121,
            "tags": {"ref": "32-73-109-001", "highway": "emergency_access_point"}}]}).to_string();
        let rows = compare(&serde_json::from_str(&text).unwrap()).unwrap();
        assert_eq!(rows[0].to_string(), "32-73-109-001  missing_emergency_key  0.0 m  \
            Veurs bos/Hagelstein (Voeren)  https://www.openstreetmap.org/node/1");
        let out: Value = serde_json::from_str(&compare_text(&text).unwrap()).unwrap();
        assert_eq!(out[0]["issues"], json!(["missing_emergency_key"]));
        assert_eq!(out.as_array().unwrap().len(), rows.len());
    }
}
