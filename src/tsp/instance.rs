use crate::{
    errors::ParseError,
    tsp::{
        coord::{CoordType, CoordsSection},
        distance_source::DistanceSource,
    },
};
use serde::Deserialize;
use std::{fmt::Display, path::Path};

/// A fully-resolved TSP instance, ready to be handed to the LP builder.
///
/// The distance information is stored as a [`DistanceSource`], which is either
/// a pre-computed matrix (for instances defined with `distance_matrix`) or a
/// set of coordinates with a metric type (for instances defined with `coords`).
/// Use [`TspInstance::distance`] to obtain the distance between two cities
/// regardless of which source is active.
#[derive(Debug, Clone)]
pub struct TspInstance {
    /// Problem name (e.g. `"berlin52"`).
    pub name: String,
    /// Human-readable comment from the original TSPLIB file.
    pub comment: Option<String>,
    /// Best-known optimal tour length.
    pub best_known: u64,
    /// Number of cities.
    pub n: usize,
    /// Source of distance information – either a pre-computed matrix or
    /// coordinates with a metric type.
    pub distance_source: DistanceSource,
}

impl TspInstance {
    /// Parse a TSPLIB JSON file from the given path and build a
    /// [`TspInstance`].
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be opened, is not valid JSON, or
    /// the data is logically inconsistent (e.g. neither `coords` nor
    /// `distance_matrix` present, or matrix is not square).
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ParseError> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .map_err(|e| ParseError::Io(path.display().to_string(), e))?;
        Self::from_json_str(&content)
    }

    /// Parse a TSPLIB JSON string and build a [`TspInstance`].
    pub fn from_json_str(json: &str) -> Result<Self, ParseError> {
        let raw: TspJson =
            serde_json::from_str(json).map_err(|e| ParseError::Json(e.to_string()))?;
        Self::from_raw(raw)
    }

    /// Resolve a [`TspJson`] into a [`TspInstance`].
    ///
    /// Priority: if both `distance_matrix` and `coords` are present the
    /// pre-computed matrix is used (it is assumed to be authoritative). The
    /// coordinates are discarded in that case to avoid ambiguity.
    fn from_raw(raw: TspJson) -> Result<Self, ParseError> {
        let (distance_source, n) = match (raw.coords, raw.distance_matrix) {
            // Pre-computed matrix takes precedence when both are given.
            (_, Some(matrix)) => {
                validate_matrix(&matrix)?;
                let n = matrix.len();
                (DistanceSource::Matrix(matrix), n)
            }
            // Only coordinates given – store them directly, no matrix built.
            (Some(coords_section), None) => {
                if coords_section.points.is_empty() {
                    return Err(ParseError::Inconsistent(
                        "coords.points is empty".to_string(),
                    ));
                }
                let n = coords_section.points.len();
                (
                    DistanceSource::Coords {
                        coord_type: coords_section.coord_type,
                        points: coords_section.points,
                    },
                    n,
                )
            }
            (None, None) => {
                return Err(ParseError::Inconsistent(
                    "instance has neither coords nor distance_matrix".to_string(),
                ));
            }
        };

        Ok(TspInstance {
            name: raw.name,
            comment: raw.comment,
            best_known: raw.best_known,
            n,
            distance_source,
        })
    }

    /// Return the distance from city `i` to city `j`.
    ///
    /// Delegates to [`DistanceSource::distance`]: a table look-up for
    /// matrix-based instances, or an on-the-fly computation for
    /// coordinate-based ones.
    #[inline]
    pub fn distance(&self, i: usize, j: usize) -> f64 {
        self.distance_source.distance(i, j)
    }

    /// Return the coordinate type used by this instance, if any.
    ///
    /// Returns `None` for pure-matrix instances.
    #[inline]
    pub fn coord_type(&self) -> Option<&CoordType> {
        self.distance_source.coord_type()
    }

    /// Return the node coordinates for this instance, if any.
    ///
    /// Returns `None` for pure-matrix instances.
    #[inline]
    pub fn coords(&self) -> Option<&[[f64; 2]]> {
        self.distance_source.points()
    }

    /// Iterate over all valid *directed* edges `(i, j)` where `i != j`.
    pub fn edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.n).flat_map(move |i| (0..self.n).filter(move |&j| j != i).map(move |j| (i, j)))
    }
}

impl Display for TspInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.name)?;
        if let Some(comment) = &self.comment {
            writeln!(f, "  comment   : {comment}")?;
        }
        writeln!(f, "  cities (n): {}", self.n)?;
        writeln!(f, "  best known: {}", self.best_known)?;
        match &self.distance_source {
            DistanceSource::Matrix(_) => {
                writeln!(f, "  source    : pre-computed distance matrix")?;
            }
            DistanceSource::Coords { coord_type, .. } => {
                writeln!(f, "  source    : coordinates ({coord_type:?})")?;
            }
        }
        Ok(())
    }
}

/// Validate that a distance matrix is non-empty and square.
fn validate_matrix(matrix: &[Vec<f64>]) -> Result<(), ParseError> {
    let n = matrix.len();
    if n == 0 {
        return Err(ParseError::Inconsistent(
            "distance_matrix is empty".to_string(),
        ));
    }
    for (i, row) in matrix.iter().enumerate() {
        if row.len() != n {
            return Err(ParseError::Inconsistent(format!(
                "distance_matrix row {} has {} columns, expected {}",
                i,
                row.len(),
                n
            )));
        }
    }
    Ok(())
}

/// Raw deserialization of a TSPLIB JSON file.
///
/// This is an internal type. Callers should use [`TspInstance`] directly.
#[derive(Debug, Deserialize)]
struct TspJson {
    name: String,
    #[serde(default)]
    comment: Option<String>,
    best_known: u64,
    #[serde(default)]
    coords: Option<CoordsSection>,
    /// Pre-computed distance matrix (row-major, integer values).
    #[serde(default)]
    distance_matrix: Option<Vec<Vec<f64>>>,
}

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;
