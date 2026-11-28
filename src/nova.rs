//! Bridge to tpt-nova's entity-component world (`tpt-nova-ecs`). Enabled with the `nova` feature.
//!
//! Game state stays in tpt-nova-games. A [`crate::nova::NovaScene`] mirrors what a renderer or scene file needs:
//! entity transforms and the active camera. Copy state in with the `sync_*` methods each frame.

use tpt_nova_ecs::{
    Camera as NovaCamera, Entity, GlobalTransform, Mat4 as NovaMat4, Mesh, MeshKind, Quat as NovaQuat,
    Transform as NovaTransform, Vec3 as NovaVec3, VirtualCamera, World,
};

use crate::camera::{Camera, Projection};
use crate::math::{Mat4, Quat, Transform, Vec3};

/// Convert a game vector to a tpt-nova vector.
pub fn to_nova_vec3(v: Vec3) -> NovaVec3 {
    NovaVec3::new(v.x, v.y, v.z)
}

/// Convert a tpt-nova vector to a game vector.
pub fn from_nova_vec3(v: NovaVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Convert a game quaternion to a tpt-nova quaternion.
pub fn to_nova_quat(q: Quat) -> NovaQuat {
    NovaQuat::from_xyzw(q.x, q.y, q.z, q.w)
}

/// Convert a tpt-nova quaternion to a game quaternion.
pub fn from_nova_quat(q: NovaQuat) -> Quat {
    Quat::new(q.x, q.y, q.z, q.w)
}

/// Convert a game matrix to a tpt-nova matrix (both column-major).
pub fn to_nova_mat4(m: Mat4) -> NovaMat4 {
    NovaMat4::from_cols_array_2d(&m.cols)
}

/// Convert a game transform to a tpt-nova transform.
pub fn to_nova_transform(t: Transform) -> NovaTransform {
    NovaTransform::new(to_nova_vec3(t.translation), to_nova_quat(t.rotation), to_nova_vec3(t.scale))
}

/// Convert a tpt-nova transform to a game transform.
pub fn from_nova_transform(t: &NovaTransform) -> Transform {
    Transform {
        translation: from_nova_vec3(t.translation),
        rotation: from_nova_quat(t.rotation),
        scale: from_nova_vec3(t.scale),
    }
}

/// A tpt-nova world that mirrors game state.
pub struct NovaScene {
    world: World,
    camera: Option<Entity>,
}

impl NovaScene {
    /// An empty scene.
    pub fn new() -> Self {
        Self { world: World::new(), camera: None }
    }

    /// The underlying tpt-nova world, for systems, queries and scene serialisation.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Spawn an entity with `transform` and return its handle.
    pub fn spawn_at(&mut self, transform: Transform) -> Entity {
        let entity = self.world.spawn();
        self.world.add_component(entity, to_nova_transform(transform));
        entity
    }

    /// Spawn an entity that the offscreen renderer draws as a unit cube.
    pub fn spawn_cube(&mut self, transform: Transform) -> Entity {
        let entity = self.spawn_at(transform);
        self.world.add_component(entity, GlobalTransform(to_nova_mat4(transform.to_matrix())));
        self.world.add_component(entity, Mesh { kind: MeshKind::Cube });
        entity
    }

    /// Copy `transform` into `entity`, including its world matrix if it has one. Returns `false` if the
    /// entity has no transform.
    pub fn sync_transform(&mut self, entity: Entity, transform: Transform) -> bool {
        let Some(slot) = self.world.get_component_mut::<NovaTransform>(entity) else {
            return false;
        };
        *slot = to_nova_transform(transform);
        if let Some(world_matrix) = self.world.get_component_mut::<GlobalTransform>(entity) {
            *world_matrix = GlobalTransform(to_nova_mat4(transform.to_matrix()));
        }
        true
    }

    /// Set the world matrix of `entity` directly, for entities whose pose comes from a parent chain
    /// (such as skeleton bones). Returns `false` if the entity has no `GlobalTransform`.
    pub fn set_world_matrix(&mut self, entity: Entity, matrix: Mat4) -> bool {
        match self.world.get_component_mut::<GlobalTransform>(entity) {
            Some(slot) => {
                *slot = GlobalTransform(to_nova_mat4(matrix));
                true
            }
            None => false,
        }
    }

    /// The transform of `entity`, if it has one.
    pub fn transform(&self, entity: Entity) -> Option<Transform> {
        self.world.get_component::<NovaTransform>(entity).map(from_nova_transform)
    }

    /// Copy a game camera into the world as its active [`VirtualCamera`]. Orthographic cameras have
    /// no field of view, so tpt-nova cannot represent them and this returns an error.
    pub fn sync_camera(&mut self, camera: &Camera) -> Result<(), &'static str> {
        let (fov_y, aspect, near, far) = match camera.projection {
            Projection::Perspective { fov, aspect, near, far } => (fov, aspect, near, far),
            Projection::Orthographic { .. } => {
                return Err("tpt-nova's VirtualCamera is perspective only");
            }
        };
        self.world.add_resource(VirtualCamera {
            translation: to_nova_vec3(camera.transform.translation),
            rotation: to_nova_quat(camera.transform.rotation),
            fov_y,
            aspect,
            near,
            far,
        });
        // The renderer reads a `Camera` component plus a world matrix, so keep an entity for it too.
        let entity = match self.camera {
            Some(e) => e,
            None => {
                let e = self.world.spawn();
                self.camera = Some(e);
                e
            }
        };
        self.world.add_component(entity, NovaCamera { fov_y, near, far, aspect });
        self.world.add_component(entity, GlobalTransform(to_nova_mat4(camera.transform.to_matrix())));
        Ok(())
    }

    /// The active camera, if one has been synced.
    pub fn camera(&self) -> Option<&VirtualCamera> {
        self.world.resource::<VirtualCamera>()
    }
}

impl Default for NovaScene {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Projection as P;

    #[test]
    fn transforms_round_trip_through_tpt_nova() {
        let t = Transform {
            translation: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::from_axis_angle(Vec3::Y, 0.5),
            scale: Vec3::new(2.0, 2.0, 2.0),
        };
        let back = from_nova_transform(&to_nova_transform(t));
        assert!((back.translation - t.translation).length() < 1e-6);
        assert!((back.scale - t.scale).length() < 1e-6);
        assert!((back.rotation.dot(t.rotation).abs() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn spawn_sync_and_read_back() {
        let mut scene = NovaScene::new();
        let e = scene.spawn_at(Transform::default());
        assert!(scene.sync_transform(e, Transform::from_translation(Vec3::new(4.0, 0.0, -1.0))));
        assert_eq!(scene.transform(e).unwrap().translation, Vec3::new(4.0, 0.0, -1.0));
        assert_eq!(scene.world().entity_count(), 1);
    }

    #[test]
    fn camera_syncs_as_a_resource_and_orthographic_is_rejected() {
        let mut scene = NovaScene::new();
        let mut cam = Camera::new(P::Perspective { fov: 1.0, aspect: 1.5, near: 0.1, far: 100.0 });
        cam.transform.translation = Vec3::new(0.0, 2.0, 6.0);
        scene.sync_camera(&cam).unwrap();
        let vc = scene.camera().unwrap();
        assert!((vc.fov_y - 1.0).abs() < 1e-6);
        assert!((vc.translation.z - 6.0).abs() < 1e-6);

        let ortho = Camera::new(P::Orthographic {
            left: -1.0,
            right: 1.0,
            bottom: -1.0,
            top: 1.0,
            near: 0.1,
            far: 10.0,
        });
        assert!(scene.sync_camera(&ortho).is_err());
    }
}
