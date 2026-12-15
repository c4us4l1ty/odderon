//! `Vec3`: the kernel's one vector type, and the arithmetic it needs.
//!
//! Deliberately concrete rather than generic. A position and a velocity are both three numbers in km or km/s, and
//! a textbook formula is legible against a concrete type in a way that a `T: Vector3` is not.

use helicity_dmath::sqrt;

// ---------------------------------------------------------------------------------------------
// vectors
// ---------------------------------------------------------------------------------------------

/// A vector in three dimensions: a position (km) or a velocity (km/s), depending on context.
///
/// Deliberately not a generic vector type. The kernel does not need one, and a concrete type keeps the
/// arithmetic legible when someone is checking a formula against a textbook.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    /// x component.
    pub x: f64,
    /// y component.
    pub y: f64,
    /// z component.
    pub z: f64,
}

impl Vec3 {
    /// The zero vector.
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Construct from components.
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3 { x, y, z }
    }

    /// Scalar multiplication, spelled out. `v * k` works too, via [`core::ops::Mul`].
    #[inline]
    pub fn scale(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }

    /// Dot product.
    #[inline]
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    /// Cross product.
    #[inline]
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    /// Euclidean norm (magnitude).
    #[inline]
    pub fn norm(self) -> f64 {
        sqrt(self.dot(self))
    }

    /// Unit vector, or the zero vector if the norm is zero.
    ///
    /// Returning zero rather than NaN keeps a degenerate input from poisoning a whole trajectory; the
    /// caller can test the norm if it needs to know.
    #[inline]
    pub fn unit(self) -> Vec3 {
        let n = self.norm();
        if n == 0.0 {
            Vec3::ZERO
        } else {
            self.scale(1.0 / n)
        }
    }
}

// Vector arithmetic as operators, so call sites read as physics: `r - v * dt` rather than
// `r.sub(&v.mul(dt))`. `scale` still exists as a method for the cases where a name is clearer than
// an operator.
impl core::ops::Add for Vec3 {
    type Output = Vec3;
    #[inline]
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl core::ops::Sub for Vec3 {
    type Output = Vec3;
    #[inline]
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl core::ops::Mul<f64> for Vec3 {
    type Output = Vec3;
    #[inline]
    fn mul(self, k: f64) -> Vec3 {
        self.scale(k)
    }
}

impl core::ops::Neg for Vec3 {
    type Output = Vec3;
    #[inline]
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}
