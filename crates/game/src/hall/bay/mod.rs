//! The great hall: the launch bay of the embassy's entry vehicle (sim::places::bay, seed 2), drawn from its part graph.
//! Each part is built by its role (`parts`), each walkway from the sim's own walks (`walks`), and the fixed views of
//! the look test are found from the parts (`views`). Every surface takes one of a few materials (`Surf`): the big forms
//! satin and near-black, smooth and sharp edged; the room's walls a single inward skin (so the game's camera may stand
//! behind one and look through); the robots' additions rougher and warmer; lights brighter than white so they bloom.
//!
//! Meshes are merged per part and material (a few hundred draws, each culled on its own). The bay is built in its own
//! frame and placed in the world at `Bay::origin` (the control balcony's floor at y = 0, where every fighter starts).
//!
//! SOLUS, the ship's defence mind, was built to keep the mission safe; it decided to exterminate the aliens and converts
//! everything meant for contact into war machinery. The launch froze when it turned, and the bay has been in disarray
//! for centuries since.

pub mod mesh;
pub mod parts;
pub mod views;
pub mod walks;

use super::{Beam, PlacePart, PlateMaterial};
use bevy::{
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    material::OpaqueRendererMethod,
    pbr::ExtendedMaterial,
    prelude::*,
};
use mesh::M;
use parts::{F, v};
use sim::places::bay::{BAY, Bay, Job, ROOF};
use std::collections::BTreeMap;

/// What a surface is made of, and so how it takes light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Surf {
    /// the nave's walls: one inward skin, dark slate
    Wall,
    /// the ship's frames and the roof
    Rib,
    /// pale structure: piers, the collar's frame, the balcony's canopy
    Pale,
    /// the balcony's and terraces' bodies: pale, one-sided (they reach into the wall, and a camera behind the wall
    /// looks through them)
    Shelf,
    /// near-black machinery
    Dark,
    /// the vehicle's satin hull
    Vessel,
    /// the shield's face, scorched near-black and matte
    Scorch,
    /// the nave's floor plates
    Floor,
    /// the walkways' plates
    Deck,
    /// what the robots built: rougher, warmer, boxy
    Adapt,
    /// thin polished metal: rails, rims
    Metal,
    /// thin dark things with no glint: cables, conduits, rail bars, chords (a thin satin line catching the bright haze
    /// reads as a glowing one-pixel line and shimmers)
    Matte,
    /// the coils' light rings: cool white
    Glow,
    /// faint violet: what still hums
    Ember,
    /// warm work lamps
    Lamp,
    /// AHIMSA's tiny green
    Green,
    /// SOLUS's tiny red
    Red,
}

impl Surf {
    pub const ALL: [Surf; 17] = [
        Surf::Wall,
        Surf::Rib,
        Surf::Pale,
        Surf::Shelf,
        Surf::Dark,
        Surf::Vessel,
        Surf::Scorch,
        Surf::Floor,
        Surf::Deck,
        Surf::Adapt,
        Surf::Metal,
        Surf::Matte,
        Surf::Glow,
        Surf::Ember,
        Surf::Lamp,
        Surf::Green,
        Surf::Red,
    ];
    pub fn lit(self) -> bool {
        matches!(self, Surf::Glow | Surf::Ember | Surf::Lamp | Surf::Green | Surf::Red)
    }
    /// Its vertex colour: linear; lights brighter than white.
    pub fn colour(self) -> [f32; 4] {
        let hex = match self {
            Surf::Glow => return [1.7, 1.8, 2.5, 1.0],
            Surf::Ember => return [1.0, 0.62, 1.9, 1.0],
            Surf::Lamp => return [2.5, 1.75, 1.05, 1.0],
            Surf::Green => return [0.45, 2.4, 1.0, 1.0],
            // SOLUS's red: a true red, little blue, so neither the bloom nor the haze turns it violet
            Surf::Red => return [1.9, 0.07, 0.05, 1.0],
            Surf::Wall => 0x3d3c38,
            Surf::Rib => 0x34332f,
            Surf::Pale => 0x85827a,
            // the shelves' bodies a darker grey than the piers: a pale lip under a camera looking down read as lit
            // from within
            Surf::Shelf => 0x56585e,
            // the big forms: dark satin metal, light enough that the haze and the reflections read on them
            Surf::Dark => 0x55565a,
            Surf::Vessel => 0x66676d,
            Surf::Scorch => 0x4a4644,
            Surf::Floor => 0x4c4d52,
            // the decks a robot walks: a cool neutral grey
            Surf::Deck => 0x5a5c63,
            // what the robots built: plain grey steel (no warm cast: nothing here should read as wood)
            Surf::Adapt => 0x67686c,
            Surf::Metal => 0x6c6c72,
            Surf::Matte => 0x1d1d1f,
        };
        let c = super::srgb(hex);
        [c.red, c.green, c.blue, 1.0]
    }
    /// Perceptual roughness, metalness, reflectance, plating mode (plate.wesl), double-sided.
    fn takes(self) -> (f32, f32, f32, u32, bool) {
        match self {
            Surf::Wall => (0.55, 0.05, 1.0, 0, false),
            Surf::Rib => (0.45, 0.1, 1.2, 0, true),
            Surf::Pale => (0.42, 0.05, 1.3, 0, true),
            Surf::Shelf => (0.42, 0.05, 1.3, 0, false),
            // satin: the sheen comes from the environment (no screen-space reflections in the hall); the weathering
            // (vertex wear, plate.wesl) dulls the sooted and dusty parts
            Surf::Dark => (0.38, 0.6, 1.2, 0, true),
            Surf::Vessel => (0.28, 0.75, 1.4, 0, true),
            Surf::Scorch => (0.4, 0.5, 1.0, 0, true),
            Surf::Floor => (0.55, 0.35, 1.0, 3, true),
            Surf::Deck => (0.5, 0.35, 1.0, 3, true),
            Surf::Adapt => (0.6, 0.25, 0.8, 0, true),
            // brushed, not mirror: thin polished rails catching the bright haze read as glowing lines across the hall
            Surf::Metal => (0.42, 0.8, 1.0, 2, true),
            Surf::Matte => (0.9, 0.0, 0.3, 2, true),
            _ => (0.5, 0.0, 0.5, 2, true),
        }
    }
}

/// What the bay's builders add to: a mesh per part and material, and the lamps.
pub struct Ctx<'a> {
    pub bay: &'a Bay,
    pub f: &'a F,
    /// the part (or walk) being built: its meshes are its own
    pub chunk: u32,
    pub out: BTreeMap<(u32, Surf), M>,
    pub lamps: Vec<Lamp>,
}

impl Ctx<'_> {
    pub fn t(&mut self, s: Surf) -> &mut M {
        self.out.entry((self.chunk, s)).or_insert_with(|| M::new(s.colour()))
    }
}

/// A point light: where, colour, lumens, range.
pub type Lamp = (Vec3, [f32; 3], f32, f32);

/// The first chunk of the walks (parts are numbered from 0).
pub const WALKS: u32 = 10_000;

/// Every mesh of the bay, in its own frame, and its lamps.
pub fn build(bay: &Bay) -> (BTreeMap<(u32, Surf), M>, Vec<Lamp>) {
    let f = F::new(bay.frame());
    let mut ctx = Ctx { bay, f: &f, chunk: 0, out: BTreeMap::new(), lamps: Vec::new() };
    ctx.parts();
    ctx.walks();
    (ctx.out, ctx.lamps)
}

/// Where the haze's bright core sits (the world), its radius across and up: the open air before the bore's mouth.
pub fn core(bay: &Bay) -> (Vec3, f32, f32) {
    let Job::Tunnel { mouth, dir, r } = bay.g.parts[bay.tunnel].job else { unreachable!() };
    let (mouth, dir) = (v(mouth), v(dir));
    let c = mouth - mesh::flat(dir) * (r as f32 * 0.9) - Vec3::Y * 20.0;
    (c + v(bay.origin), r as f32 * 1.6, r as f32 * 1.8)
}

/// The way the key light comes from (towards it): out of the bore, a little higher.
pub fn key_from(bay: &Bay) -> Vec3 {
    let Job::Tunnel { dir, .. } = bay.g.parts[bay.tunnel].job else { unreachable!() };
    (v(dir) + Vec3::Y * 0.45).normalize()
}

/// Where reflections are captured from (the world): the open air between the balcony and the vehicle.
pub fn eye(bay: &Bay) -> Vec3 {
    let s = v(sim::places::bay::route::start_point(bay));
    let sh = v(bay.frame().shield());
    s.lerp(sh, 0.55) + v(bay.origin)
}

/// Builds the great hall; returns where its reflections are seen from.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    plates: &mut Assets<PlateMaterial>,
    std_mats: &mut Assets<StandardMaterial>,
    off: &super::Off,
) -> Vec3 {
    let t0 = std::time::Instant::now();
    let bay = sim::places::bay::hall();
    let origin = v(bay.origin);
    let (out, lamps) = build(bay);
    // materials: one each
    let mut mats: BTreeMap<Surf, Handle<PlateMaterial>> = BTreeMap::new();
    for s in Surf::ALL {
        if s.lit() {
            continue;
        }
        let (rough, metal, refl, mode, double) = s.takes();
        mats.insert(
            s,
            plates.add(ExtendedMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    perceptual_roughness: rough,
                    metallic: metal,
                    reflectance: 0.5 * refl,
                    double_sided: double,
                    cull_mode: if double { None } else { Some(bevy::render::render_resource::Face::Back) },
                    opaque_render_method: OpaqueRendererMethod::Deferred,
                    ..default()
                },
                extension: super::Plate {
                    settings: super::PlateSettings { mode, strength: 0.8, cut: 0.0, _b: 0.0 },
                    cuts: false,
                },
            }),
        );
    }
    // lights: their own colour, brighter than white, drawn forward; unlit colour skips the exposure, so it takes the
    // lift by hand
    let glow = std_mats.add(StandardMaterial {
        base_color: Color::linear_rgb(super::look::LIFT, super::look::LIFT, super::look::LIFT),
        unlit: true,
        double_sided: true,
        cull_mode: None,
        opaque_render_method: OpaqueRendererMethod::Forward,
        ..default()
    });
    let mut tris = 0;
    let mut draws = 0;
    let nave = bay.first(|j| matches!(j, Job::Nave)).unwrap_or(0) as u32;
    let canopy = bay.first(|j| matches!(j, Job::Balcony { .. })).map_or(u32::MAX, |i| i as u32);
    // the balcony's deck takes no shadows: under its canopy, indoors, the key light's far shadows made a hard sunlit
    // patch on it
    let deck = bay
        .walks
        .iter()
        .position(|w| w.kind == sim::places::bay::WalkKind::Balcony)
        .map_or(u32::MAX, |i| WALKS + i as u32);
    for ((chunk, s), m) in out {
        if m.is_empty() {
            continue;
        }
        tris += m.triangles();
        draws += 1;
        let mut e = commands.spawn((
            Mesh3d(meshes.add(m.mesh())),
            Transform::from_translation(origin),
            Name::new(format!("bay {chunk} {s:?}")),
            PlacePart,
        ));
        if s.lit() {
            e.insert((MeshMaterial3d(glow.clone()), NotShadowCaster));
        } else {
            e.insert(MeshMaterial3d(mats[&s].clone()));
            // the room itself casts no shadow: the key light comes in through the bore and reaches the whole nave
            // nor does the balcony's canopy: no hard sunlit patch on a deck indoors
            if chunk == nave || chunk == canopy {
                e.insert(NotShadowCaster);
            }
            if chunk == deck || chunk == canopy {
                e.insert(bevy::light::NotShadowReceiver);
            }
        }
    }
    // the working lamps: no shadows, short reach
    for (at, c, lumens, range) in &lamps {
        commands.spawn((
            PointLight {
                color: Color::linear_rgb(c[0], c[1], c[2]),
                intensity: *lumens,
                range: *range,
                radius: 0.3,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(*at + origin),
            PlacePart,
        ));
    }
    // the key: daylight of the world outside down the bore, cool and bright, with shadows
    let key = key_from(bay);
    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(0xf4, 0xf0, 0xff),
            illuminance: 1700.0,
            shadow_maps_enabled: off.on("shadows"),
            ..default()
        },
        Transform::from_translation(key).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.5,
            first_cascade_far_bound: 40.0,
            maximum_distance: 480.0,
            overlap_proportion: 0.2,
        }
        .build(),
        PlacePart,
    ));
    // a soft fill from the roof's light, no shadows, so the undersides are not black holes
    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(0xd4, 0xd4, 0xdc),
            illuminance: 680.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(Vec3::new(0.3, 1.0, 0.4)).looking_at(Vec3::ZERO, Vec3::Y),
        PlacePart,
    ));
    if off.on("shafts") {
        let (bx, beams) = beams(bay);
        super::spawn_shafts(commands, images, bx, &beams);
    }
    info!(
        "great hall built in {:.0} ms: {} parts, {} walks, {draws} meshes, {tris} triangles, {} lamps",
        t0.elapsed().as_secs_f64() * 1000.0,
        bay.g.parts.len(),
        bay.walks.len(),
        lamps.len()
    );
    eye(bay)
}

/// The light shafts (in the world): the daylight down the bore into the nave, and through the roof where a frame broke.
pub fn beams(bay: &Bay) -> ((Vec3, Vec3), Vec<Beam>) {
    let o = v(bay.origin);
    let Job::Tunnel { mouth, dir, r } = bay.g.parts[bay.tunnel].job else { unreachable!() };
    let (mouth, dir, r) = (v(mouth), v(dir), r as f32);
    let mut beams = Vec::new();
    // down the bore: wide and shallow, from inside the mouth, falling into the nave
    let down = (-dir - Vec3::Y * 0.12).normalize();
    let x = down.cross(Vec3::Y).normalize();
    let z = x.cross(down).normalize();
    beams.push(Beam { top: mouth + dir * 30.0 + Vec3::Y * (r * 0.3) + o, down, len: 420.0, x, z, hx: r * 0.5, hz: r * 0.26, alpha: 0.022 });
    // through the roof where a frame broke and took plates with it
    for p in &bay.g.parts {
        if let (Job::Frame { z: fz }, sim::places::bay::State::Broken) = (&p.job, p.state) {
            let top = Vec3::new(bay.nave.c.x as f32 - 18.0, ROOF as f32 - 2.0, *fz as f32 + 6.0) + o;
            let down = (Vec3::new(0.12, -1.0, -0.22)).normalize();
            let x = down.cross(Vec3::Z).normalize();
            let z = x.cross(down).normalize();
            beams.push(Beam { top, down, len: (ROOF - BAY) as f32 * 1.02, x, z, hx: 13.0, hz: 6.0, alpha: 0.045 });
            beams.push(Beam {
                top: top + Vec3::new(26.0, 0.0, -9.0),
                down,
                len: (ROOF - BAY) as f32 * 0.9,
                x,
                z,
                hx: 5.0,
                hz: 3.0,
                alpha: 0.035,
            });
            break;
        }
    }
    // the fog's box: round the nave
    let (ra, rb) = (bay.nave.ra as f32, bay.nave.rb as f32);
    let (ax, ay) = (v(bay.nave.ax), v(bay.nave.ay));
    let half = Vec3::new(
        ax.x.abs() * ra + ay.x.abs() * rb + 10.0,
        (ROOF - BAY) as f32 * 0.5 + 5.0,
        ax.z.abs() * ra + ay.z.abs() * rb + 10.0,
    );
    let centre = Vec3::new(bay.nave.c.x as f32, (ROOF + BAY) as f32 * 0.5, bay.nave.c.z as f32) + o;
    ((centre, half * 2.0), beams)
}

#[cfg(test)]
mod tests {
    /// Prints where two walks' floors lie in one plane over each other (their plates would fight in the depth buffer).
    #[test]
    #[ignore]
    fn walk_overlaps() {
        use sim::places::bay::WalkKind;
        let bay = sim::places::hall::bay();
        let ws = &bay.walks;
        for (i, a) in ws.iter().enumerate() {
            if a.kind == WalkKind::Floor {
                continue;
            }
            for (j, b) in ws.iter().enumerate().skip(i + 1) {
                if b.kind == WalkKind::Floor {
                    continue;
                }
                let mut n = 0;
                for k in 0..a.pts.len() {
                    for f in 0..=8 {
                        let u = a.lo[k] + (a.hi[k] - a.lo[k]) * f as f64 / 8.0;
                        let p = a.pts[k] + a.left(k.min(a.pts.len() - 2)) * u;
                        let probe = sim::math::V3::new(p.x, p.y + 0.5, p.z);
                        if let (Some(ta), Some(tb)) = (a.top_at(probe), b.top_at(probe))
                            && (ta - tb).abs() < 0.3
                        {
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    println!("walk {i} {:?} and {j} {:?}: {n} points level over each other", a.kind, b.kind);
                }
            }
        }
    }

    /// Prints the longest triangle edge of each mesh: a thin strip hundreds of metres long is a stray.
    #[test]
    #[ignore]
    fn long_strips() {
        let bay = sim::places::hall::bay();
        let (out, _) = super::build(bay);
        for ((chunk, s), m) in &out {
            let (l, a, b) = m.longest();
            if l > 60.0 || (matches!(s, super::Surf::Glow | super::Surf::Metal | super::Surf::Ember) && l > 8.0) {
                println!("{chunk} {s:?} {l:.0} m  {a:.0} -> {b:.0}");
            }
        }
    }
}
