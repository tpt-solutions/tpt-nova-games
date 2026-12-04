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

/// A ray hit on a scene cube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// The cube that was hit.
    pub entity: Entity,
    /// Distance along the ray (the ray direction must be normalised for this to be a length).
    pub distance: f32,
    /// World-space surface normal at the hit.
    pub normal: Vec3,
}

impl NovaScene {
    /// The nearest cube hit by the ray `origin + t * dir`, for `0 <= t <= max_len`. Cubes are the unit cube
    /// under each entity's world matrix, so scaled and rotated cubes are handled. `dir` should be normalised.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_len: f32) -> Option<RayHit> {
        self.raycast_except(origin, dir, max_len, None)
    }

    /// Like [`Self::raycast`], but ignores `ignore`. A character probing for ground must skip its own
    /// cube, or a ray that starts on that cube's face reports a hit at distance zero.
    pub fn raycast_except(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_len: f32,
        ignore: Option<Entity>,
    ) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        for (entity, mesh, world) in self.world.query_2::<Mesh, GlobalTransform>() {
            if mesh.kind != MeshKind::Cube || Some(entity) == ignore {
                continue;
            }
            let inverse = world.0.inverse();
            let local_origin = inverse.transform_point3(to_nova_vec3(origin));
            let local_dir = inverse.transform_vector3(to_nova_vec3(dir));
            let Some((t, axis)) = ray_unit_cube(local_origin, local_dir) else {
                continue;
            };
            if t < 0.0 || t > max_len || best.is_some_and(|b| b.distance <= t) {
                continue;
            }
            let mut local_normal = NovaVec3::ZERO;
            local_normal[axis] = if local_dir[axis] > 0.0 { -1.0 } else { 1.0 };
            let normal = world.0.inverse().transpose().transform_vector3(local_normal).normalize_or_zero();
            best = Some(RayHit { entity, distance: t, normal: from_nova_vec3(normal) });
        }
        best
    }

    /// The ground directly below `position`: a downward ray from just above it. Returns the hit height and
    /// normal, in the form the character's ground check expects.
    pub fn ground_below(&self, position: Vec3) -> Option<crate::character::GroundHit> {
        self.ground_below_except(position, None)
    }

    /// [`Self::ground_below`], ignoring `ignore` (normally the character's own entity).
    pub fn ground_below_except(
        &self,
        position: Vec3,
        ignore: Option<Entity>,
    ) -> Option<crate::character::GroundHit> {
        let origin = position + Vec3::new(0.0, 0.5, 0.0);
        let hit = self.raycast_except(origin, Vec3::new(0.0, -1.0, 0.0), 10_000.0, ignore)?;
        Some(crate::character::GroundHit { height: origin.y - hit.distance, normal: hit.normal })
    }
}

/// Entry distance and the axis it enters through, for a ray against the cube `[-0.5, 0.5]^3`.
/// Returns `None` on a miss, and also when the ray starts inside the cube (there is no entry face ahead).
fn ray_unit_cube(origin: NovaVec3, dir: NovaVec3) -> Option<(f32, usize)> {
    let mut t_near = f32::NEG_INFINITY;
    let mut t_far = f32::INFINITY;
    let mut entry_axis = 0;
    for axis in 0..3 {
        let (o, d) = (origin[axis], dir[axis]);
        if d.abs() < 1e-9 {
            if o < -0.5 || o > 0.5 {
                return None;
            }
            continue;
        }
        let t1 = (-0.5 - o) / d;
        let t2 = (0.5 - o) / d;
        let (lo, hi) = if t1 < t2 { (t1, t2) } else { (t2, t1) };
        if lo > t_near {
            t_near = lo;
            entry_axis = axis;
        }
        t_far = t_far.min(hi);
        if t_near > t_far {
            return None;
        }
    }
    if t_far < 0.0 {
        return None;
    }
    if t_near < 0.0 {
        return None;
    }
    Some((t_near, entry_axis))
}

#[cfg(test)]
mod raycast_tests {
    use super::*;
    use crate::camera::resolve_collision;

    fn cube_at(scene: &mut NovaScene, centre: Vec3, scale: Vec3) -> Entity {
        scene.spawn_cube(Transform { translation: centre, scale, ..Transform::default() })
    }

    #[test]
    fn ray_hits_the_near_face_of_a_cube_with_its_normal() {
        let mut scene = NovaScene::new();
        let e = cube_at(&mut scene, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let hit = scene.raycast(Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, -1.0), 100.0).unwrap();
        assert_eq!(hit.entity, e);
        assert!((hit.distance - 4.5).abs() < 1e-4);
        assert!((hit.normal - Vec3::Z).length() < 1e-4);
        assert!(
            scene.raycast(Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, -1.0), 4.0).is_none(),
            "beyond max_len"
        );
        assert!(
            scene.raycast(Vec3::new(0.0, 5.0, 5.0), Vec3::new(0.0, 0.0, -1.0), 100.0).is_none(),
            "a miss"
        );
    }

    #[test]
    fn scaled_cubes_use_their_world_size() {
        let mut scene = NovaScene::new();
        cube_at(&mut scene, Vec3::ZERO, Vec3::new(4.0, 1.0, 1.0));
        let hit = scene.raycast(Vec3::new(10.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), 100.0).unwrap();
        assert!((hit.distance - 8.0).abs() < 1e-4, "front face at x = 2");
    }

    #[test]
    fn ground_probe_finds_the_top_of_the_floor() {
        let mut scene = NovaScene::new();
        cube_at(&mut scene, Vec3::new(0.0, -0.5, 0.0), Vec3::new(10.0, 1.0, 10.0));
        let ground = scene.ground_below(Vec3::new(1.0, 3.0, 2.0)).expect("the floor is below");
        assert!(ground.height.abs() < 1e-4, "floor top is at y = 0, got {}", ground.height);
        assert!((ground.normal - Vec3::Y).length() < 1e-4);
    }

    #[test]
    fn probe_ignores_the_characters_own_cube() {
        let mut scene = NovaScene::new();
        cube_at(&mut scene, Vec3::new(0.0, -0.5, 0.0), Vec3::new(10.0, 1.0, 10.0));
        let me = cube_at(&mut scene, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let ground = scene.ground_below_except(Vec3::ZERO, Some(me)).expect("the floor, not the body");
        assert!(ground.height.abs() < 1e-4, "got {}", ground.height);
    }

    #[test]
    fn camera_is_pulled_in_front_of_a_wall() {
        let mut scene = NovaScene::new();
        cube_at(&mut scene, Vec3::new(0.0, 0.0, 3.0), Vec3::new(1.0, 1.0, 1.0));
        let pivot = Vec3::ZERO;
        let desired = Vec3::new(0.0, 0.0, 5.0);
        let pulled =
            resolve_collision(pivot, desired, 0.5, |o, d, max| scene.raycast(o, d, max).map(|h| h.distance));
        assert!(
            (pulled.z - 2.0).abs() < 1e-4,
            "stops at the wall face (2.5) minus the margin, got {}",
            pulled.z
        );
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
