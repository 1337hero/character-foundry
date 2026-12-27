use bevy::prelude::*;

const GIVE: f32 = 0.25;

pub struct SkinGrid {
    size: UVec3,
    low: Vec3,
    cell: f32,
    distance: Vec<f32>,
}

impl SkinGrid {
    pub fn read_pair(bytes: &[u8]) -> [Self; 2] {
        let mut words = bytes.as_chunks::<4>().0.iter().copied();
        let grids = std::array::from_fn(|_| {
            let mut word = || words.next().expect("skin_sdf.bin is cut short");
            let size = UVec3::from_array(std::array::from_fn(|_| u32::from_le_bytes(word())));
            let low = Vec3::from_array(std::array::from_fn(|_| f32::from_le_bytes(word())));
            let cell = f32::from_le_bytes(word());
            let distance = (0..size.element_product()).map(|_| f32::from_le_bytes(word())).collect();
            Self { size, low, cell, distance }
        });
        assert!(words.next().is_none(), "skin_sdf.bin has trailing data");
        grids
    }

    pub fn distance(&self, at: Vec3) -> Option<f32> {
        let place = (at - self.low) / self.cell;
        if place.min_element() < 0.0 || place.cmpge(self.size.as_vec3() - 1.0).any() {
            return None;
        }
        let base = place.as_uvec3();
        let part = place - base.as_vec3();
        let value = |x: u32, y: u32, z: u32| self.distance[(((base.x + x) * self.size.y + base.y + y) * self.size.z + base.z + z) as usize];
        let along_z = |x, y| value(x, y, 0).lerp(value(x, y, 1), part.z);
        let along_y = |x| along_z(x, 0).lerp(along_z(x, 1), part.y);
        Some(along_y(0).lerp(along_y(1), part.x))
    }

    pub fn push(&self, at: Vec3, clearance: f32) -> Option<Vec3> {
        let distance = self.distance(at)?;
        if distance >= clearance {
            return None;
        }
        let slope = |axis: Vec3| {
            let step = axis * self.cell;
            Some(self.distance(at + step)? - self.distance(at - step)?)
        };
        let out = Vec3::new(slope(Vec3::X)?, slope(Vec3::Y)?, slope(Vec3::Z)?).try_normalize()?;
        Some(out * ((clearance - distance) * GIVE).min(0.004))
    }
}
