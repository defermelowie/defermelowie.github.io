# emergency-access-points

Compares an official list of rescue points in Belgian Limburg with OpenStreetMap.

## Run

    cargo run --release

This prints one line per point with issues. The summary goes to stderr, so the output can be piped.
The official list is embedded in the binary: rebuild after changing the file in `data/`.

Each run sends one request to the public Overpass server. Set `OVERPASS_URL` to use another one.
Run the tests with `cargo test`.

## WebAssembly

`cargo xtask wasm`, from the root of the repository, builds the library as a wasm module.
It exports `query()`, the query to send to Overpass, and `compare(overpassJson)`, which takes the text of an Overpass response and returns
a JSON array with every point, including those without issues. The page has to send the Overpass request itself.
It also exports `qr(text)`, which draws the QR code of a sign as an SVG path.

## How points are matched

1. Same code, comparing digits only, closest pair first.
2. Whatever is left: closest pair within 75 m (`NEAR_M` in `src/lib.rs`).

## Issues

A point can have several, separated by `;`. Points without any count as `ok`.

| Issue | Meaning |
|---|---|
| `missing_in_osm` | in the official list, not found in OSM |
| `not_checked` | code is not from Limburg, so outside the area of the query |
| `only_in_osm` | in OSM, not in the official list |
| `duplicate_in_osm` | second OSM object for a code that is already matched |
| `wrong_code` | OSM code differs from the official one |
| `missing_code` | OSM object has no `ref` |
| `code_format` | right digits, wrong notation |
| `too_far` | more than 50 m apart (`MAX_DISTANCE_M` in `src/issues.rs`) |
| `missing_highway_key` | no `highway=emergency_access_point` |
| `missing_emergency_key` | no `emergency=access_point` |

In the JSON, `osm_last_edit` is the last edit of any kind, so it does not prove that the position was checked.
`osm_check_date` is the latest `check_date` or `survey:date` in OSM.

## Files

- `src/lib.rs`: reads both datasets, matches points; also the wasm export
- `src/main.rs`: the command-line tool
- `src/issues.rs`: the checks
- `src/qr.rs`: QR codes for the drawings of the signs
- `src/overpass.rs`: Overpass API client
- `src/limburg.overpassql`: the query; also works in overpass-turbo

The official list in `data/` comes from <https://crisis-limburg.be/reddingspunten/>.

OSM data is © OpenStreetMap contributors, available under the ODbL.
