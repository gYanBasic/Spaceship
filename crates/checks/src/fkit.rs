//! Small helpers the fighter's checks share: JS rounding, and tallies printed the way JSON.stringify printed the JS
//! objects (keys in the order they first appeared).
use sim::math::V3;
use sim::{Cfg, Sim};

/// JS Math.round: halves go up, also below zero.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Counts by name, in first-seen order (a JS object used as a counter).
#[derive(Clone, Debug, Default)]
pub struct Tally(pub Vec<(String, f64)>);

impl Tally {
    pub fn add(&mut self, k: &str, n: f64) {
        match self.0.iter_mut().find(|(n0, _)| n0 == k) {
            Some(e) => e.1 += n,
            None => self.0.push((k.to_string(), n)),
        }
    }
    /// Keeps the larger value (JS `o[k] = Math.max(o[k] || 0, v)`).
    pub fn max(&mut self, k: &str, v: f64) {
        match self.0.iter_mut().find(|(n0, _)| n0 == k) {
            Some(e) => e.1 = e.1.max(v),
            None => self.0.push((k.to_string(), v.max(0.0))),
        }
    }
    pub fn get(&self, k: &str) -> f64 {
        self.0.iter().find(|(n, _)| n == k).map_or(0.0, |e| e.1)
    }
    pub fn sum(&self) -> f64 {
        self.0.iter().fold(0.0, |a, e| a + e.1)
    }
    /// `{"a":1,"b":2.5}`
    pub fn json(&self) -> String {
        let body: Vec<String> = self.0.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        format!("{{{}}}", body.join(","))
    }
}

/// A Sim with these settings and the rest at their defaults.
pub fn sim(f: impl FnOnce(&mut Cfg)) -> Sim {
    let mut c = Cfg::default();
    f(&mut c);
    Sim::new(c)
}

/// steer with only the walk and the aim (the JS `s.steer(wish, aim)`).
pub fn steer(s: &mut Sim, wish: V3, aim: V3) {
    s.steer(wish, aim, false, false, None, None);
}

/// Moves the bound fighter's root by hand (the JS `F.root.setTranslation`).
pub fn put_root(s: &mut Sim, x: f64, y: f64, z: f64) {
    let root = s.f().root;
    s.world.bodies[root].set_translation(V3::new(x, y, z).r(), true);
}
/// The bound fighter's root height (JS `F.root.translation().y`).
pub fn root_y(s: &Sim) -> f64 {
    V3::from(s.world.bodies[s.f().root].translation()).y
}
