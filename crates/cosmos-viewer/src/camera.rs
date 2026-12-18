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

    fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // z is the ring normal.
        self.target + Vec3::new(cp * cy, cp * sy, sp) * self.distance
    }
}

pub struct Camera {
    pub goal: Pose,
    pub now: Pose,
    pub fov_y: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            goal: Pose::HOME,
            now: Pose::HOME,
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
        let lerp = |x: f32, y: f32| x + (y - x) * a;
        self.now.target = self.now.target.lerp(self.goal.target, a);
        self.now.yaw = lerp(self.now.yaw, self.goal.yaw);
        self.now.pitch = lerp(self.now.pitch, self.goal.pitch);
        // Zoom in log space so it feels uniform.
        self.now.distance = lerp(self.now.distance.ln(), self.goal.distance.ln()).exp();
    }

    fn basis(&self, p: &Pose) -> (Vec3, Vec3, Vec3) {
        let fwd = (p.target - p.eye()).normalize();
        let right = fwd.cross(Vec3::Z).normalize_or(Vec3::X);
        let up = right.cross(fwd);
        (right, up, fwd)
    }

    /// (view-projection, camera right, camera up) for the current pose.
    pub fn matrices(&self, aspect: f32) -> (Mat4, Vec3, Vec3) {
        let eye = self.now.eye();
        let (right, up, _) = self.basis(&self.now);
        let view = look_at(eye, self.now.target, up);
        let near = (self.now.distance * 0.01).max(1e-4);
        let proj = perspective(self.fov_y, aspect, near, self.now.distance * 50.0 + 10.0);
        (proj * view, right, up)
    }
}
