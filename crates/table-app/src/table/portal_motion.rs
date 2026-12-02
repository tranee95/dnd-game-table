//! Animate the swirl without changing the object stored in the scene.
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;

#[derive(Component)]
pub(in crate::table) struct PortalMotion(Quat);

pub(super) fn mark(entity: &mut EntityCommands, portal: bool, rest: Quat) {
    if portal {
        entity.insert(PortalMotion(rest));
    }
}

pub(in crate::table) fn animate(
    time: Res<Time>,
    mut portals: Query<(&PortalMotion, &mut Transform)>,
) {
    let angle = time.elapsed_secs_wrapped() * (std::f32::consts::TAU / 12.0);
    for (portal, mut transform) in &mut portals {
        transform.rotation = portal.0 * Quat::from_rotation_z(angle);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_rotates_while_an_ordinary_prop_stays_still() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, animate);
        let rest = Quat::from_rotation_z(0.4);
        let pose = Transform::from_xyz(2.0, 3.0, 4.0).with_rotation(rest);
        let portal = app.world_mut().spawn((pose, PortalMotion(rest))).id();
        let ordinary = app.world_mut().spawn(pose).id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        app.update();
        let moving = app.world().entity(portal).get::<Transform>().copied();
        assert!(moving.is_some_and(|t| t.rotation != rest && t.translation == pose.translation));
        assert_eq!(app.world().entity(ordinary).get::<Transform>(), Some(&pose));
    }
}
