use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy_mod_openxr::helper_traits::ToTransform;
use bevy_mod_openxr::resources::OxrViews;
use bevy_mod_xr::camera::XrCamera;
use bevy_mod_xr::session::{XrPreDestroySession, XrSessionCreated, XrState, XrStateChanged, XrTrackingRoot, session_running};

const BETWEEN_HER_EYES: Vec3 = Vec3::new(0.0, 0.035, 0.05);
const APART: f32 = 0.7;

#[derive(Resource, Default)]
struct Seated(bool);

pub fn plugin(app: &mut App) {
    app.init_resource::<Seated>()
        .add_systems(XrSessionCreated, |windows: Query<&mut Camera, Without<XrCamera>>| set_window(windows, false))
        .add_systems(XrPreDestroySession, |windows: Query<&mut Camera, Without<XrCamera>>| set_window(windows, true))
        .add_systems(Update, (match_window_look, quit_with_session, face_her.run_if(session_running), report_speed.run_if(session_running)));
}

fn set_window(mut cameras: Query<&mut Camera, Without<XrCamera>>, active: bool) {
    for mut camera in &mut cameras {
        camera.is_active = active;
    }
}

fn match_window_look(mut commands: Commands, eyes: Query<Entity, Added<XrCamera>>) {
    for eye in &eyes {
        commands.entity(eye).insert((Tonemapping::AcesFitted, Msaa::Sample4, Exposure { ev100: crate::EV100 }));
    }
}

fn face_her(views: Res<OxrViews>, keys: Res<ButtonInput<KeyCode>>, mut seated: ResMut<Seated>, mut rig: Single<&mut Transform, With<XrTrackingRoot>>) {
    if seated.0 && !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    let Some([left, right]) = views.first_chunk() else { return };
    let (left, right) = (left.pose.to_transform(), right.pose.to_transform());
    let head = Transform { translation: left.translation.midpoint(right.translation), ..left };
    **rig = seat(&head);
    seated.0 = true;
}

fn seat(head: &Transform) -> Transform {
    let turn = Quat::from_rotation_y(-head.rotation.to_euler(EulerRot::YXZ).0);
    Transform { translation: BETWEEN_HER_EYES + Vec3::Z * APART - turn * head.translation, rotation: turn, scale: Vec3::ONE }
}

fn quit_with_session(mut changes: MessageReader<XrStateChanged>, mut exit: MessageWriter<AppExit>) {
    if changes.read().any(|change| change.0 == XrState::Exiting { should_restart: false }) {
        exit.write(AppExit::Success);
    }
}

fn report_speed(time: Res<Time<Real>>, mut frames: Local<u32>, mut seconds: Local<f32>) {
    *frames += 1;
    *seconds += time.delta_secs();
    if *seconds >= 5.0 {
        info!("headset: {:.1} ms/frame", *seconds * 1000.0 / *frames as f32);
        (*frames, *seconds) = (0, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_is_straight_ahead_wherever_you_stand() {
        let head = Transform::from_xyz(0.7, 1.7, -1.2).with_rotation(Quat::from_rotation_y(2.1));
        let placed = seat(&head) * head;
        let to_her = BETWEEN_HER_EYES - placed.translation;
        assert!((to_her.length() - APART).abs() < 1e-4);
        assert!(placed.forward().dot(to_her.normalize()) > 0.9999);
    }
}
