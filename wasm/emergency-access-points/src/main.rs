//! Compare the official rescue points with live OpenStreetMap data.
//! Prints one line per point with issues; the summary goes to stderr.
mod overpass;

use anyhow::Result;
use emergency_access_points::{compare, query, Issue};
use std::collections::BTreeMap;

fn main() -> Result<()> {
    let data = overpass::run(&query()?)?;
    let rows = compare(&data)?;

    let mut n: BTreeMap<Issue, usize> = BTreeMap::new();
    for row in rows.iter().filter(|r| !r.issues.is_empty()) {
        println!("{row}");
        for i in &row.issues { *n.entry(*i).or_default() += 1; }
    }

    eprintln!("OSM data from {}", data["osm3s"]["timestamp_osm_base"].as_str().unwrap_or("unknown"));
    eprintln!("official: {}, osm: {}", rows.iter().filter(|r| r.official.is_some()).count(),
        rows.iter().filter(|r| r.osm.is_some()).count());
    for (i, v) in &n { eprintln!("{v:>5}  {}", i.name()); }
    eprintln!("{:>5}  ok", rows.iter().filter(|r| r.issues.is_empty()).count());
    Ok(())
}
