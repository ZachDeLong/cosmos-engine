//! Saturn's ring seen from the ring's own window and from among the planets
//! (docs/FLIGHT.md, step 4, ADR-063): one camera, in two sets of axes and units.
//!
//! The ring's window measures in the ring's units from the planet's middle, with the
//! ring's plane flat. A flight measures from the Sun along the ecliptic. [`Frame`] takes
//! places, ways and cameras from one to the other, all in f64.

use crate::camera::{Camera, Pose, Roll};
use crate::render::flight::{FOV_Y, NEAR, Thing, View};
use crate::render::ring_draw::{self, has_ring};
use cosmos_core::saturn::KM;
use cosmos_reference::planets::UNIT_KM;
use glam::{DVec3, Vec3};

/// The ring's unit of length in that of the planets.
pub const LONG: f64 = KM / UNIT_KM;
/// Where depth is 1 in the ring's units: as far from the camera as in a flight.
pub const RING_NEAR: f32 = (NEAR / LONG) as f32;
/// How far apart the two cameras may be, in the ring's units, for tests.
#[cfg(test)]
pub const SAME: f64 = 1e-6;

/// Where Saturn is and how its ring lies.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// From the Sun.
    pub r: DVec3,
    /// The ring's own axes along the ecliptic.
    pub axes: [DVec3; 3],
}

impl Frame {
    /// `None`: that is not Saturn.
    pub fn of(saturn: &Thing) -> Option<Self> {
        let face = saturn.face.as_ref().filter(|_| has_ring(saturn))?;
        Some(Self {
            r: saturn.r,
            axes: ring_draw::axes(face),
        })
    }

    /// A way along the ring's axes, along the ecliptic.
    fn out(&self, v: DVec3) -> DVec3 {
        self.axes[0] * v.x + self.axes[1] * v.y + self.axes[2] * v.z
    }

    fn own(&self, v: DVec3) -> DVec3 {
        DVec3::from(self.axes.map(|a| a.dot(v)))
    }

    /// A place in the ring's units, from the Sun.
    pub fn place(&self, p: DVec3) -> DVec3 {
        self.r + self.out(p) * LONG
    }

    /// The camera of a flight as the ring's window has it: what it looks at is where its
    /// line of sight comes closest to the planet. And how far it leans.
    pub fn pose(&self, view: &View) -> (Pose, Roll) {
        let eye = self.own(view.eye - self.r) / LONG;
        let ahead = self.own(view.ahead);
        let distance = (-eye.dot(ahead)).max(0.2 * eye.length());
        let pose = Pose {
            target: (eye + ahead * distance).as_vec3(),
            yaw: (-ahead.y).atan2(-ahead.x) as f32,
            pitch: (-ahead.z).clamp(-1.0, 1.0).asin() as f32,
            distance: distance as f32,
        };
        let right = ahead.cross(DVec3::Z).normalize_or(DVec3::X);
        let (up, lean) = (right.cross(ahead), self.own(view.up));
        (pose, Roll::of(lean.dot(right).atan2(lean.dot(up))))
    }

    /// What the ring's camera sees, as a flight's view.
    pub fn view(&self, camera: &Camera, size: (u32, u32)) -> View {
        let now = camera.turned();
        let ((sy, cy), (sp, cp)) = ((now.yaw as f64).sin_cos(), (now.pitch as f64).sin_cos());
        let back = DVec3::new(cp * cy, cp * sy, sp);
        let eye = now.target.as_dvec3() + back * now.distance as f64;
        let right = (-back).cross(DVec3::Z).normalize_or(DVec3::X);
        let (right, up) = camera.roll.lean(right, right.cross(-back));
        let size = [size.0.max(1) as f64, size.1.max(1) as f64];
        let tan = (0.5 * FOV_Y).tan();
        View {
            eye: self.place(eye),
            right: self.out(right),
            up: self.out(up),
            ahead: self.out(-back),
            tan: [tan * size[0] / size[1], tan],
            size,
        }
    }
}

/// The start of a camera over the ring's side in the Sun, where a flight ends, for a
/// player who wants the usual view back.
pub fn usual(sun: Vec3) -> Pose {
    let side = if sun.z < 0.0 { -1.0 } else { 1.0 };
    Pose {
        target: Vec3::ZERO,
        yaw: sun.y.atan2(sun.x) + 0.58,
        pitch: 0.25 * side,
        distance: 1.77,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::flight::Who;
    use crate::render::planet_draw::Face;
    use cosmos_reference::planets::World;

    fn saturn(day: f64) -> Thing {
        Thing {
            who: Who::Run(1),
            r: DVec3::new(1.7, -0.6, 0.02),
            radius: 58_232.0 / UNIT_KM,
            gm: 2.858e-4,
            star: false,
            color: [1.0; 3],
            face: Some(Face::new(World::Saturn, day, 0.0, false)),
            name: "Saturn",
        }
    }

    /// A flight's camera and the ring's are the same camera, wherever it stands and
    /// however it leans: every place is at the same pixel, to a hundredth of one.
    #[test]
    fn both_windows_see_the_same() {
        let size = (1920, 1080);
        for k in 0..40u32 {
            let t = saturn(2_461_396.5 + 97.0 * k as f64);
            let frame = Frame::of(&t).unwrap();
            let a = k as f64 * 0.37;
            let way = DVec3::new(a.cos(), a.sin(), 0.7 * (1.9 * a).sin()).normalize();
            let eye = t.r + way * (150_000.0 + 20_000.0 * k as f64) / UNIT_KM;
            let past = DVec3::new(0.2, -0.1, 0.3) * (k % 5) as f64 * 0.2 * LONG;
            let ahead = (t.r + past - eye).normalize();
            let right = ahead.cross(DVec3::Z).normalize();
            let tan = (0.5 * FOV_Y).tan();
            let from = View {
                eye,
                right,
                up: right.cross(ahead),
                ahead,
                tan: [tan * 16.0 / 9.0, tan],
                size: [1920.0, 1080.0],
            };
            let (pose, roll) = frame.pose(&from);
            let mut camera = Camera::new();
            (camera.now, camera.goal, camera.roll) = (pose, pose, roll);
            let to = frame.view(&camera, size);
            assert!((to.eye - from.eye).length() < SAME * LONG, "{k}");
            let (card, _, _) = camera.matrices_from(16.0 / 9.0, RING_NEAR);
            for p in [
                DVec3::ZERO,
                DVec3::new(0.85, 0.0, 0.0),
                DVec3::new(-0.3, 0.6, 0.0),
                DVec3::new(0.1, -0.5, 0.05),
            ] {
                let Some(was) = from.place(frame.place(p)) else {
                    continue;
                };
                let now = to.place(frame.place(p)).unwrap();
                let c = card * p.as_vec3().extend(1.0);
                let on_card = [
                    (c.x / c.w * 0.5 + 0.5) as f64 * 1920.0,
                    (0.5 - c.y / c.w * 0.5) as f64 * 1080.0,
                ];
                for i in 0..2 {
                    assert!((was[i] - now[i]).abs() < 0.01, "{k}: {was:?} {now:?}");
                    assert!(
                        (was[i] - on_card[i]).abs() < 0.05,
                        "{k}: {was:?} {on_card:?}"
                    );
                }
                // The same depth, or a moon's orbit would come through the moon.
                let depth = NEAR / was[2];
                assert!(((c.z / c.w) as f64 / depth - 1.0).abs() < 1e-3);
            }
        }
    }
}
