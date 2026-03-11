use super::instance::TspInstance;
use crate::errors::ParseError;
use good_lp::variable::UnsolvedProblem;
use good_lp::{Expression, ProblemVariables, Variable, variable};
use std::fmt::Display;

/// A named handle to all decision variables created for a TSP instance, plus
/// the resulting [`UnsolvedProblem`] ready for constraint injection.
///
/// The variables matrix uses *flattened* indices: to access `x[i][j]` use
/// [`TspProblem::x`].
pub struct TspProblem {
    /// The TSP instance this problem was built from.
    pub instance: TspInstance,

    /// `n × n` matrix of binary edge variables.
    ///
    /// `vars[i * n + j]` holds the `good_lp` [`Variable`] for the directed
    /// edge from city `i` to city `j`.  The diagonal entries
    /// (`vars[i * n + i]`) are `None` because self-loops are never part of a
    /// valid tour.
    vars: Vec<Option<Variable>>,

    /// The `good_lp` unsolved problem (variables + objective, no constraints).
    pub unsolved: UnsolvedProblem,
}

impl TspProblem {
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, ParseError> {
        let instance = TspInstance::from_file(path)?;
        Ok(Self::from(instance))
    }

    /// Return the distance between cities `i` and `j`.
    ///
    /// Delegates to [`TspInstance::distance`]: a direct table look-up for
    /// matrix-based instances, or an on-the-fly computation for
    /// coordinate-based ones.
    #[inline]
    pub fn distance(&self, i: usize, j: usize) -> f64 {
        self.instance.distance(i, j)
    }

    /// Return the binary decision variable for the directed edge `i → j`.
    ///
    /// # Panics
    ///
    /// Panics if `i` or `j` is out of bounds, or if `i == j` (self-loops do
    /// not have a variable).
    #[inline]
    pub fn x(&self, i: usize, j: usize) -> Variable {
        assert_ne!(i, j, "self-loop x[{i}][{i}] does not exist");
        self.vars[i * self.instance.n + j].expect("variable index out of bounds")
    }

    /// Iterate over all `(i, j, Variable)` triples where `i ≠ j`.
    pub fn edge_vars(&self) -> impl Iterator<Item = (usize, usize, Variable)> + '_ {
        let n = self.instance.n;
        self.vars.iter().enumerate().filter_map(move |(idx, opt)| {
            opt.map(|var| {
                let i = idx / n;
                let j = idx % n;
                (i, j, var)
            })
        })
    }

    /// Number of cities.
    #[inline]
    pub fn n(&self) -> usize {
        self.instance.n
    }
}

impl Display for TspProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.instance)?;
        write!(f, "\nVariables: {} binary x[i][j] (i≠j)", self.n() * (self.n() - 1))
    }
}

/// Build a [`TspProblem`] from a [`TspInstance`].
///
/// This function:
/// 1. Creates one **binary** `good_lp` variable for every directed edge
///    `(i, j)` with `i ≠ j`.
/// 2. Constructs the **minimisation objective**: `Σ distance(i,j) · x[i][j]`.
/// 3. Returns an [`UnsolvedProblem`] (no constraints are added yet).
///
/// For coordinate-based instances, distances are computed on the fly during
/// objective construction rather than from a pre-materialised matrix.
///
/// # Example
///
/// ```rust,no_run
/// use generalls::tsp::{TspInstance, problem::TspProblem::from};
///
/// let inst = TspInstance::from_file("data/tsp/tsplib/berlin52.json").unwrap();
/// let tsp  = TspProblem::from(inst);
///
/// println!(
///     "Created {} binary variables for '{}'",
///     tsp.n() * (tsp.n() - 1),
///     tsp.instance.name,
/// );
/// // tsp.unsolved is ready for constraint injection and solving.
/// ```
impl From<TspInstance> for TspProblem {
    fn from(instance: TspInstance) -> Self {
        let n = instance.n;
        let mut problem = ProblemVariables::new();
        let x = (0..(n * n))
            .map(|idx| {
                let i = idx / n;
                let j = idx % n;
                if i != j { Some(problem.add(variable().binary())) } else { None }
            })
            .collect::<Vec<_>>();

        // Build objective: minimise Σ distance(i,j) · x[i][j]
        let objective: Expression = x
            .iter()
            .enumerate()
            .filter_map(|(idx, opt)| {
                opt.map(|var| {
                    let i = idx / n;
                    let j = idx % n;
                    let cost = instance.distance(i, j);
                    cost * var
                })
            })
            .sum();

        Self {
            instance,
            vars: x,
            unsolved: problem.minimise(objective),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TspProblem;
    use crate::tsp::instance::TspInstance;

    /// Tiny 4-city instance with a hand-crafted distance matrix.
    fn tiny_matrix_instance() -> TspInstance {
        TspInstance::from_json_str(
            r#"{
                "name": "tiny4",
                "best_known": 10,
                "distance_matrix": [
                    [0, 1, 2, 3],
                    [1, 0, 4, 5],
                    [2, 4, 0, 6],
                    [3, 5, 6, 0]
                ]
            }"#,
        )
        .unwrap()
    }

    /// Tiny 4-city coordinate-based instance (unit square).
    fn tiny_coords_instance() -> TspInstance {
        TspInstance::from_json_str(
            r#"{
                "name": "square4",
                "best_known": 4,
                "coords": {
                    "type": "EUC_2D",
                    "points": [
                        [0.0, 0.0],
                        [1.0, 0.0],
                        [1.0, 1.0],
                        [0.0, 1.0]
                    ]
                }
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn variable_count() {
        let tsp = TspProblem::from(tiny_matrix_instance());
        // n*(n-1) non-diagonal edges for a 4-city instance = 12.
        assert_eq!(tsp.edge_vars().count(), 4 * 3);
    }

    #[test]
    fn no_self_loop_variables() {
        let tsp = TspProblem::from(tiny_matrix_instance());
        // Every (i, j) returned by edge_vars must have i ≠ j.
        for (i, j, _var) in tsp.edge_vars() {
            assert_ne!(i, j, "self-loop variable found at ({i}, {i})");
        }
    }

    #[test]
    fn x_accessor_returns_correct_variable() {
        let tsp = TspProblem::from(tiny_matrix_instance());
        let n = tsp.n();
        // Accessing every valid (i,j) pair should not panic.
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    let _ = tsp.x(i, j);
                }
            }
        }
    }

    #[test]
    #[should_panic]
    fn x_panics_on_self_loop() {
        let tsp = TspProblem::from(tiny_matrix_instance());
        let _ = tsp.x(0, 0);
    }

    #[test]
    fn edge_vars_cover_all_directed_pairs() {
        let inst = tiny_matrix_instance();
        let n = inst.n;
        let tsp = TspProblem::from(inst);

        let mut seen = std::collections::HashSet::new();
        for (i, j, _) in tsp.edge_vars() {
            seen.insert((i, j));
        }

        for i in 0..n {
            for j in 0..n {
                if i != j {
                    assert!(seen.contains(&(i, j)), "edge ({i}, {j}) missing from edge_vars");
                }
            }
        }
    }

    #[test]
    fn distance_matrix_instance_lookup() {
        let tsp = TspProblem::from(tiny_matrix_instance());
        // Values come directly from the matrix.
        assert_eq!(tsp.distance(0, 1), 1.0);
        assert_eq!(tsp.distance(1, 0), 1.0);
        assert_eq!(tsp.distance(2, 3), 6.0);
        assert_eq!(tsp.distance(0, 0), 0.0);
    }

    #[test]
    fn build_from_coords_instance() {
        // Coordinate-based instance: no matrix is stored, distances computed on the fly.
        let tsp = TspProblem::from(tiny_coords_instance());
        assert_eq!(tsp.n(), 4);
        assert_eq!(tsp.edge_vars().count(), 4 * 3);
        // Self-distance must be zero.
        assert_eq!(tsp.distance(0, 0), 0.0);
        // Adjacent corners of the unit square are distance 1 apart.
        assert_eq!(tsp.distance(0, 1), 1.0);
        assert_eq!(tsp.distance(1, 2), 1.0);
        // Diagonal of the unit square: sqrt(2) ≈ 1.414, rounded to 1.
        assert_eq!(tsp.distance(0, 2), 1.0);
    }

    #[test]
    fn distance_method_agrees_with_instance() {
        // TspProblem::distance must be identical to TspInstance::distance.
        let inst = tiny_coords_instance();
        let n = inst.n;
        let tsp = TspProblem::from(inst);
        for i in 0..n {
            for j in 0..n {
                assert_eq!(tsp.distance(i, j), tsp.instance.distance(i, j), "mismatch at ({i}, {j})");
            }
        }
    }
}
