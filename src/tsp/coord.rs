//! TSP instance parser for the JSON files in the TSPLIB collection.
//!
//! Each JSON file describes a Travelling Salesman Problem instance and can
//! carry either:
//!   * a `coords` object with a `type` tag and a `points` array, **or**
//!   * a pre-computed `distance_matrix` (square, row-major), **or**
//!   * **both** (in which case the pre-computed matrix takes precedence).
//!
//! Supported coordinate metric types:
//!
//! | Tag       | Description                             |
//! |-----------|-----------------------------------------|
//! | `EUC_2D`  | Euclidean distance, rounded to nearest  |
//! | `CEIL_2D` | Euclidean distance, rounded up          |
//! | `ATT`     | Pseudo-Euclidean "ATT" distance         |
//! | `GEO`     | Geographical (great-circle) distance    |

use std::f64::consts::PI;

use serde::{Deserialize, Deserializer};

// ─────────────────────────────────────────────────────────────────────────────
// JSON schema types
// ─────────────────────────────────────────────────────────────────────────────

/// Coordinate metric type as found in the JSON `coords.type` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordType {
    Euc2D,
    Ceil2D,
    Att,
    Geo,
}

impl<'de> Deserialize<'de> for CoordType {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let s = String::deserialize(de)?;
        match s.to_uppercase().as_str() {
            "EUC_2D" => Ok(CoordType::Euc2D),
            "CEIL_2D" => Ok(CoordType::Ceil2D),
            "ATT" => Ok(CoordType::Att),
            "GEO" => Ok(CoordType::Geo),
            other => Err(serde::de::Error::unknown_variant(
                other,
                &["EUC_2D", "CEIL_2D", "ATT", "GEO"],
            )),
        }
    }
}

/// The `coords` sub-object inside a JSON instance file.
#[derive(Debug, Clone, Deserialize)]
pub struct CoordsSection {
    #[serde(rename = "type")]
    pub coord_type: CoordType,
    /// Each entry is `[x, y]`.
    pub points: Vec<[f64; 2]>,
}

impl CoordType {
    #[inline]
    pub fn distance(&self, p1: [f64; 2], p2: [f64; 2]) -> f64 {
        self.distance_function()(p1, p2)
    }

    pub fn distance_function(&self) -> impl Fn([f64; 2], [f64; 2]) -> f64 + '_ {
        match self {
            CoordType::Euc2D => dist_euc2d,
            CoordType::Ceil2D => dist_ceil2d,
            CoordType::Att => dist_att,
            CoordType::Geo => dist_geo,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Distance computation
// ─────────────────────────────────────────────────────────────────────────────

/// Compute the EUC_2D distance between two points (nint).
#[inline]
fn dist_euc2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt().round() as f64
}

/// Compute the CEIL_2D distance between two points (ceiling).
#[inline]
fn dist_ceil2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt().ceil() as f64
}

/// Compute the pseudo-Euclidean ATT distance.
///
/// Formula from the TSPLIB 95 documentation:
/// ```text
/// rij = sqrt( (xd² + yd²) / 10 )
/// tij = nint(rij)
/// if tij < rij { dij = tij + 1 } else { dij = tij }
/// ```
#[inline]
fn dist_att(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let rij = ((dx * dx + dy * dy) / 10.0).sqrt();
    let tij = rij.round() as f64;
    if tij < rij { tij + 1f64 } else { tij }
}

/// Convert a GEO coordinate value encoded as `DDD.MM` into radians.
///
/// TSPLIB 95 encodes latitude/longitude as decimal where the integer part is
/// degrees and the fractional part is minutes (e.g. `38.24` means 38° 24′).
#[inline]
fn geo_coord_to_radians(x: f64) -> f64 {
    let deg = x.trunc();
    let min = x - deg;
    PI * (deg + 5.0 * min / 3.0) / 180.0
}

/// Earth radius used in the TSPLIB 95 GEO distance formula (km).
const GEO_EARTH_RADIUS: f64 = 6378.388;

/// Compute the GEO (great-circle) distance between two lat/lon points.
///
/// Points are encoded as `[latitude, longitude]` in `DDD.MM` format.
#[inline]
fn dist_geo(a: [f64; 2], b: [f64; 2]) -> f64 {
    let lat_a = geo_coord_to_radians(a[0]);
    let lon_a = geo_coord_to_radians(a[1]);
    let lat_b = geo_coord_to_radians(b[0]);
    let lon_b = geo_coord_to_radians(b[1]);

    let q1 = (lon_a - lon_b).cos();
    let q2 = (lat_a - lat_b).cos();
    let q3 = (lat_a + lat_b).cos();

    let d = GEO_EARTH_RADIUS * ((0.5 * (1.0 + q1) * q2 - 0.5 * (1.0 - q1) * q3).acos()) + 1.0;
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geo_distance_ulysses16_sanity() {
        // Point 0: lat=38.24, lon=20.42  →  degrees 38, minutes 24
        let a = [38.24_f64, 20.42_f64];
        let b = [39.57_f64, 26.15_f64];
        let d = dist_geo(a, b);
        // Rough sanity check: should be a few hundred km.
        assert!(
            d > 100.0 && d < 1000.0,
            "GEO distance out of expected range: {}",
            d
        );
    }

    #[test]
    fn att_distance_sanity() {
        let a = [6734.0_f64, 1453.0_f64];
        let b = [2233.0_f64, 10.0_f64];
        let d = dist_att(a, b);
        assert!(d > 1000.0, "ATT distance unexpectedly small: {}", d);
    }

    #[test]
    fn ceil2d_is_at_least_euc2d() {
        let a = [1.0_f64, 0.0_f64];
        let b = [0.0_f64, 0.0_f64];
        assert!(dist_ceil2d(a, b) >= dist_euc2d(a, b));
    }
}
