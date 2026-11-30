//! Vectors and quaternions for the avatar setup, in Resonite's (Unity's) conventions: `[x, y, z, w]`
//! quaternions, `q * v` rotates, `LookRotation` as Unity builds it.

pub type V3 = [f32; 3];
pub type Q = [f32; 4];

pub const IDENTITY: Q = [0.0, 0.0, 0.0, 1.0];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

pub fn distance(a: V3, b: V3) -> f32 {
    length(sub(a, b))
}

/// `a` with length 1 (zero stays zero).
pub fn normalize(a: V3) -> V3 {
    let l = length(a);
    if l > 1e-12 { scale(a, 1.0 / l) } else { a }
}

pub fn mul(a: Q, b: Q) -> Q {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The inverse of a unit quaternion.
pub fn inverse(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}

/// `q * v`.
pub fn rotate(q: Q, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

/// The rotation whose X, Y and Z axes are the given (orthonormal) vectors.
pub fn from_axes(x: V3, y: V3, z: V3) -> Q {
    let (m00, m01, m02) = (x[0], y[0], z[0]);
    let (m10, m11, m12) = (x[1], y[1], z[1]);
    let (m20, m21, m22) = (x[2], y[2], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    normalize_q(q)
}

pub fn normalize_q(q: Q) -> Q {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l > 1e-12 {
        [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
    } else {
        IDENTITY
    }
}

/// Unity's `Quaternion.LookRotation`: Z along `forward`, Y as close to `up` as it can be.
pub fn look_rotation(forward: V3, up: V3) -> Q {
    let z = normalize(forward);
    let mut x = normalize(cross(up, z));
    if length(x) < 1e-6 {
        // up parallel to forward: any perpendicular will do
        x = normalize(cross([0.0, 0.0, 1.0], z));
        if length(x) < 1e-6 {
            x = [1.0, 0.0, 0.0];
        }
    }
    let y = cross(z, x);
    from_axes(x, y, z)
}

/// A position and rotation (scale is not used by the setup: the export is at scale 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub position: V3,
    pub rotation: Q,
}

impl Pose {
    pub const IDENTITY: Pose = Pose {
        position: [0.0; 3],
        rotation: IDENTITY,
    };

    /// `self * local`.
    pub fn then(self, local: Pose) -> Pose {
        Pose {
            position: add(self.position, rotate(self.rotation, local.position)),
            rotation: normalize_q(mul(self.rotation, local.rotation)),
        }
    }

    /// `pose` in this pose's space.
    pub fn local(self, pose: Pose) -> Pose {
        let inv = inverse(self.rotation);
        Pose {
            position: rotate(inv, sub(pose.position, self.position)),
            rotation: normalize_q(mul(inv, pose.rotation)),
        }
    }

    /// A direction given in world space, in this pose's space.
    pub fn local_dir(self, v: V3) -> V3 {
        rotate(inverse(self.rotation), v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn rotations() {
        // 90 degrees about Y turns +Z into +X
        let q = [
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        assert!(close(&rotate(q, [0.0, 0.0, 1.0]), &[1.0, 0.0, 0.0]));
        assert!(close(
            &rotate(mul(inverse(q), q), [0.3, 0.2, 0.1]),
            &[0.3, 0.2, 0.1]
        ));
        // LookRotation along -X with Y up is that rotation inverted
        let l = look_rotation([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(close(&rotate(l, [0.0, 0.0, 1.0]), &[-1.0, 0.0, 0.0]));
        assert!(close(&rotate(l, [0.0, 1.0, 0.0]), &[0.0, 1.0, 0.0]));
        assert!(close(
            &from_axes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            &IDENTITY
        ));
        let p = Pose {
            position: [1.0, 2.0, 3.0],
            rotation: q,
        };
        let c = p.then(Pose {
            position: [0.0, 0.0, 1.0],
            rotation: IDENTITY,
        });
        assert!(close(&c.position, &[2.0, 2.0, 3.0]));
        assert!(close(&p.local(c).position, &[0.0, 0.0, 1.0]));
    }
}
