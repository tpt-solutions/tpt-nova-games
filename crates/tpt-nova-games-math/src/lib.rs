//! Dependency-free math, colour and RNG primitives shared by the `tpt-nova-games-*` crates.
//!
//! Deliberately small: vectors, quaternions, transforms, 4x4 matrices, colours and a
//! deterministic RNG. It is kept local on purpose: TODO.md decided not to depend on `tpt-math`.

#![warn(missing_docs)]

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

macro_rules! impl_vec_ops {
    ($t:ident { $($f:ident),+ }) => {
        impl Add for $t {
            type Output = $t;
            fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),+ } }
        }
        impl Sub for $t {
            type Output = $t;
            fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),+ } }
        }
        impl Mul<f32> for $t {
            type Output = $t;
            fn mul(self, s: f32) -> $t { $t { $($f: self.$f * s),+ } }
        }
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t { $t { $($f: -self.$f),+ } }
        }
        impl AddAssign for $t {
            fn add_assign(&mut self, o: $t) { $(self.$f += o.$f;)+ }
        }
        impl SubAssign for $t {
            fn sub_assign(&mut self, o: $t) { $(self.$f -= o.$f;)+ }
        }
    };
}

/// Linear interpolation between two scalars.
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Clamp to the unit interval.
#[inline]
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Smoothstep easing on the unit interval.
#[inline]
pub fn smoothstep(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// A two-dimensional vector of `f32` components.
pub struct Vec2 {
    /// Horizontal component.
    pub x: f32,
    /// Vertical component.
    pub y: f32,
}

impl Vec2 {
    /// The zero vector.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Build a vector from its components.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    /// Dot product with `o`.
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }
    /// Squared length. Cheaper than `length` when only comparing lengths.
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }
    /// Euclidean length.
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }
    /// Unit vector in the same direction, or zero if the length is (near) zero.
    pub fn normalize_or_zero(self) -> Self {
        let l = self.length();
        if l > f32::EPSILON {
            self * (1.0 / l)
        } else {
            Self::ZERO
        }
    }
}
impl_vec_ops!(Vec2 { x, y });

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// A three-dimensional vector of `f32` components.
pub struct Vec3 {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
}

impl Vec3 {
    /// The zero vector.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    /// Unit vector along +X.
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    /// Unit vector along +Y.
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    /// Unit vector along +Z.
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    /// Build a vector from its components.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    /// Dot product with `o`.
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    /// Right-handed cross product with `o`.
    pub fn cross(self, o: Self) -> Self {
        Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    /// Squared length.
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }
    /// Euclidean length.
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }
    /// Distance to `o`.
    pub fn distance(self, o: Self) -> f32 {
        (self - o).length()
    }
    /// Unit vector in the same direction, or zero for a zero vector.
    pub fn normalize_or_zero(self) -> Self {
        let l = self.length();
        if l > f32::EPSILON {
            self * (1.0 / l)
        } else {
            Self::ZERO
        }
    }
    /// Linear interpolation: `self` at `t = 0`, `o` at `t = 1`.
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }
    /// Component-wise `mul_add`-free helper: `self + o * s`.
    pub fn add_scaled(self, o: Self, s: f32) -> Self {
        self + o * s
    }
}
impl_vec_ops!(Vec3 { x, y, z });

/// Unit quaternion rotation (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    /// X component of the vector part.
    pub x: f32,
    /// Y component of the vector part.
    pub y: f32,
    /// Z component of the vector part.
    pub z: f32,
    /// Scalar (real) part.
    pub w: f32,
}

impl Default for Quat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quat {
    /// The identity rotation.
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    /// Build a quaternion from its components. Not normalised.
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    /// Rotation of `angle` radians about `axis`. The axis is normalised.
    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Self {
        let a = axis.normalize_or_zero();
        let (s, c) = (angle * 0.5).sin_cos();
        Self::new(a.x * s, a.y * s, a.z * s, c)
    }

    /// Shortest-arc rotation taking direction `from` onto direction `to`.
    pub fn from_to(from: Vec3, to: Vec3) -> Self {
        let f = from.normalize_or_zero();
        let t = to.normalize_or_zero();
        let d = f.dot(t);
        if d < -1.0 + 1e-6 {
            // Opposite directions: rotate 180 degrees around any axis orthogonal to `from`.
            let axis = if f.x.abs() < 0.9 { Vec3::X.cross(f) } else { Vec3::Y.cross(f) };
            return Self::from_axis_angle(axis, std::f32::consts::PI);
        }
        let c = f.cross(t);
        Self::new(c.x, c.y, c.z, 1.0 + d).normalize()
    }

    /// Dot product of the four components.
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }

    /// Euclidean length of the four components.
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Scaled to unit length, or the identity if degenerate.
    pub fn normalize(self) -> Self {
        let l = self.length();
        if l > f32::EPSILON {
            Self::new(self.x / l, self.y / l, self.z / l, self.w / l)
        } else {
            Self::IDENTITY
        }
    }

    /// Conjugate: the inverse rotation for a unit quaternion.
    pub fn conjugate(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }

    /// Normalised linear interpolation along the shortest arc.
    pub fn nlerp(self, o: Self, t: f32) -> Self {
        let sign = if self.dot(o) < 0.0 { -1.0 } else { 1.0 };
        let b = o * sign;
        Self::new(lerp(self.x, b.x, t), lerp(self.y, b.y, t), lerp(self.z, b.z, t), lerp(self.w, b.w, t))
            .normalize()
    }

    /// Rotate a vector by this quaternion.
    pub fn rotate(self, v: Vec3) -> Vec3 {
        let u = Vec3::new(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
}

impl Mul<f32> for Quat {
    type Output = Quat;
    fn mul(self, s: f32) -> Quat {
        Quat::new(self.x * s, self.y * s, self.z * s, self.w * s)
    }
}

impl Mul for Quat {
    type Output = Quat;
    /// Hamilton product: applies `rhs` first, then `self`.
    fn mul(self, r: Quat) -> Quat {
        Quat::new(
            self.w * r.x + self.x * r.w + self.y * r.z - self.z * r.y,
            self.w * r.y - self.x * r.z + self.y * r.w + self.z * r.x,
            self.w * r.z + self.x * r.y - self.y * r.x + self.z * r.w,
            self.w * r.w - self.x * r.x - self.y * r.y - self.z * r.z,
        )
    }
}

/// Column-major 4x4 matrix: `cols[column][row]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    /// Columns, each `[x, y, z, w]`, so `cols[column][row]`.
    pub cols: [[f32; 4]; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    /// The identity matrix.
    pub const IDENTITY: Self = Self {
        cols: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
    };

    /// Right-handed perspective projection mapping depth to [-1, 1] (OpenGL convention).
    pub fn perspective_rh(fov_y: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y * 0.5).tan();
        let mut m = Self { cols: [[0.0; 4]; 4] };
        m.cols[0][0] = f / aspect;
        m.cols[1][1] = f;
        m.cols[2][2] = (far + near) / (near - far);
        m.cols[2][3] = -1.0;
        m.cols[3][2] = 2.0 * far * near / (near - far);
        m
    }

    /// Right-handed orthographic projection with depth mapped to [-1, 1].
    pub fn orthographic_rh(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Self {
        let mut m = Self::IDENTITY;
        m.cols[0][0] = 2.0 / (r - l);
        m.cols[1][1] = 2.0 / (t - b);
        m.cols[2][2] = -2.0 / (f - n);
        m.cols[3][0] = -(r + l) / (r - l);
        m.cols[3][1] = -(t + b) / (t - b);
        m.cols[3][2] = -(f + n) / (f - n);
        m
    }

    /// Right-handed view matrix looking from `eye` at `target`.
    pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = (target - eye).normalize_or_zero();
        let s = f.cross(up).normalize_or_zero();
        let u = s.cross(f);
        Self {
            cols: [
                [s.x, u.x, -f.x, 0.0],
                [s.y, u.y, -f.y, 0.0],
                [s.z, u.z, -f.z, 0.0],
                [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
            ],
        }
    }

    /// Apply the affine part of the matrix to point `p`.
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        let c = &self.cols;
        Vec3::new(
            c[0][0] * p.x + c[1][0] * p.y + c[2][0] * p.z + c[3][0],
            c[0][1] * p.x + c[1][1] * p.y + c[2][1] * p.z + c[3][1],
            c[0][2] * p.x + c[1][2] * p.y + c[2][2] * p.z + c[3][2],
        )
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    fn mul(self, rhs: Mat4) -> Mat4 {
        let mut out = [[0.0f32; 4]; 4];
        for (c, col) in out.iter_mut().enumerate() {
            for (r, cell) in col.iter_mut().enumerate() {
                *cell = (0..4).map(|k| self.cols[k][r] * rhs.cols[c][k]).sum();
            }
        }
        Mat4 { cols: out }
    }
}

/// Translation, rotation and non-uniform scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Position offset.
    pub translation: Vec3,
    /// Orientation.
    pub rotation: Quat,
    /// Per-axis scale.
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::new(1.0, 1.0, 1.0) }
    }
}

impl Transform {
    /// A transform with only a translation.
    pub fn from_translation(translation: Vec3) -> Self {
        Self { translation, ..Self::default() }
    }

    /// Interpolate translation and scale linearly, and rotation by normalised lerp.
    pub fn lerp(self, o: Self, t: f32) -> Self {
        Self {
            translation: self.translation.lerp(o.translation, t),
            rotation: self.rotation.nlerp(o.rotation, t),
            scale: self.scale.lerp(o.scale, t),
        }
    }

    /// World-space forward direction: `-Z` rotated by the rotation.
    pub fn forward(self) -> Vec3 {
        self.rotation.rotate(-Vec3::Z)
    }

    /// World-space right direction: `+X` rotated by the rotation.
    pub fn right(self) -> Vec3 {
        self.rotation.rotate(Vec3::X)
    }

    /// World-space up direction: `+Y` rotated by the rotation.
    pub fn up(self) -> Vec3 {
        self.rotation.rotate(Vec3::Y)
    }

    /// Equivalent affine matrix: translation, then rotation, then scale.
    pub fn to_matrix(self) -> Mat4 {
        let x = self.rotation.rotate(Vec3::X) * self.scale.x;
        let y = self.rotation.rotate(Vec3::Y) * self.scale.y;
        let z = self.rotation.rotate(Vec3::Z) * self.scale.z;
        let t = self.translation;
        Mat4 {
            cols: [[x.x, x.y, x.z, 0.0], [y.x, y.y, y.z, 0.0], [z.x, z.y, z.z, 0.0], [t.x, t.y, t.z, 1.0]],
        }
    }
}

/// Linear RGBA colour in [0, 1].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red channel.
    pub r: f32,
    /// Green channel.
    pub g: f32,
    /// Blue channel.
    pub b: f32,
    /// Alpha channel. 1 is opaque.
    pub a: f32,
}

impl Color {
    /// Opaque white.
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    /// Opaque black.
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// Build a colour from channels in [0, 1].
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Linear interpolation of every channel.
    pub fn lerp(self, o: Self, t: f32) -> Self {
        Self::rgba(lerp(self.r, o.r, t), lerp(self.g, o.g, t), lerp(self.b, o.b, t), lerp(self.a, o.a, t))
    }
}

/// Axis-aligned bounding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    /// Minimum corner.
    pub min: Vec3,
    /// Maximum corner.
    pub max: Vec3,
}

impl Aabb {
    /// Box centred on `center` with half-size `half`.
    pub fn from_center_half_extents(center: Vec3, half: Vec3) -> Self {
        Self { min: center - half, max: center + half }
    }

    /// Whether point `p` lies inside or on the box.
    pub fn contains(&self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }
}

/// SplitMix64: small, fast, deterministic RNG. Same seed gives the same sequence on every platform.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Create a generator from `seed`. The same seed gives the same sequence on every platform.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u64 << 24) as f32
    }

    /// Uniform in [lo, hi).
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lerp(lo, hi, self.next_f32())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn quat_rotates_x_to_y_about_z() {
        let q = Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2);
        assert!(approx(q.rotate(Vec3::X), Vec3::Y));
    }

    #[test]
    fn from_to_handles_opposite_vectors() {
        let q = Quat::from_to(Vec3::X, -Vec3::X);
        assert!(approx(q.rotate(Vec3::X), -Vec3::X));
    }

    #[test]
    fn transform_matrix_matches_transform_point() {
        let t = Transform {
            translation: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::from_axis_angle(Vec3::Y, 0.5),
            scale: Vec3::new(2.0, 2.0, 2.0),
        };
        let p = Vec3::new(0.3, -0.7, 1.1);
        let expected = t.translation + t.rotation.rotate(p * 2.0);
        assert!(approx(t.to_matrix().transform_point(p), expected));
    }

    #[test]
    fn rng_is_deterministic_and_in_range() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..1000 {
            let (x, y) = (a.next_f32(), b.next_f32());
            assert_eq!(x, y);
            assert!((0.0..1.0).contains(&x));
        }
    }
}
