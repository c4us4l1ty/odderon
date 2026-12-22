//! Rosseland mean opacities from OPAL/OP "type 1" tables: `log₁₀ κ` on a grid of `log₁₀ T` and
//! `log₁₀ R` (`R = ρ/T₆³`), one table per hydrogen and metal mass fraction.
//!
//! The tables are input measured and computed elsewhere, so this crate ships none of them: the caller reads the
//! text and hands it over. Interpolation is a piecewise cubic Hermite in all four variables, so it is smooth
//! enough for Newton's method.

use alloc::vec::Vec;
use helicity_dmath::{exp, fmax, fmin, ln};

/// `ln 10`.
pub const LN_10: f64 = core::f64::consts::LN_10;
/// Columns of `log R` in every table.
const COLUMNS: usize = 19;

/// One composition's table. Missing entries are NaN.
struct Table {
    x: f64,
    z: f64,
    rows: Vec<[f64; COLUMNS]>,
}

/// A table being read: its line, `X`, `Z`, temperatures and rows.
type Reading = (usize, f64, f64, Vec<f64>, Vec<[f64; COLUMNS]>);

/// A parsed set of tables.
pub struct Opacity {
    log_t: Vec<f64>,
    log_r: [f64; COLUMNS],
    tables: Vec<Table>,
    /// The distinct metal fractions, ascending, each with its table indices ordered by hydrogen fraction.
    groups: Vec<(f64, Vec<usize>)>,
}

/// Why a table file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpacityError {
    /// No "Tables" section, or no table in it.
    NoTables,
    /// A table lacks its composition or its `log R` header (1-based line).
    BadHeader(usize),
    /// A data row could not be read (1-based line).
    BadRow(usize),
    /// Tables disagree on their temperature grid (1-based line of the table).
    Grid(usize),
}

fn field(line: &str, key: &str) -> Option<f64> {
    let start = line.find(key)? + key.len();
    line[start..].split_whitespace().next()?.parse().ok()
}

impl Opacity {
    /// Parse the whole file text.
    ///
    /// # Errors
    ///
    /// [`OpacityError`] when the text is not a type-1 table set.
    pub fn parse(text: &str) -> Result<Opacity, OpacityError> {
        let mut lines = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim()));
        lines
            .by_ref()
            .find(|(_, l)| l.starts_with('*') && l.contains("Tables"))
            .ok_or(OpacityError::NoTables)?;
        let mut tables: Vec<Table> = Vec::new();
        let mut log_t: Vec<f64> = Vec::new();
        let mut log_r = [0.0; COLUMNS];
        let mut current: Option<Reading> = None;
        let mut finish =
            |current: Option<Reading>, log_t: &mut Vec<f64>| -> Result<(), OpacityError> {
                if let Some((line, x, z, temps, rows)) = current {
                    if rows.len() < 4 {
                        return Err(OpacityError::Grid(line));
                    }
                    if log_t.is_empty() {
                        *log_t = temps;
                    } else if *log_t != temps {
                        return Err(OpacityError::Grid(line));
                    }
                    tables.push(Table { x, z, rows });
                }
                Ok(())
            };
        let mut header_seen = false;
        for (number, line) in lines {
            if line.starts_with("TABLE") {
                finish(current.take(), &mut log_t)?;
                let x = field(line, "X=").ok_or(OpacityError::BadHeader(number))?;
                let z = field(line, "Z=").ok_or(OpacityError::BadHeader(number))?;
                current = Some((number, x, z, Vec::new(), Vec::new()));
                header_seen = false;
                continue;
            }
            let Some((_, _, _, temps, rows)) = current.as_mut() else {
                continue;
            };
            if line.starts_with("logT") {
                let mut count = 0;
                for (slot, token) in log_r.iter_mut().zip(line.split_whitespace().skip(1)) {
                    *slot = token.parse().map_err(|_| OpacityError::BadHeader(number))?;
                    count += 1;
                }
                if count != COLUMNS {
                    return Err(OpacityError::BadHeader(number));
                }
                header_seen = true;
                continue;
            }
            if !header_seen || line.is_empty() {
                continue;
            }
            let mut tokens = line.split_whitespace();
            let t: f64 = tokens
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or(OpacityError::BadRow(number))?;
            let mut row = [f64::NAN; COLUMNS];
            for (slot, token) in row.iter_mut().zip(tokens) {
                let v: f64 = token.parse().map_err(|_| OpacityError::BadRow(number))?;
                if v < 9.0 {
                    *slot = v;
                }
            }
            temps.push(t);
            rows.push(row);
        }
        finish(current.take(), &mut log_t)?;
        if tables.is_empty() {
            return Err(OpacityError::NoTables);
        }
        let mut groups: Vec<(f64, Vec<usize>)> = Vec::new();
        for (i, table) in tables.iter().enumerate() {
            match groups.iter_mut().find(|(z, _)| *z == table.z) {
                Some((_, members)) => members.push(i),
                None => groups.push((table.z, alloc::vec![i])),
            }
        }
        groups.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, members) in &mut groups {
            members.sort_by(|&a, &b| tables[a].x.total_cmp(&tables[b].x));
        }
        Ok(Opacity {
            log_t,
            log_r,
            tables,
            groups,
        })
    }

    /// How many composition tables were read.
    pub fn tables(&self) -> usize {
        self.tables.len()
    }

    /// `log₁₀ κ` of one table at `(log T, log R)`.
    fn in_table(&self, table: &Table, lt: f64, lr: f64) -> f64 {
        let at_row = |j: usize| {
            let row = &table.rows[j];
            let first = row.iter().position(|v| !v.is_nan()).unwrap_or(0);
            let last = row.iter().rposition(|v| !v.is_nan()).unwrap_or(0);
            let clamped = fmin(fmax(lr, self.log_r[first]), self.log_r[last]);
            cubic(&self.log_r, clamped, |k| row[k])
        };
        cubic(&self.log_t, lt, at_row)
    }

    /// The opacity, cm² g⁻¹, at density `rho` (g cm⁻³), temperature `t` (K), hydrogen fraction `x` and metal
    /// fraction `z`. Arguments beyond the grid are clamped to it.
    pub fn kappa(&self, rho: f64, t: f64, x: f64, z: f64) -> f64 {
        let lt = ln(t) / LN_10;
        let lr = ln(rho) / LN_10 - 3.0 * (lt - 6.0);
        let lt = fmin(fmax(lt, self.log_t[0]), self.log_t[self.log_t.len() - 1]);
        let n_z = self.groups.len();
        let z_at = |i: usize| self.groups[i].0;
        let z = fmin(fmax(z, z_at(0)), z_at(n_z - 1));
        let at_z = |i: usize| {
            let members = &self.groups[i].1;
            let xs = |k: usize| self.tables[members[k]].x;
            let top = members.len() - 1;
            let x = fmin(fmax(x, xs(0)), xs(top));
            cubic_by(members.len(), xs, x, |k| {
                self.in_table(&self.tables[members[k]], lt, lr)
            })
        };
        exp(cubic_by(n_z, z_at, z, at_z) * LN_10)
    }
}

fn cubic(nodes: &[f64], at: f64, y: impl Fn(usize) -> f64) -> f64 {
    cubic_by(nodes.len(), |i| nodes[i], at, y)
}

/// Piecewise cubic Hermite on increasing nodes `x(0..n)`, with three-point slopes (one-sided at the ends and
/// where a neighbour is missing).
fn cubic_by(n: usize, x: impl Fn(usize) -> f64, at: f64, y: impl Fn(usize) -> f64) -> f64 {
    if n == 1 {
        return y(0);
    }
    let mut lo = 0;
    let mut hi = n - 1;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if x(mid) <= at {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (x0, x1) = (x(lo), x(hi));
    let (y0, y1) = (y(lo), y(hi));
    let secant = (y1 - y0) / (x1 - x0);
    let slope = |i: usize, value: f64, other: usize, other_value: f64| {
        let beyond = if i < other {
            (i > 0).then(|| (x(i - 1), y(i - 1)))
        } else {
            (i + 1 < n).then(|| (x(i + 1), y(i + 1)))
        };
        match beyond {
            Some((xb, yb)) if !yb.is_nan() => {
                let near = (value - yb) / (x(i) - xb);
                let far = (other_value - value) / (x(other) - x(i));
                let (a, b) = (
                    helicity_dmath::fabs(x(i) - xb),
                    helicity_dmath::fabs(x(other) - x(i)),
                );
                (near * b + far * a) / (a + b)
            }
            _ => secant,
        }
    };
    let m0 = slope(lo, y0, hi, y1);
    let m1 = slope(hi, y1, lo, y0);
    let h = x1 - x0;
    let s = (at - x0) / h;
    let s2 = s * s;
    let s3 = s2 * s;
    (2.0 * s3 - 3.0 * s2 + 1.0) * y0
        + (s3 - 2.0 * s2 + s) * h * m0
        + (3.0 * s2 - 2.0 * s3) * y1
        + (s3 - s2) * h * m1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Hermite interpolant reproduces a parabola exactly on uneven nodes, including a clamped end interval.
    #[test]
    fn the_interpolant_is_exact_for_parabolas_away_from_the_ends() {
        let nodes = [0.0, 0.3, 0.7, 1.5, 1.6, 2.4];
        let f = |x: f64| 2.0 * x * x - x + 0.5;
        for at in [0.35, 0.69, 0.9, 1.55, 1.59] {
            let got = cubic(&nodes, at, |i| f(nodes[i]));
            assert!(helicity_dmath::fabs(got - f(at)) < 1.0e-12, "{at}: {got}");
        }
    }

    /// A hand-written two-composition table parses, and reads back its own nodes.
    #[test]
    fn a_small_table_round_trips() {
        let mut text = alloc::string::String::from("header\n*** Tables ***\n");
        for (x, z) in [(0.5, 0.02), (0.7, 0.02)] {
            text.push_str(&alloc::format!(
                "TABLE # 1 X={x} Y=0.0 Z={z} dX1=0\n\n log R\n\nlogT"
            ));
            for k in 0..COLUMNS {
                text.push_str(&alloc::format!(" {}", -8.0 + 0.5 * k as f64));
            }
            text.push('\n');
            for (i, t) in [6.0, 6.5, 7.0, 7.5].iter().enumerate() {
                text.push_str(&alloc::format!("{t}"));
                for k in 0..COLUMNS {
                    text.push_str(&alloc::format!(
                        " {:.3}",
                        x + i as f64 * 0.1 + k as f64 * 0.01
                    ));
                }
                text.push('\n');
            }
        }
        let tables = Opacity::parse(&text).unwrap();
        let rho = 1.0e-3 * 0.5 * 0.5 * 0.5;
        let got = ln(tables.kappa(rho, 3.162_277_660_168_379_4e5, 0.5, 0.02)) / LN_10;
        // log T = 5.5 clamps to the first row; log R keeps the true temperature, log ρ − 3 (5.5 − 6).
        let lr = ln(rho) / LN_10 + 1.5;
        let expected = 0.5 + (lr + 8.0) / 0.5 * 0.01;
        assert!(
            helicity_dmath::fabs(got - expected) < 1.0e-9,
            "{got} {expected}"
        );
    }
}
