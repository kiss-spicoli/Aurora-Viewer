//! `AURORA_DEMO_MY_LIGHTS`: My Lights around our avatar at dusk
//! (`world::my_lights`).
//!
//! - `1`: a key spot front left aimed at the head, a rim point light behind
//!   the chest, and a fixed spot on the ground through a patterned texture;
//! - `only`: the same with Only My Lights (no prim or worn light; with
//!   `AURORA_DEMO_PROJECTOR` its lights go dark);
//! - `off`: the master switch off, the image without them, to compare.
//!
//! The lights are set for the session only: nothing is saved to the
//! account's `my_lights.json`, nor to the shared settings.

use super::*;
use crate::world::my_lights::{MyLight, MyLights, Placement, Spot};

/// The frame the lights are set on, once the avatar stands on the plaza.
pub const FRAME: u64 = 300;

/// The scenario's mode, when it is on.
pub fn mode() -> Option<String> {
    std::env::var("AURORA_DEMO_MY_LIGHTS").ok().filter(|m| !m.is_empty() && m != "0")
}

/// A low sun behind the camera's left, so the scene is dim enough for the
/// lights to read (the sky keeps its own sun; `AURORA_DEMO_SUN` wins).
pub fn sun() -> Option<Vec3> {
    mode().map(|_| {
        let (azimuth, elevation) = (200f32.to_radians(), 3f32.to_radians());
        Vec3::new(elevation.cos() * azimuth.cos(), elevation.cos() * azimuth.sin(), elevation.sin())
    })
}

/// The scenario's lights around an avatar standing at `at`, turned `yaw`
/// (radians, 0 facing east), in the region `region` named `name`, whose
/// corner is at `origin` (global metres), on `grid`.
pub fn lights(mode: &str, at: Vec3, yaw: f32, region: u64, name: &str, origin: (u32, u32), grid: &str) -> MyLights {
    let key = MyLight {
        name: "Key".to_owned(),
        color: [1.0, 0.92, 0.8],
        radius: 6.0,
        falloff: 0.6,
        boost: 1.5,
        placement: Placement::Follow {
            joint: "mChest".to_owned(),
            distance: 1.6,
            height: 0.6,
            azimuth: 35.0,
        },
        spot: Some(Spot {
            aim_joint: "mHead".to_owned(),
            fov: 0.9,
            ..Spot::default()
        }),
        ..MyLight::default()
    };
    let rim = MyLight {
        name: "Rim".to_owned(),
        color: [0.55, 0.7, 1.0],
        radius: 3.0,
        falloff: 0.8,
        boost: 2.0,
        placement: Placement::Follow {
            joint: "mChest".to_owned(),
            distance: 0.8,
            height: 0.3,
            azimuth: 180.0,
        },
        ..MyLight::default()
    };
    // 2 m in front of the avatar, 3 m up, pointing straight down
    let front = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
    let spot_at = at + front * 2.0 + Vec3::Z * 3.0;
    let floor = MyLight {
        name: "Floor".to_owned(),
        color: [1.0, 0.75, 0.5],
        radius: 6.0,
        placement: Placement::Fixed {
            region,
            region_name: name.to_owned(),
            grid: grid.to_owned(),
            base: [
                f64::from(origin.0) + f64::from(spot_at.x),
                f64::from(origin.1) + f64::from(spot_at.y),
                f64::from(spot_at.z),
            ],
            offset: [0.0; 3],
        },
        spot: Some(Spot {
            texture: Some(TEX_PROJECTED),
            fov: 1.2,
            ambiance: 0.1,
            aim_fixed: true,
            aim_heading: 0.0,
            aim_elevation: -90.0,
            ..Spot::default()
        }),
        ..MyLight::default()
    };
    MyLights {
        master: mode != "off",
        only_mine: mode == "only",
        beacons: false,
        lights: vec![key, rim, floor],
    }
}

/// The camera: 4 m in front of the avatar, a little above its head, so the
/// key's side, the rim and the floor spot are all in view.
pub fn view(at: Vec3, yaw: f32) -> (Vec3, Vec3) {
    let front = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
    let side = Vec3::new(-yaw.sin(), yaw.cos(), 0.0);
    (at + front * 4.5 + side * 1.0 + Vec3::Z * 1.2, at + front * 1.0 + Vec3::Z * 0.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scenario_has_its_three_lights_and_its_modes() {
        let make = |mode| lights(mode, Vec3::new(128.0, 128.0, 22.0), 0.0, 7, "Plaza", (256_000, 256_000), "");
        let on = make("1");
        assert!(on.master && !on.only_mine);
        assert_eq!(on.lights.len(), 3);
        assert!(on.lights.iter().all(MyLight::lit));
        // the floor spot is fixed with a fixed aim, the key spot follows
        assert_eq!(on.lights[2].fixed_aim(), Some((0.0, -90.0)));
        assert_eq!(on.lights[0].fixed_aim(), None);
        let Placement::Fixed { base, .. } = &on.lights[2].placement else {
            panic!("the floor spot is fixed");
        };
        assert_eq!(*base, [256_130.0, 256_128.0, 25.0]);
        assert!(make("only").only_mine);
        assert!(!make("off").master);
    }
}
