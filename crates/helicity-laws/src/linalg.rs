//! Dense linear algebra for the electronic-structure solvers, sized at run time.
//!
//! Square matrices are row-major [`Square`] values. The symmetric eigen-solver is the textbook pair of
//! Householder tridiagonalisation and implicit-shift QL iteration (as in EISPACK/JAMA), with eigenvalues
//! returned in ascending order.

use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::{fabs, sqrt};

/// A dense square matrix, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Square {
    /// Order.
    pub n: usize,
    /// `n·n` elements, `a[i·n + j]`.
    pub a: Vec<f64>,
}

impl Square {
    /// The zero matrix of order `n`.
    pub fn zeros(n: usize) -> Self {
        Self {
            n,
            a: vec![0.0; n * n],
        }
    }

    /// The identity of order `n`.
    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n);
        for i in 0..n {
            m.a[i * n + i] = 1.0;
        }
        m
    }

    /// Element `(i, j)`.
    #[inline]
    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.a[i * self.n + j]
    }

    /// Overwrite element `(i, j)`.
    #[inline]
    pub fn set(&mut self, i: usize, j: usize, v: f64) {
        self.a[i * self.n + j] = v;
    }
}

/// Eigenvalues (ascending) and eigenvectors (columns of the returned matrix) of a symmetric matrix.
///
/// Only symmetry of the input is assumed; the lower and upper triangles must agree.
pub fn symmetric_eigen(m: &Square) -> (Vec<f64>, Square) {
    let n = m.n;
    let mut v = m.clone();
    let mut d = vec![0.0; n];
    let mut e = vec![0.0; n];
    if n == 0 {
        return (d, v);
    }
    tridiagonalise(&mut v, &mut d, &mut e);
    ql(&mut v, &mut d, &mut e);
    (d, v)
}

/// Householder reduction to tridiagonal form; `v` receives the accumulated orthogonal transformation.
fn tridiagonalise(v: &mut Square, d: &mut [f64], e: &mut [f64]) {
    let n = v.n;
    for (j, slot) in d.iter_mut().enumerate() {
        *slot = v.get(n - 1, j);
    }
    for i in (1..n).rev() {
        let scale: f64 = d[..i].iter().map(|x| fabs(*x)).sum();
        let mut h = 0.0;
        if scale == 0.0 {
            e[i] = d[i - 1];
            for (j, slot) in d[..i].iter_mut().enumerate() {
                *slot = v.get(i - 1, j);
                v.set(i, j, 0.0);
                v.set(j, i, 0.0);
            }
        } else {
            for x in d[..i].iter_mut() {
                *x /= scale;
                h += *x * *x;
            }
            let mut f = d[i - 1];
            let mut g = if f > 0.0 { -sqrt(h) } else { sqrt(h) };
            e[i] = scale * g;
            h -= f * g;
            d[i - 1] = f - g;
            for x in e[..i].iter_mut() {
                *x = 0.0;
            }
            for j in 0..i {
                f = d[j];
                v.set(j, i, f);
                g = e[j] + v.get(j, j) * f;
                for k in j + 1..i {
                    g += v.get(k, j) * d[k];
                    e[k] += v.get(k, j) * f;
                }
                e[j] = g;
            }
            f = 0.0;
            for j in 0..i {
                e[j] /= h;
                f += e[j] * d[j];
            }
            let hh = f / (h + h);
            for j in 0..i {
                e[j] -= hh * d[j];
            }
            for j in 0..i {
                f = d[j];
                g = e[j];
                for k in j..i {
                    let x = v.get(k, j) - (f * e[k] + g * d[k]);
                    v.set(k, j, x);
                }
                d[j] = v.get(i - 1, j);
                v.set(i, j, 0.0);
            }
        }
        d[i] = h;
    }
    for i in 0..n - 1 {
        v.set(n - 1, i, v.get(i, i));
        v.set(i, i, 1.0);
        let h = d[i + 1];
        if h != 0.0 {
            for (k, slot) in d[..=i].iter_mut().enumerate() {
                *slot = v.get(k, i + 1) / h;
            }
            for j in 0..=i {
                let mut g = 0.0;
                for k in 0..=i {
                    g += v.get(k, i + 1) * v.get(k, j);
                }
                for (k, &dk) in d[..=i].iter().enumerate() {
                    let x = v.get(k, j) - g * dk;
                    v.set(k, j, x);
                }
            }
        }
        for k in 0..=i {
            v.set(k, i + 1, 0.0);
        }
    }
    for (j, slot) in d.iter_mut().enumerate() {
        *slot = v.get(n - 1, j);
        v.set(n - 1, j, 0.0);
    }
    v.set(n - 1, n - 1, 1.0);
    e[0] = 0.0;
}

fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (fabs(a), fabs(b));
    let (big, small) = if a > b { (a, b) } else { (b, a) };
    if big == 0.0 {
        return 0.0;
    }
    let r = small / big;
    big * sqrt(1.0 + r * r)
}

/// Implicit-shift QL iteration on a tridiagonal matrix, then an ascending sort.
fn ql(v: &mut Square, d: &mut [f64], e: &mut [f64]) {
    let n = v.n;
    for i in 1..n {
        e[i - 1] = e[i];
    }
    e[n - 1] = 0.0;
    let mut f = 0.0;
    let mut tst1 = 0.0f64;
    let eps = f64::EPSILON;
    for l in 0..n {
        let scale = fabs(d[l]) + fabs(e[l]);
        if scale > tst1 {
            tst1 = scale;
        }
        let mut m = l;
        while m < n - 1 && fabs(e[m]) > eps * tst1 {
            m += 1;
        }
        if m > l {
            // The bound only guards against a non-finite input; QL converges cubically.
            for _ in 0..60 {
                let mut g = d[l];
                let mut p = (d[l + 1] - g) / (2.0 * e[l]);
                let mut r = hypot(p, 1.0);
                if p < 0.0 {
                    r = -r;
                }
                d[l] = e[l] / (p + r);
                d[l + 1] = e[l] * (p + r);
                let dl1 = d[l + 1];
                let mut h = g - d[l];
                for x in d[l + 2..n].iter_mut() {
                    *x -= h;
                }
                f += h;
                p = d[m];
                let (mut c, mut c2, mut c3) = (1.0, 1.0, 1.0);
                let el1 = e[l + 1];
                let (mut s, mut s2) = (0.0, 0.0);
                for i in (l..m).rev() {
                    c3 = c2;
                    c2 = c;
                    s2 = s;
                    g = c * e[i];
                    h = c * p;
                    r = hypot(p, e[i]);
                    e[i + 1] = s * r;
                    s = e[i] / r;
                    c = p / r;
                    p = c * d[i] - s * g;
                    d[i + 1] = h + s * (c * g + s * d[i]);
                    for k in 0..n {
                        h = v.get(k, i + 1);
                        v.set(k, i + 1, s * v.get(k, i) + c * h);
                        v.set(k, i, c * v.get(k, i) - s * h);
                    }
                }
                p = -s * s2 * c3 * el1 * e[l] / dl1;
                e[l] = s * p;
                d[l] = c * p;
                if fabs(e[l]) <= eps * tst1 {
                    break;
                }
            }
        }
        d[l] += f;
        e[l] = 0.0;
    }
    for i in 0..n {
        let mut k = i;
        for j in i + 1..n {
            if d[j] < d[k] {
                k = j;
            }
        }
        if k != i {
            d.swap(i, k);
            for row in 0..n {
                let a = v.get(row, i);
                v.set(row, i, v.get(row, k));
                v.set(row, k, a);
            }
        }
    }
}

/// Solve `A x = b` by Gaussian elimination with partial pivoting; `None` when `A` is numerically singular.
pub fn solve(a: &Square, b: &[f64]) -> Option<Vec<f64>> {
    let n = a.n;
    let mut m = a.clone();
    let mut x = b.to_vec();
    for col in 0..n {
        let mut pivot = col;
        for row in col + 1..n {
            if fabs(m.get(row, col)) > fabs(m.get(pivot, col)) {
                pivot = row;
            }
        }
        if fabs(m.get(pivot, col)) < 1e-300 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                let t = m.get(col, k);
                m.set(col, k, m.get(pivot, k));
                m.set(pivot, k, t);
            }
            x.swap(col, pivot);
        }
        for row in col + 1..n {
            let factor = m.get(row, col) / m.get(col, col);
            for k in col..n {
                m.set(row, k, m.get(row, k) - factor * m.get(col, k));
            }
            x[row] -= factor * x[col];
        }
    }
    for row in (0..n).rev() {
        for k in row + 1..n {
            x[row] -= m.get(row, k) * x[k];
        }
        x[row] /= m.get(row, row);
    }
    if x.iter().all(|v| v.is_finite()) {
        Some(x)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
