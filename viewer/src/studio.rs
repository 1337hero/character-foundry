use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

fn cube(width: u32, data: &[u8]) -> Image {
    assert_eq!(data.len(), (width * width * 6 * 8) as usize);
    let mut image = Image::new(
        Extent3d { width, height: width, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data.to_vec(),
        TextureFormat::Rgba16Float,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}

pub fn cubemap() -> Image {
    cube(128, include_bytes!("../studio/reflection.rgba16f"))
}

pub fn irradiance() -> Image {
    cube(32, include_bytes!("../studio/irradiance.rgba16f"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use half::f16;

    #[test]
    fn maps_have_six_finite_faces() {
        for image in [cubemap(), irradiance()] {
            assert_eq!(image.texture_descriptor.size.depth_or_array_layers, 6);
            for pixel in image.data.unwrap().chunks_exact(8) {
                assert!(f16::from_le_bytes([pixel[0], pixel[1]]).is_finite());
                assert_eq!(pixel[6..], f16::ONE.to_le_bytes());
            }
        }
    }
}
