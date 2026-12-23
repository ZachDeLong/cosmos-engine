//! Orbit camera with critically damped smoothing. Presentation only: the
//! camera never touches physics state.

use glam::{Mat4, Vec3, Vec4};

/// Right-handed view matrix looking from `eye` at `target`.
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed perspective with WebGPU's [0, 1] depth range.
pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    Mat4::from_cols(
        Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, far / (near - far), -1.0),
        Vec4::new(0.0, 0.0, near * far / (near - far), 0.0),
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Pose {
    pub const HOME: Pose = Pose {
        target: Vec3::ZERO,
        yaw: -0.6,
        pitch: 0.52,
        distance: 2.7,
    };

    /// A share `a` of the way to `to`.
    pub fn toward(&self, to: &Pose, a: f32) -> Pose {
        let lerp = |x: f32, y: f32| x + (y - x) * a;
        Pose {
            target: self.target.lerp(to.target, a),
            yaw: lerp(self.yaw, to.yaw),
            pitch: lerp(self.pitch, to.pitch),
            // Zoom in log space so it feels uniform.
            distance: lerp(self.distance.ln(), to.distance.ln()).exp(),
        }
    }

    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // z is the ring normal.
        self.target + Vec3::new(cp * cy, cp * sy, sp) * self.distance
    }
}

pub struct Camera {
    pub goal: Pose,
    pub now: Pose,
    /// Turned about the ring's axis by this much on top of the poses, to keep
    /// a moon in place on screen. Within one turn.
    pub turn: f32,
    pub fov_y: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            goal: Pose::HOME,
            now: Pose::HOME,
            turn: 0.0,
            fov_y: 38f32.to_radians(),
        }
    }

    pub fn reset(&mut self) {
        self.goal = Pose::HOME;
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.goal.yaw -= dx * 0.006;
        self.goal.pitch = (self.goal.pitch + dy * 0.006).clamp(-1.53, 1.53);
    }

    /// Pan in the camera's screen plane, scaled by distance.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (right, up, _) = self.basis(&self.goal);
        let k = self.goal.distance * 0.0012;
        self.goal.target += (-right * dx + up * dy) * k;
    }

    pub fn zoom(&mut self, steps: f32) {
        self.goal.distance = (self.goal.distance * 0.88f32.powf(steps)).clamp(0.06, 40.0);
    }

    /// Exponential approach to the goal: rate 14/s, frame-rate independent.
    pub fn update(&mut self, dt: f32) {
        let a = 1.0 - (-14.0 * dt).exp();
        self.now = self.now.toward(&self.goal, a);
    }

    fn basis(&self, p: &Pose) -> (Vec3, Vec3, Vec3) {
        let fwd = (p.target - p.eye()).normalize();
        let right = fwd.cross(Vec3::Z).normalize_or(Vec3::X);
        let up = right.cross(fwd);
        (right, up, fwd)
    }

    /// The present pose in the ring's own axes.
    fn turned(&self) -> Pose {
        Pose {
            target: glam::Quat::from_rotation_z(self.turn) * self.now.target,
            yaw: self.now.yaw + self.turn,
            ..self.now
        }
    }

    /// Where the camera is now.
    pub fn eye(&self) -> Vec3 {
        self.turned().eye()
    }

    /// (view-projection, camera right, camera up) for the current pose.
    pub fn matrices(&self, aspect: f32) -> (Mat4, Vec3, Vec3) {
        let now = self.turned();
        let (right, up, _) = self.basis(&now);
        let view = look_at(now.eye(), now.target, up);
        let near = (self.now.distance * 0.01).max(1e-4);
        let proj = perspective(self.fov_y, aspect, near, self.now.distance * 50.0 + 10.0);
        (proj * view, right, up)
    }
}

/// Where the line of sight through surface pixel `px` meets the ring plane
/// (z = 0), or `None` when it does not in front of the camera.
pub fn ring_plane(view_proj: Mat4, px: (f64, f64), size_px: (f32, f32)) -> Option<[f64; 2]> {
    let inv = view_proj.as_dmat4().inverse();
    let x = 2.0 * px.0 / size_px.0 as f64 - 1.0;
    let y = 1.0 - 2.0 * px.1 / size_px.1 as f64;
    // Depth 0 is the near plane, 1 the far plane.
    let a = inv.project_point3(glam::DVec3::new(x, y, 0.0));
    let b = inv.project_point3(glam::DVec3::new(x, y, 1.0));
    let s = a.z / (a.z - b.z);
    let p = a + (b - a) * s;
    ((0.0..=1.0).contains(&s) && p.x.is_finite() && p.y.is_finite()).then_some([p.x, p.y])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turned with a moon, the view shows it where it was.
    #[test]
    fn a_turned_view_keeps_a_moon_in_place() {
        let size = (1600.0, 960.0);
        let mut cam = Camera::new();
        cam.now.target = Vec3::new(0.2, 0.1, 0.0);
        let mut seen = Vec::new();
        for turn in [0.0f32, 1.0, 4.0] {
            cam.turn = turn;
            let (vp, _, _) = cam.matrices(size.0 / size.1);
            let (s, c) = (turn + 0.3).sin_cos();
            let at = crate::guides::project(vp, 0.7 * c, 0.7 * s, size, 1.0);
            seen.push(at.unwrap());
        }
        assert!(seen.iter().all(|p| p.distance(seen[0]) < 0.1), "{seen:?}");
    }

    #[test]
    fn ring_plane_inverts_the_projection() {
        let size = (1600.0, 960.0);
        let mut cam = Camera::new();
        for (yaw, pitch, distance) in [(-0.6, 0.52, 2.7), (2.0, -0.9, 1.4), (0.3, 1.53, 6.0)] {
            cam.now.yaw = yaw;
            cam.now.pitch = pitch;
            cam.now.distance = distance;
            let (vp, _, _) = cam.matrices(size.0 / size.1);
            for i in 0..12 {
                let a = i as f32 * 0.5;
                let (x, y) = (0.7 * a.cos(), 0.7 * a.sin());
                let Some(p) = crate::guides::project(vp, x, y, size, 1.0) else {
                    continue;
                };
                let q = ring_plane(vp, (p.x as f64, p.y as f64), size).unwrap();
                let e = (q[0] - x as f64).hypot(q[1] - y as f64);
                assert!(e < 1e-4, "{e:e} at yaw {yaw}, pitch {pitch}, angle {a}");
            }
        }
        // Looking up past the horizon there is no such point.
        cam.now = Pose {
            pitch: 0.05,
            ..Pose::HOME
        };
        let (vp, _, _) = cam.matrices(size.0 / size.1);
        assert_eq!(ring_plane(vp, (800.0, 1.0), size), None);
    }
}
