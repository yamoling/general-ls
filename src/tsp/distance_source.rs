use crate::tsp::CoordType;

/// The source of distance information for a TSP instance.
///
/// - [`DistanceSource::Matrix`] – a pre-computed `n × n` distance matrix was
///   given directly in the problem file. Distances are looked up in O(1).
/// - [`DistanceSource::Coords`] – node coordinates and a metric type were
///   given. Distances are computed on the fly when requested.
#[derive(Debug, Clone)]
pub enum DistanceSource {
    /// Pre-computed `n × n` distance matrix (row-major).
    Matrix(Vec<Vec<f64>>),
    /// 2-D node coordinates together with the metric used to compute
    /// distances between them.
    Coords {
        coord_type: CoordType,
        points: Vec<[f64; 2]>,
    },
}

impl DistanceSource {
    /// Return the distance from city `i` to city `j`.
    ///
    /// For [`DistanceSource::Matrix`] this is a simple table look-up.
    /// For [`DistanceSource::Coords`] the distance is computed on the fly
    /// using the stored metric.
    #[inline]
    pub fn distance(&self, i: usize, j: usize) -> f64 {
        match self {
            DistanceSource::Matrix(m) => m[i][j],
            DistanceSource::Coords { coord_type, points } => {
                if i == j {
                    0.0
                } else {
                    coord_type.distance(points[i], points[j])
                }
            }
        }
    }

    /// Return the coordinate type, if this source is coordinate-based.
    pub fn coord_type(&self) -> Option<&CoordType> {
        match self {
            DistanceSource::Coords { coord_type, .. } => Some(coord_type),
            DistanceSource::Matrix(_) => None,
        }
    }

    /// Return the node coordinates, if this source is coordinate-based.
    pub fn points(&self) -> Option<&[[f64; 2]]> {
        match self {
            DistanceSource::Coords { points, .. } => Some(points),
            DistanceSource::Matrix(_) => None,
        }
    }
}
