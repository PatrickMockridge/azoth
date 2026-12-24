//! Small dense linear algebra for the closure audit.
//!
//! The matrices are the scaled Jacobians of a declaration, normally a handful of rows and
//! columns. One-sided Jacobi gives the singular values and right singular vectors without a
//! normal-equations square, which is what makes a rank decision after scaling trustworthy
//! enough to refuse a calculation on.

/// Singular values in descending order and the matching right singular vectors.
#[derive(Debug, Clone)]
pub(crate) struct RightSvd {
    pub(crate) singular_values: Vec<f64>,
    pub(crate) right_vectors: Vec<Vec<f64>>,
}

const MAX_SWEEPS: usize = 60;
const JACOBI_TOLERANCE: f64 = 1.0e-15;

/// The singular values and right singular vectors of a non-empty matrix.
pub(crate) fn svd_right(matrix: &[Vec<f64>]) -> RightSvd {
    let rows = matrix.len();
    let cols = matrix.first().map_or(0, Vec::len);
    let mut work = matrix.to_vec();
    let mut right = vec![vec![0.0; cols]; cols];
    for (index, row) in right.iter_mut().enumerate() {
        row[index] = 1.0;
    }

    for _sweep in 0..MAX_SWEEPS {
        let mut rotated = false;
        for p in 0..cols {
            for q in (p + 1)..cols {
                let mut alpha = 0.0;
                let mut beta = 0.0;
                let mut gamma = 0.0;
                for row in &work {
                    alpha += row[p] * row[p];
                    beta += row[q] * row[q];
                    gamma += row[p] * row[q];
                }
                let scale = (alpha * beta).sqrt();
                if scale == 0.0 || gamma.abs() <= JACOBI_TOLERANCE * scale {
                    continue;
                }
                let tau = (beta - alpha) / (2.0 * gamma);
                let root = (1.0 + tau * tau).sqrt();
                let t_value = if tau >= 0.0 {
                    1.0 / (tau + root)
                } else {
                    -1.0 / (-tau + root)
                };
                let cosine = 1.0 / (1.0 + t_value * t_value).sqrt();
                let sine = cosine * t_value;
                for row in &mut work {
                    let held = row[p];
                    let turned = row[q];
                    row[p] = cosine * held - sine * turned;
                    row[q] = sine * held + cosine * turned;
                }
                for row in &mut right {
                    let held = row[p];
                    let turned = row[q];
                    row[p] = cosine * held - sine * turned;
                    row[q] = sine * held + cosine * turned;
                }
                rotated = true;
            }
        }
        if !rotated {
            break;
        }
    }

    let mut pairs: Vec<(f64, Vec<f64>)> = (0..cols)
        .map(|column| {
            let sigma = (0..rows)
                .map(|row| work[row][column] * work[row][column])
                .sum::<f64>()
                .sqrt();
            let vector = (0..cols).map(|row| right[row][column]).collect();
            (sigma, vector)
        })
        .collect();
    pairs.sort_by(|left, right| {
        right
            .0
            .partial_cmp(&left.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let singular_values = pairs.iter().map(|(sigma, _)| *sigma).collect();
    let right_vectors = pairs.into_iter().map(|(_, vector)| vector).collect();
    RightSvd {
        singular_values,
        right_vectors,
    }
}

/// The rank under a relative singular-value threshold.
pub(crate) fn rank_from(singular_values: &[f64], relative_tolerance: f64) -> usize {
    let largest = singular_values.first().copied().unwrap_or(0.0);
    let threshold = largest * relative_tolerance;
    singular_values
        .iter()
        .filter(|sigma| **sigma > threshold)
        .count()
}

/// The right null space: right singular vectors whose singular value is at or below the
/// threshold. A zero matrix returns every coordinate vector.
pub(crate) fn nullspace(
    singular_values: &[f64],
    right_vectors: &[Vec<f64>],
    relative_tolerance: f64,
) -> Vec<Vec<f64>> {
    let largest = singular_values.first().copied().unwrap_or(0.0);
    let threshold = largest * relative_tolerance;
    singular_values
        .iter()
        .zip(right_vectors)
        .filter(|(sigma, _)| **sigma <= threshold)
        .map(|(_, vector)| vector.clone())
        .collect()
}

/// Solve a square linear system by Gaussian elimination with partial pivoting.
///
/// Returns `None` for a singular or nearly singular matrix; the solver treats that as a
/// failed Newton step and raises its damping rather than inventing a direction.
pub(crate) fn solve_linear(matrix: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let size = rhs.len();
    if matrix.len() != size || matrix.iter().any(|row| row.len() != size) {
        return None;
    }
    let mut a = matrix.to_vec();
    let mut b = rhs.to_vec();
    for column in 0..size {
        let pivot = (column..size).max_by(|left, right| {
            a[*left][column]
                .abs()
                .partial_cmp(&a[*right][column].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if a[pivot][column].abs() <= f64::MIN_POSITIVE {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let pivot_row = a[column].clone();
        let pivot_value = b[column];
        for row in (column + 1)..size {
            let factor = a[row][column] / pivot_row[column];
            if factor == 0.0 {
                continue;
            }
            for (entry, value) in a[row].iter_mut().enumerate().skip(column) {
                *value -= factor * pivot_row[entry];
            }
            b[row] -= factor * pivot_value;
        }
    }
    let mut solution = vec![0.0; size];
    for row in (0..size).rev() {
        let mut total = b[row];
        for (column, value) in solution.iter().enumerate().skip(row + 1) {
            total -= a[row][column] * value;
        }
        if a[row][row].abs() <= f64::MIN_POSITIVE {
            return None;
        }
        solution[row] = total / a[row][row];
    }
    solution
        .iter()
        .all(|value| value.is_finite())
        .then_some(solution)
}

/// The left null space of a matrix, as the right null space of its transpose.
pub(crate) fn left_nullspace(matrix: &[Vec<f64>], relative_tolerance: f64) -> Vec<Vec<f64>> {
    let rows = matrix.len();
    let cols = matrix.first().map_or(0, Vec::len);
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let mut transpose = vec![vec![0.0; rows]; cols];
    for (row, values) in matrix.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            transpose[column][row] = *value;
        }
    }
    let decomposition = svd_right(&transpose);
    nullspace(
        &decomposition.singular_values,
        &decomposition.right_vectors,
        relative_tolerance,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() <= 1.0e-9
    }

    #[test]
    fn one_by_two_has_a_right_null_vector() {
        let decomposition = svd_right(&[vec![1.0, 1.0]]);
        assert_eq!(rank_from(&decomposition.singular_values, 1.0e-10), 1);
        let basis = nullspace(
            &decomposition.singular_values,
            &decomposition.right_vectors,
            1.0e-10,
        );
        assert_eq!(basis.len(), 1);
        let vector = &basis[0];
        assert!(close(vector[0], -vector[1]) || close(vector[0], vector[1]));
        assert!(close(vector[0] * vector[0] + vector[1] * vector[1], 1.0));
    }

    #[test]
    fn duplicate_rows_have_a_left_null_vector() {
        let matrix = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![1.0, 1.0, 0.0],
        ];
        let left = left_nullspace(&matrix, 1.0e-10);
        assert_eq!(left.len(), 1);
        let vector = &left[0];
        for column in 0..3 {
            let product: f64 = matrix
                .iter()
                .zip(vector)
                .map(|(row, coefficient)| row[column] * coefficient)
                .sum();
            assert!(product.abs() < 1.0e-9, "column product {product}");
        }
    }
}
