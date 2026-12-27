use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};

pub fn build(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    for event in events.read() {
        let AssetEvent::Added { id } = event else { continue };
        let Some(image) = images.get(*id) else { continue };
        if image.texture_descriptor.usage.contains(TextureUsages::RENDER_ATTACHMENT) {
            continue;
        }
        let size = image.texture_descriptor.size;
        let srgb = match image.texture_descriptor.format {
            TextureFormat::Rgba8UnormSrgb => true,
            TextureFormat::Rgba8Unorm => false,
            _ => continue,
        };
        if size.width < 1024 || size.width != size.height || !size.width.is_power_of_two() || image.texture_descriptor.mip_level_count > 1 {
            continue;
        }
        let Some(mut image) = images.get_mut(*id) else { continue };
        let Some(bytes) = image.data.as_mut() else { continue };
        let (mut width, mut start, mut levels) = (size.width as usize, 0, 1);
        while width > 1 {
            let next = bytes.len();
            let smaller = halve(&bytes[start..], width, if srgb { 2.2 } else { 1.0 });
            bytes.extend(smaller);
            (width, start, levels) = (width / 2, next, levels + 1);
        }
        image.texture_descriptor.mip_level_count = levels;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: 8,
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..default()
        });
    }
}

fn halve(pixels: &[u8], width: usize, gamma: f32) -> Vec<u8> {
    let linear: [f32; 256] = std::array::from_fn(|value| (value as f32 / 255.0).powf(gamma));
    let half = width / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            let at = (y * 2 * width + x * 2) * 4;
            for channel in 0..4 {
                let sum: f32 = [0, 4, width * 4, width * 4 + 4].iter().map(|offset| linear[usize::from(pixels[at + offset + channel])]).sum();
                out.push(((sum / 4.0).powf(gamma.recip()) * 255.0).round() as u8);
            }
        }
    }
    out
}
