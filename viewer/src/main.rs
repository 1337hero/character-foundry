mod studio;
mod headset;
mod mips;
mod remote;
mod skin;
mod swing;

use std::f32::consts::PI;

use bevy::camera::{Exposure, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::GltfMaterialName;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::mesh::morph::MorphWeights;
use bevy::light::{EnvironmentMapLight, GeneratedEnvironmentMapLight};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../characters/vera/assets");

fn default_head() -> String {
    std::env::current_exe().ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("characters/vera/assets")))
        .filter(|dir| dir.is_dir())
        .map_or_else(|| DEMO.to_owned(), |dir| dir.to_string_lossy().into_owned())
}

fn local_model(version: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../out")
        .join(version).to_string_lossy().into_owned()
}

const EXPRESSIONS: [&str; 4] = ["neutral", "blink", "smile", "jaw"];
const ANGLES: [f32; 4] = [0.0, 38.0, 80.0, 180.0];
const EV100: f32 = -1.321_928;
const FRAMES_PER_SHOT: u32 = 40;
const WARMUP_FRAMES: u32 = 240;

#[derive(Resource)]
struct Options {
    head: String,
    portrait_skin: bool,
    skin_gain: [f32; 3],
    photo: Option<String>,
    studio: bool,
    vr: bool,
    bald: bool,
    hold: usize,
    swing: Option<String>,
    toward: Vec3,
    shots: Option<String>,
}

impl Options {
    fn portrait(&self) -> bool {
        self.photo.is_none() && !self.studio && self.portrait_skin
    }

}

#[derive(Resource)]
struct Pose {
    yaw: f32,
    pitch: f32,
    distance: f32,
    expression: usize,
}

fn main() -> AppExit {
    let mut args = std::env::args().skip(1);
    let head = std::env::var("VERA_HEAD_DIR").unwrap_or_else(|_| default_head());
    let mut options = Options { head, portrait_skin: false, skin_gain: [1.195_404_3, 1.083_461_4, 1.024_370_3], photo: None, studio: false, vr: false, bald: false, hold: 0, swing: None, toward: Vec3::Y * 1.1, shots: None };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--v3" => options.head = local_model("v3"),
            "--original" => options.head = local_model("head"),
            "--studio" => options.studio = true,
            "--vr" => options.vr = true,
            "--photo" => options.photo = args.next(),
            "--bald" => options.bald = true,
            "--hold" | "--express" => {
                let name = args.next().unwrap_or_default();
                let Some(expression) = EXPRESSIONS.iter().position(|known| *known == name) else {
                    eprintln!("Pick an expression: {}", EXPRESSIONS.join(", "));
                    return AppExit::error();
                };
                if arg == "--hold" {
                    options.hold = expression;
                } else if remote::send(&remote::address(), expression).is_ok() {
                    return AppExit::Success;
                } else {
                    eprintln!("Vera isn't open. Start foundry-viewer first.");
                    return AppExit::error();
                }
            }
            "--swing" => options.swing = args.next(),
            "--toward" => {
                let text = args.next().unwrap_or_default();
                let degrees: Vec<f32> = text.split(',').filter_map(|part| part.parse().ok()).collect();
                let [turn, nod, tilt] = degrees[..] else {
                    eprintln!("--toward takes turn,nod,tilt in degrees, like 0,15,-10");
                    return AppExit::error();
                };
                options.toward = Vec3::new(nod, turn, tilt).map(f32::to_radians);
            }
            "--shots" => options.shots = args.next(),
            other => panic!("unexpected argument {other}"),
        }
    }
    let directory = std::path::Path::new(&options.head);
    for name in ["vera.glb", "vera_hair.glb", "skin_sdf.bin", "camera.txt"] {
        if !directory.join(name).is_file() {
            eprintln!("Missing {}. Choose a complete model with VERA_HEAD_DIR.", directory.join(name).display());
            return AppExit::error();
        }
    }
    options.portrait_skin = directory.join("skin_orm.png").is_file();
    let gain = directory.join("skin_gain.txt");
    if gain.is_file() {
        let text = std::fs::read_to_string(gain).expect("read skin_gain.txt");
        options.skin_gain = text.trim().split(',')
            .map(|x| x.trim().parse::<f32>().expect("numeric skin gain"))
            .collect::<Vec<_>>().try_into().expect("three RGB gains");
    }
    options.head = directory.canonicalize().expect("model directory").to_string_lossy().into_owned();
    let hidden = options.photo.is_some() || options.shots.is_some() || options.swing.is_some();
    let vr = options.vr;
    let portrait = options.portrait();
    let background = if portrait { Color::srgb_u8(238, 229, 220) } else { Color::srgb_u8(27, 29, 38) };
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(AssetPlugin { file_path: options.head.clone(), ..default() })
        .set(WindowPlugin {
            primary_window: Some(Window { title: "Character Foundry · Vera".into(), resolution: (1000, 1000).into(), visible: !hidden, focused: !hidden, ..default() }),
            ..default()
        });
    if vr {
        app.add_plugins((bevy_mod_openxr::add_xr_plugins(plugins), headset::plugin));
    } else {
        app.add_plugins(plugins);
    }
    app.insert_resource(bevy::winit::WinitSettings::continuous())
        .insert_resource(Pose { yaw: 0.0, pitch: if portrait { 0.115 } else { 0.0 }, distance: if portrait { 0.74 } else { 0.62 }, expression: options.hold })
        .insert_resource(options)
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 4096 })
        .insert_resource(ClearColor(background))
        .add_systems(Startup, setup)
        .add_systems(Update, ((control, shoot, apply, match_photo).chain(), light_camera, configure_materials, mips::build, fold_cheeks.after(apply),
            (remember_rig, turn_vera, pose_rig, find_hair.run_if(not(resource_exists::<HairSwing>)), swing_hair.run_if(resource_exists::<HairSwing>)).chain()));
    if !hidden {
        match remote::Remote::open(&remote::address()) {
            Ok(remote) => { app.insert_resource(remote).add_systems(Update, remote::listen.before(apply)); }
            Err(error) => eprintln!("--express won't reach this window: {error}"),
        }
    }
    app.run()
}

#[derive(Component, Default)]
struct Vera {
    goal: Vec3,
    eyes: Turning,
    head: Turning,
    shoulders: Turning,
    looking_around: bool,
    clock: f32,
    nodding: Option<f32>,
}

#[derive(Default)]
struct Turning {
    angle: Vec3,
    speed: Vec3,
}

impl Turning {
    fn toward(&mut self, goal: Vec3, quickness: f32, seconds: f32) {
        let pull = (goal - self.angle) * quickness * quickness - self.speed * 2.0 * quickness;
        self.speed += pull * seconds;
        self.angle += self.speed * seconds;
    }
}

const FARTHEST_LOOK: (Vec3, Vec3) = (Vec3::new(-0.3, -1.15, -0.3), Vec3::new(0.35, 1.15, 0.3));
const FARTHEST_GLANCE: Vec3 = Vec3::new(0.2, 0.32, 0.0);
const NOD_SECONDS: f32 = 1.3;
const NOD_DEPTH: f32 = 0.42;
const SHOULDER_SHARE: f32 = 0.12;

impl Vera {
    fn turn(&mut self, seconds: f32) {
        self.goal = self.goal.clamp(FARTHEST_LOOK.0, FARTHEST_LOOK.1);
        self.nodding = self.nodding.map(|at| at + seconds).filter(|&at| at < NOD_SECONDS);
        let nod = self.nodding.map_or(0.0, |at| NOD_DEPTH * (at / NOD_SECONDS * 2.0 * PI).sin().powi(2) * (1.0 - 0.5 * at / NOD_SECONDS));
        self.eyes.toward(self.goal, 28.0, seconds);
        self.head.toward(self.goal + Vec3::X * nod, 8.0, seconds);
        self.shoulders.toward(Vec3::Y * self.goal.y * SHOULDER_SHARE, 4.0, seconds);
    }

    fn stance(&self) -> swing::Stance {
        swing::Stance {
            shoulders: Transform::from_rotation(Quat::from_rotation_y(self.shoulders.angle.y)),
            head: self.head.angle - self.shoulders.angle,
        }
    }

    fn glance(&self) -> Vec3 {
        (self.eyes.angle - self.head.angle).clamp(-FARTHEST_GLANCE, FARTHEST_GLANCE)
    }
}

fn pose_rig(vera: Single<&Vera>, mut bones: Query<(&Name, &mut Transform, &RigRest)>) {
    let stance = vera.stance();
    for (name, mut transform, rest) in &mut bones {
        let (share, glance) = match name.as_str() {
            "rig_neck" => (0.5, Vec3::ZERO),
            "rig_head" => (1.0, Vec3::ZERO),
            "rig_left_eye" | "rig_right_eye" => (1.0, vera.glance()),
            _ => continue,
        };
        let follow = stance.follow(share);
        transform.translation = follow * rest.0;
        transform.rotation = follow.rotation * Quat::from_euler(EulerRot::YXZ, glance.y, glance.x, 0.0);
    }
}

const SWING_SHOTS: [f32; 6] = [0.0, 0.12, 0.25, 0.4, 0.7, 3.0];

fn turn_vera(vera: Single<(&mut Vera, &mut Transform)>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, options: Res<Options>, target: Option<Res<PhotoTarget>>,
    mut commands: Commands, mut taken: Local<usize>, mut frame: Local<u32>, mut exit: MessageWriter<AppExit>) {
    let (mut vera, mut transform) = vera.into_inner();
    let mut seconds = time.delta_secs().min(0.05);
    if let (Some(dir), Some(target)) = (&options.swing, target) {
        *frame += 1;
        seconds = 1.0 / 72.0;
        if *frame > WARMUP_FRAMES {
            vera.clock += seconds;
            vera.goal = options.toward;
            if let Some(&at) = SWING_SHOTS.get(*taken) {
                if vera.clock >= at {
                    commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(format!("{dir}/swing_{}.png", *taken)));
                    *taken += 1;
                }
            } else if vera.clock > 4.0 {
                exit.write(AppExit::Success);
            }
        }
    } else if options.photo.is_none() && options.shots.is_none() {
        if keys.just_pressed(KeyCode::KeyT) {
            vera.looking_around = !vera.looking_around;
            vera.clock = 0.0;
        }
        if keys.just_pressed(KeyCode::KeyN) {
            vera.nodding = Some(0.0);
        }
        for (key, way) in [(KeyCode::ArrowLeft, Vec3::Y * -0.8), (KeyCode::ArrowRight, Vec3::Y * 0.8), (KeyCode::ArrowUp, Vec3::X * -0.15), (KeyCode::ArrowDown, Vec3::X * 0.15),
            (KeyCode::KeyQ, Vec3::Z * 0.15), (KeyCode::KeyE, Vec3::Z * -0.15)] {
            if keys.just_pressed(key) {
                vera.looking_around = false;
                vera.goal += way;
            }
        }
        if vera.looking_around {
            vera.clock += seconds;
            let (turn, nod, tilt) = [(0.7, 0.08, 0.06), (-0.5, -0.1, 0.0), (0.0, 0.0, 0.14), (-0.8, 0.1, -0.05), (0.4, 0.0, -0.12)][(vera.clock / 1.8) as usize % 5];
            vera.goal = Vec3::new(nod, turn, tilt);
        }
    }
    vera.turn(seconds);
    *transform = vera.stance().shoulders;
}

#[derive(Resource)]
struct HairSwing {
    joints: Vec<Entity>,
    swing: swing::Swing,
}

#[derive(Component)]
struct RigRest(Vec3);

fn remember_rig(mut commands: Commands, bones: Query<(Entity, &Name, &Transform), Added<Name>>) {
    for (entity, name, transform) in &bones {
        if name.starts_with("rig_") {
            commands.entity(entity).insert(RigRest(transform.translation));
        }
    }
}

fn find_hair(options: Res<Options>, mut commands: Commands, joints: Query<(Entity, &Name, &Transform)>, vera: Single<&Vera>) {
    let chains = |prefix: &str| {
        let mut found: Vec<(usize, usize, Entity, Vec3)> = joints.iter().filter_map(|(entity, name, transform)| {
            let (chain, level) = name.strip_prefix(prefix)?.split_once('_')?;
            Some((chain.parse().ok()?, level.parse().ok()?, entity, transform.translation))
        }).collect();
        found.sort_by_key(|&(chain, level, ..)| (chain, level));
        let rest: Vec<Vec<Vec3>> = found.chunk_by(|a, b| a.0 == b.0).map(|chain| chain.iter().map(|joint| joint.3).collect()).collect();
        (found.into_iter().map(|joint| joint.2).collect::<Vec<_>>(), rest)
    };
    let (mut entities, long) = chains("swing_");
    if long.is_empty() {
        return;
    }
    let (bang_entities, bangs) = chains("bang_");
    entities.extend(bang_entities);
    let skin = skin::SkinGrid::read_pair(&std::fs::read(format!("{}/skin_sdf.bin", options.head)).expect("run rig.py first"));
    commands.insert_resource(HairSwing {
        joints: entities,
        swing: swing::Swing::new(swing::Chains { long, bangs }, skin, vera.stance()),
    });
}

fn swing_hair(mut hair: ResMut<HairSwing>, vera: Single<&Vera>, mut joints: Query<&mut Transform>, time: Res<Time>, options: Res<Options>) {
    let seconds = if options.swing.is_some() { 1.0 / 72.0 } else { time.delta_secs() };
    let stance = vera.stance();
    hair.swing.step(stance, seconds);
    for (index, &joint) in hair.joints.iter().enumerate() {
        if let Ok(mut transform) = joints.get_mut(joint) {
            *transform = hair.swing.local(index, &stance);
        }
    }
}

#[derive(Resource)]
struct PhotoTarget(Handle<Image>);

#[derive(Component)]
struct WindowCamera;

#[derive(Component)]
struct Reflections;

#[derive(Resource)]
struct Irradiance(Handle<Image>);

fn light_camera(mut commands: Commands, irradiance: Res<Irradiance>, reflections: Query<&EnvironmentMapLight, With<Reflections>>,
    cameras: Query<Entity, (With<Camera3d>, Without<EnvironmentMapLight>)>) {
    let Ok(reflections) = reflections.single() else { return };
    for camera in &cameras {
        commands.entity(camera).insert(EnvironmentMapLight { diffuse_map: irradiance.0.clone(), ..reflections.clone() });
    }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, options: Res<Options>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Irradiance(images.add(studio::irradiance())));
    let portrait = options.portrait();
    let intensity = if portrait { 0.125 } else if options.photo.is_some() { 0.24 } else if options.studio { 0.3 } else { 0.12 };
    commands.spawn((Reflections, GeneratedEnvironmentMapLight { environment_map: images.add(studio::cubemap()), intensity, ..default() }));
    let rig = if portrait {
        [(0xffe3d5, 0.50, Vec3::new(-0.52, 0.64, 0.84)),
         (0xffe8df, 0.17, Vec3::new(0.65, 0.26, 0.76)),
         (0xfff7f0, 0.23, Vec3::new(0.35, 0.85, -0.35))]
    } else if options.photo.is_some() {
        [(0xffffff, 0.28, Vec3::new(0.6, 1.6, 3.0)), (0xffffff, 0.18, Vec3::new(-2.0, 1.0, 2.0)), (0xffffff, 0.1, Vec3::new(1.0, 2.5, -3.0))]
    } else if options.studio {
        [(0xffe8c8, 2.2, Vec3::new(1.4, 2.0, 3.0)), (0xbfd4ff, 0.35, Vec3::new(-3.0, 1.5, 1.0)), (0xdfe8ff, 1.1, Vec3::new(-1.0, 2.5, -3.0))]
    } else {
        [(0xc8dcff, 1.3, Vec3::new(1.4, 2.0, 3.0)), (0x80a0ff, 0.3, Vec3::new(-3.0, 1.5, 1.0)), (0xa0e0cc, 0.6, Vec3::new(-1.0, 2.5, -3.0))]
    };
    for (color, illuminance, from) in rig {
        commands.spawn((
            DirectionalLight { color: hex(color), illuminance, shadow_maps_enabled: true, shadow_depth_bias: 0.004, shadow_normal_bias: 0.5, ..default() },
            bevy::light::CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 1.4, ..default() }.build(),
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
    commands.insert_resource(GlobalAmbientLight { color: hex(0x4c7078), brightness: if portrait { 0.10 / PI } else { 0.35 / PI }, ..default() });
    let mut camera = commands.spawn((WindowCamera, Camera3d::default(), Projection::Perspective(PerspectiveProjection { fov: 0.42, near: 0.01, ..default() }),
        if portrait || options.photo.is_some() { Tonemapping::None } else { Tonemapping::AcesFitted }, Msaa::Sample8, Exposure { ev100: EV100 }, Transform::default()));
    if options.photo.is_some() || options.shots.is_some() || options.swing.is_some() {
        let target = images.add(Image::new_target_texture(2048, 2048, TextureFormat::Rgba8UnormSrgb, None));
        camera.insert(RenderTarget::Image(target.clone().into()));
        commands.insert_resource(PhotoTarget(target));
        if options.photo.is_some() {
            commands.insert_resource(ClearColor(Color::srgb_u8(184, 221, 255)));
        }
    }
    let parts: &[&str] = if options.bald { &["vera.glb"] } else { &["vera.glb", "vera_hair.glb"] };
    commands.spawn((Vera::default(), Transform::default(), Visibility::default())).with_children(|vera| {
        for part in parts {
            vera.spawn(WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(part.to_string()))));
        }
    });
}

fn hex(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color::srgb_u8(r, g, b)
}

fn control(mut pose: ResMut<Pose>, buttons: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>, scroll: Res<AccumulatedMouseScroll>, target: Option<Res<PhotoTarget>>) {
    if target.is_some() {
        return;
    }
    if buttons.pressed(MouseButton::Left) {
        pose.yaw -= motion.delta.x * 0.006;
        pose.pitch = (pose.pitch + motion.delta.y * 0.006).clamp(-1.4, 1.4);
    }
    pose.distance = (pose.distance * 0.95f32.powf(scroll.delta.y.clamp(-3.0, 3.0))).clamp(0.18, 2.0);
    if keys.just_pressed(KeyCode::Space) {
        pose.expression = (pose.expression + 1) % EXPRESSIONS.len();
    }
    for (expression, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4].into_iter().enumerate() {
        if keys.just_pressed(key) {
            pose.expression = expression;
        }
    }
}

fn shoot(mut frame: Local<u32>, options: Res<Options>, mut pose: ResMut<Pose>, time: Res<Time<Real>>, target: Option<Res<PhotoTarget>>,
    mut commands: Commands, mut exit: MessageWriter<AppExit>) {
    let (Some(dir), Some(target)) = (&options.shots, target) else { return };
    *frame += 1;
    let Some(since) = frame.checked_sub(WARMUP_FRAMES) else { return };
    let (shot, step) = ((since / FRAMES_PER_SHOT) as usize, since % FRAMES_PER_SHOT);
    if shot >= EXPRESSIONS.len() * ANGLES.len() {
        exit.write(AppExit::Success);
        return;
    }
    pose.expression = shot / ANGLES.len();
    let angle = ANGLES[shot % ANGLES.len()];
    pose.yaw = -angle.to_radians();
    if step == FRAMES_PER_SHOT / 2 {
        info!("shot {shot}: {:.2} ms/frame", time.delta_secs() * 1000.0);
        let path = format!("{dir}/{}_{angle:02}.png", EXPRESSIONS[pose.expression]);
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path));
    }
}

fn fold_cheeks(folds: Query<(&MeshMaterial3d<StandardMaterial>, &GltfMaterialName, &ChildOf)>, smiles: Query<&MorphWeights>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (handle, name, parent) in &folds {
        if name.0 != "smile_folds" {
            continue;
        }
        let Ok(morph) = smiles.get(parent.0) else { continue };
        let smile = morph.weights()[EXPRESSIONS.iter().position(|name| *name == "smile").expect("she can smile") - 1];
        if materials.get(&handle.0).is_some_and(|material| (material.base_color.alpha() - smile).abs() > 1e-3)
            && let Some(mut material) = materials.get_mut(&handle.0) {
            material.base_color.set_alpha(smile);
        }
    }
}

fn configure_materials(options: Res<Options>, assets: Res<AssetServer>, surfaces: Query<(&MeshMaterial3d<StandardMaterial>, &GltfMaterialName), Added<GltfMaterialName>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (handle, name) in &surfaces {
        if name.0 == "skin" && options.portrait_skin
            && let Some(mut material) = materials.get_mut(&handle.0)
        {
            let [r, g, b] = options.skin_gain;
            material.base_color = Color::linear_rgb(r, g, b);
            if std::path::Path::new(&options.head).join("skin_orm.png").is_file() {
                material.metallic_roughness_texture = Some(assets.load_builder()
                    .with_settings(|s: &mut bevy::image::ImageLoaderSettings| s.is_srgb = false)
                    .load("skin_orm.png"));
                material.perceptual_roughness = 1.0;
            }
        }
        if name.0.starts_with("cornea") && let Some(mut material) = materials.get_mut(&handle.0) {
            material.alpha_mode = AlphaMode::Premultiplied;
            material.base_color = Color::linear_rgba(0.0, 0.0, 0.0, 0.0);
        }
        if name.0 == "VeraHair" && let Some(mut material) = materials.get_mut(&handle.0) {
            material.alpha_mode = AlphaMode::AlphaToCoverage;
            material.reflectance = 0.3;
        }
        if name.0 == "VeraHairline" && let Some(mut material) = materials.get_mut(&handle.0) {
            material.alpha_mode = AlphaMode::Blend;
            material.reflectance = 0.2;
        }
    }
}

fn match_photo(mut frame: Local<u32>, options: Res<Options>, target: Option<Res<PhotoTarget>>, camera: Single<(&mut Transform, &mut Projection), With<WindowCamera>>,
    mut commands: Commands, mut exit: MessageWriter<AppExit>) {
    let (Some(path), Some(target)) = (&options.photo, target) else { return };
    let text = std::fs::read_to_string(format!("{}/camera.txt", options.head)).expect("run mesh.py first");
    let v: Vec<f32> = text.split_whitespace().map(|n| n.parse().expect("a number")).collect();
    let axis = |i: usize| Vec3::new(v[i], v[i + 1], v[i + 2]);
    let (mut transform, mut projection) = camera.into_inner();
    *transform = Transform { translation: axis(0), rotation: Quat::from_mat3(&Mat3::from_cols(axis(3), axis(6), axis(9))), ..default() };
    *projection = Projection::Perspective(PerspectiveProjection { fov: v[12], near: 0.05, ..default() });
    *frame += 1;
    if *frame == WARMUP_FRAMES {
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path.clone()));
    } else if *frame == WARMUP_FRAMES + 30 {
        exit.write(AppExit::Success);
    }
}

fn apply(options: Res<Options>, pose: Res<Pose>, mut camera: Single<&mut Transform, With<WindowCamera>>, mut morphs: Query<&mut MorphWeights>) {
    let target = if options.portrait() { Vec3::new(0.0, 0.022, 0.0) } else { Vec3::new(0.0, 0.0, 0.03) };
    let turn = Quat::from_euler(EulerRot::YXZ, pose.yaw, -pose.pitch, 0.0);
    **camera = Transform::from_translation(target + turn * Vec3::Z * pose.distance).looking_at(target, Vec3::Y);
    for mut morph in &mut morphs {
        for (index, weight) in morph.weights_mut().iter_mut().enumerate() {
            let goal = if index + 1 == pose.expression { 1.0 } else { 0.0 };
            *weight += (goal - *weight) * 0.3;
        }
    }
}

#[cfg(test)]
mod demo_tests {
    use super::*;

    #[test]
    fn demo_has_a_complete_portrait() {
        let root = std::path::Path::new(DEMO);
        let camera = std::fs::read_to_string(root.join("camera.txt")).unwrap();
        let values: Vec<f32> = camera.split_whitespace().map(|n| n.parse().unwrap()).collect();
        assert_eq!(values.len(), 13);
        assert!(values.iter().all(|v| v.is_finite()));
        assert!(root.join("skin_orm.png").is_file());
        skin::SkinGrid::read_pair(&std::fs::read(root.join("skin_sdf.bin")).unwrap());
        let face = gltf::Gltf::open(root.join("vera.glb")).unwrap();
        let mesh = face.meshes().find(|mesh| mesh.name() == Some("skin")).unwrap();
        assert_eq!(mesh.primitives().next().unwrap().morph_targets().count(), EXPRESSIONS.len() - 1);
    }

    #[test]
    fn demo_ribbons_have_valid_bone_weights() {
        let hair = gltf::Gltf::open(format!("{DEMO}/vera_hair.glb")).unwrap();
        let count = hair.skins().next().unwrap().joints().count();
        let primitive = hair.meshes().next().unwrap().primitives().next().unwrap();
        let reader = primitive.reader(|_| hair.blob.as_deref());
        let joints = reader.read_joints(0).unwrap().into_u16();
        let weights = reader.read_weights(0).unwrap().into_f32();
        let positions = reader.read_positions().unwrap();
        assert_eq!(joints.len(), positions.len());
        assert_eq!(weights.len(), positions.len());
        assert!(positions.len() > 0);
        for ((ids, w), p) in joints.zip(weights).zip(positions) {
            assert!(p.into_iter().all(f32::is_finite));
            assert!(ids.into_iter().all(|i| usize::from(i) < count));
            assert!(w.iter().all(|v| *v >= 0.0));
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }
}
