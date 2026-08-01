//! 2D Physics engine - rigid bodies, collisions, joints
//! Phase 7: Game Engine

use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap, HashSet, VecDeque},
    fmt::Debug,
};

use crate::Vec2;

// ============================================================================
// Configuration
// ============================================================================

/// Physics configuration
#[derive(Debug, Clone)]
pub struct PhysicsConfig {
    pub gravity: Vec2,
    pub iterations: usize,
    pub velocity_iterations: usize,
    pub position_iterations: usize,
    pub tolerance: f64,
    pub sleep_threshold: f64,
    pub sleep_time_threshold: f64,
    pub enable_sleeping: bool,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            gravity: Vec2::new(0.0, -9.81),
            iterations: 8,
            velocity_iterations: 8,
            position_iterations: 3,
            tolerance: 1e-6,
            sleep_threshold: 0.01,
            sleep_time_threshold: 0.5,
            enable_sleeping: true,
        }
    }
}

// ============================================================================
// Rigid Body
// ============================================================================

/// Body type determines physics behavior
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BodyType {
    Static,
    Dynamic,
    Kinematic,
}

/// 2D rigid body
#[derive(Debug, Clone)]
pub struct RigidBody {
    /// Unique identifier
    pub id: u64,
    /// Body type
    pub body_type: BodyType,
    /// Position in world space
    pub position: Vec2,
    /// Rotation angle in radians
    pub angle: f64,
    /// Linear velocity
    pub velocity: Vec2,
    /// Angular velocity (radians per second)
    pub angular_velocity: f64,
    /// Applied forces (accumulated each frame)
    pub forces: Vec2,
    /// Applied torque (accumulated each frame)
    pub torque: f64,
    /// Mass (0 for static bodies)
    pub mass: f64,
    /// Inverse mass (0 for infinite mass)
    pub inv_mass: f64,
    /// Moment of inertia
    pub inertia: f64,
    /// Inverse moment of inertia
    pub inv_inertia: f64,
    /// Coefficient of restitution (bounciness)
    pub restitution: f64,
    /// Coefficient of friction
    pub friction: f64,
    /// Linear damping
    pub linear_damping: f64,
    /// Angular damping
    pub angular_damping: f64,
    /// Gravity scale
    pub gravity_scale: f64,
    /// Fixed rotation flag
    pub fixed_rotation: bool,
    /// Is body a sensor (triggers but no collision)
    pub is_sensor: bool,
    /// Collision shape
    pub shape: ColliderShape,
    /// User data
    pub user_data: Option<u64>,
    /// Sleep state
    sleep_state: SleepState,
    sleep_timer: f64,
}

impl RigidBody {
    pub fn new_dynamic(mass: f64, shape: ColliderShape) -> Self {
        let inertia = shape.compute_inertia(mass);
        Self {
            id: 0,
            body_type: BodyType::Dynamic,
            position: Vec2::ZERO,
            angle: 0.0,
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            forces: Vec2::ZERO,
            torque: 0.0,
            mass,
            inv_mass: if mass > 0.0 { 1.0 / mass } else { 0.0 },
            inertia,
            inv_inertia: if inertia > 0.0 { 1.0 / inertia } else { 0.0 },
            restitution: 0.3,
            friction: 0.5,
            linear_damping: 0.01,
            angular_damping: 0.01,
            gravity_scale: 1.0,
            fixed_rotation: false,
            is_sensor: false,
            shape,
            user_data: None,
            sleep_state: SleepState::Awake,
            sleep_timer: 0.0,
        }
    }

    pub fn new_static(shape: ColliderShape) -> Self {
        Self {
            id: 0,
            body_type: BodyType::Static,
            position: Vec2::ZERO,
            angle: 0.0,
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            forces: Vec2::ZERO,
            torque: 0.0,
            mass: 0.0,
            inv_mass: 0.0,
            inertia: 0.0,
            inv_inertia: 0.0,
            restitution: 0.3,
            friction: 0.5,
            linear_damping: 0.0,
            angular_damping: 0.0,
            gravity_scale: 0.0,
            fixed_rotation: true,
            is_sensor: false,
            shape,
            user_data: None,
            sleep_state: SleepState::Awake,
            sleep_timer: 0.0,
        }
    }

    pub fn new_kinematic(shape: ColliderShape) -> Self {
        Self {
            id: 0,
            body_type: BodyType::Kinematic,
            position: Vec2::ZERO,
            angle: 0.0,
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            forces: Vec2::ZERO,
            torque: 0.0,
            mass: 0.0,
            inv_mass: 0.0,
            inertia: 0.0,
            inv_inertia: 0.0,
            restitution: 0.3,
            friction: 0.5,
            linear_damping: 0.0,
            angular_damping: 0.0,
            gravity_scale: 0.0,
            fixed_rotation: false,
            is_sensor: false,
            shape,
            user_data: None,
            sleep_state: SleepState::Awake,
            sleep_timer: 0.0,
        }
    }

    pub fn apply_force(&mut self, force: Vec2) {
        if self.body_type == BodyType::Dynamic {
            self.forces += force;
            self.wake();
        }
    }

    pub fn apply_force_at_point(&mut self, force: Vec2, point: Vec2) {
        if self.body_type == BodyType::Dynamic {
            self.forces += force;
            let r = point - self.position;
            self.torque += r.x * force.y - r.y * force.x;
            self.wake();
        }
    }

    pub fn apply_impulse(&mut self, impulse: Vec2) {
        if self.body_type == BodyType::Dynamic {
            self.velocity += impulse * self.inv_mass;
            self.wake();
        }
    }

    pub fn apply_impulse_at_point(&mut self, impulse: Vec2, point: Vec2) {
        if self.body_type == BodyType::Dynamic {
            self.velocity += impulse * self.inv_mass;
            let r = point - self.position;
            self.angular_velocity += (r.x * impulse.y - r.y * impulse.x) * self.inv_inertia;
            self.wake();
        }
    }

    pub fn apply_torque(&mut self, torque: f64) {
        if self.body_type == BodyType::Dynamic && !self.fixed_rotation {
            self.torque += torque;
            self.wake();
        }
    }

    pub fn apply_angular_impulse(&mut self, impulse: f64) {
        if self.body_type == BodyType::Dynamic && !self.fixed_rotation {
            self.angular_velocity += impulse * self.inv_inertia;
            self.wake();
        }
    }

    pub fn get_velocity_at_point(&self, point: Vec2) -> Vec2 {
        let r = point - self.position;
        self.velocity + Vec2::new(-r.y * self.angular_velocity, r.x * self.angular_velocity)
    }

    pub fn integrate_forces(&mut self, dt: f64, gravity: Vec2) {
        if self.body_type != BodyType::Dynamic {
            return;
        }

        // Apply gravity
        self.velocity += gravity * self.gravity_scale * dt;

        // Apply accumulated forces
        if self.mass > 0.0 {
            self.velocity += self.forces * self.inv_mass * dt;
            self.angular_velocity += self.torque * self.inv_inertia * dt;
        }

        // Apply damping
        self.velocity *= 1.0 / (1.0 + dt * self.linear_damping);
        self.angular_velocity *= 1.0 / (1.0 + dt * self.angular_damping);

        // Clear accumulated forces
        self.forces = Vec2::ZERO;
        self.torque = 0.0;
    }

    pub fn integrate_velocities(&mut self, dt: f64) {
        if self.body_type != BodyType::Dynamic {
            return;
        }

        // Update position
        self.position += self.velocity * dt;

        // Update rotation
        if !self.fixed_rotation {
            self.angle += self.angular_velocity * dt;
        }

        // Normalize angle
        while self.angle > std::f64::consts::PI {
            self.angle -= 2.0 * std::f64::consts::PI;
        }
        while self.angle < -std::f64::consts::PI {
            self.angle += 2.0 * std::f64::consts::PI;
        }
    }

    pub fn set_transform(&mut self, position: Vec2, angle: f64) {
        self.position = position;
        self.angle = angle;
        self.wake();
    }

    pub fn set_velocity(&mut self, velocity: Vec2) {
        self.velocity = velocity;
        self.wake();
    }

    pub fn set_angular_velocity(&mut self, angular_velocity: f64) {
        self.angular_velocity = angular_velocity;
        self.wake();
    }

    pub fn is_awake(&self) -> bool {
        self.sleep_state == SleepState::Awake
    }

    pub fn is_sleeping(&self) -> bool {
        self.sleep_state == SleepState::Sleeping
    }

    pub fn wake(&mut self) {
        self.sleep_state = SleepState::Awake;
        self.sleep_timer = 0.0;
    }

    pub fn sleep(&mut self) {
        self.sleep_state = SleepState::Sleeping;
        self.velocity = Vec2::ZERO;
        self.angular_velocity = 0.0;
    }

    pub fn update_sleep(&mut self, dt: f64, threshold: f64) {
        if self.body_type != BodyType::Dynamic {
            return;
        }

        let speed_squared = self.velocity.length_squared();
        let angular_speed_squared = self.angular_velocity * self.angular_velocity;

        if speed_squared < threshold && angular_speed_squared < threshold {
            self.sleep_timer += dt;
        } else {
            self.sleep_timer = 0.0;
        }
    }

    pub fn get_aabb(&self) -> AABB {
        self.shape.compute_aabb(self.position, self.angle)
    }

    pub fn get_world_vertices(&self) -> Vec<Vec2> {
        self.shape.get_vertices(self.position, self.angle)
    }

    pub fn get_centroid(&self) -> Vec2 {
        self.position
    }

    pub fn get_mass(&self) -> f64 {
        self.mass
    }

    pub fn get_inertia(&self) -> f64 {
        self.inertia
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SleepState {
    Awake,
    Sleeping,
}

// ============================================================================
// Collision Shapes
// ============================================================================

/// Collision shape types
#[derive(Debug, Clone)]
pub enum ColliderShape {
    Circle { radius: f64 },
    Rectangle { width: f64, height: f64 },
    Polygon { vertices: Vec<Vec2> },
    Capsule { radius: f64, height: f64 },
}

impl ColliderShape {
    pub fn circle(radius: f64) -> Self {
        Self::Circle { radius }
    }

    pub fn rectangle(width: f64, height: f64) -> Self {
        Self::Rectangle { width, height }
    }

    pub fn box(size: Vec2) -> Self {
        Self::Rectangle {
            width: size.x,
            height: size.y,
        }
    }

    pub fn polygon(vertices: Vec<Vec2>) -> Self {
        Self::Polygon { vertices }
    }

    pub fn capsule(radius: f64, height: f64) -> Self {
        Self::Capsule { radius, height }
    }

    pub fn compute_aabb(&self, position: Vec2, angle: f64) -> AABB {
        match self {
            ColliderShape::Circle { radius } => AABB {
                min: position - Vec2::new(*radius, *radius),
                max: position + Vec2::new(*radius, *radius),
            },
            ColliderShape::Rectangle { width, height } => {
                let hw = *width / 2.0;
                let hh = *height / 2.0;
                let corners = vec![
                    Vec2::new(-hw, -hh),
                    Vec2::new(hw, -hh),
                    Vec2::new(hw, hh),
                    Vec2::new(-hw, hh),
                ];
                Self::rotate_and_translate_corners(&corners, position, angle)
            }
            ColliderShape::Polygon { vertices } => {
                if vertices.is_empty() {
                    return AABB {
                        min: position,
                        max: position,
                    };
                }
                Self::rotate_and_translate_corners(vertices, position, angle)
            }
            ColliderShape::Capsule { radius, height } => {
                let half_height = *height / 2.0 - *radius;
                // Approximation using circle at center and top/bottom
                let top = position + Vec2::new(0.0, half_height);
                let bottom = position - Vec2::new(0.0, half_height);
                let mut aabb = AABB::new(top, top);
                aabb.include_point(bottom + Vec2::new(*radius, *radius));
                aabb.include_point(bottom - Vec2::new(*radius, *radius));
                aabb
            }
        }
    }

    fn rotate_and_translate_corners(corners: &[Vec2], position: Vec2, angle: f64) -> AABB {
        if corners.is_empty() {
            return AABB {
                min: position,
                max: position,
            };
        }

        let cos = angle.cos();
        let sin = angle.sin();
        
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        for corner in corners {
            let rx = corner.x * cos - corner.y * sin;
            let ry = corner.x * sin + corner.y * cos;
            let wx = rx + position.x;
            let wy = ry + position.y;

            min_x = min_x.min(wx);
            max_x = max_x.max(wx);
            min_y = min_y.min(wy);
            max_y = max_y.max(wy);
        }

        AABB {
            min: Vec2::new(min_x, min_y),
            max: Vec2::new(max_x, max_y),
        }
    }

    pub fn get_vertices(&self, position: Vec2, angle: f64) -> Vec<Vec2> {
        match self {
            ColliderShape::Circle { radius } => {
                let segments = 16;
                (0..segments)
                    .map(|i| {
                        let a = (i as f64 / segments as f64) * 2.0 * std::f64::consts::PI;
                        position + Vec2::new(a.cos() * radius, a.sin() * radius)
                    })
                    .collect()
            }
            ColliderShape::Rectangle { width, height } => {
                let hw = *width / 2.0;
                let hh = *height / 2.0;
                let corners = vec![
                    Vec2::new(-hw, -hh),
                    Vec2::new(hw, -hh),
                    Vec2::new(hw, hh),
                    Vec2::new(-hw, hh),
                ];
                Self::rotate_and_translate(&corners, position, angle)
            }
            ColliderShape::Polygon { vertices } => Self::rotate_and_translate(vertices, position, angle),
            ColliderShape::Capsule { radius, height } => {
                let half_height = *height / 2.0 - *radius;
                let mut vertices = Vec::new();

                // Top semicircle
                let segments = 8;
                for i in 0..=segments {
                    let a = std::f64::consts::PI * (i as f64 / segments as f64);
                    vertices.push(position + Vec2::new(a.cos() * radius, half_height + a.sin() * radius));
                }

                // Bottom semicircle
                for i in 0..=segments {
                    let a = std::f64::consts::PI + std::f64::consts::PI * (i as f64 / segments as f64);
                    vertices.push(position + Vec2::new(a.cos() * radius, -half_height + a.sin() * radius));
                }

                let cos = angle.cos();
                let sin = angle.sin();
                vertices
                    .iter()
                    .map(|v| {
                        let rx = v.x * cos - v.y * sin;
                        let ry = v.x * sin + v.y * cos;
                        Vec2::new(rx + position.x, ry + position.y)
                    })
                    .collect()
            }
        }
    }

    fn rotate_and_translate(vertices: &[Vec2], position: Vec2, angle: f64) -> Vec<Vec2> {
        let cos = angle.cos();
        let sin = angle.sin();
        vertices
            .iter()
            .map(|v| {
                let rx = v.x * cos - v.y * sin;
                let ry = v.x * sin + v.y * cos;
                Vec2::new(rx + position.x, ry + position.y)
            })
            .collect()
    }

    pub fn compute_inertia(&self, mass: f64) -> f64 {
        match self {
            ColliderShape::Circle { radius } => {
                0.5 * mass * radius * radius
            }
            ColliderShape::Rectangle { width, height } => {
                (1.0 / 12.0) * mass * (width * width + height * height)
            }
            ColliderShape::Polygon { vertices } => {
                Self::compute_polygon_inertia(vertices, mass)
            }
            ColliderShape::Capsule { radius, height } => {
                let cylinder_inertia = mass * (height - 2.0 * radius).powi(2) / 12.0;
                let circle_inertia = 0.5 * mass * radius * radius;
                cylinder_inertia + 2.0 * circle_inertia
            }
        }
    }

    fn compute_polygon_inertia(vertices: &[Vec2], mass: f64) -> f64 {
        if vertices.len() < 3 {
            return 0.0;
        }

        let mut area = 0.0;
        let mut inertia = 0.0;

        for i in 0..vertices.len() {
            let v1 = vertices[i];
            let v2 = vertices[(i + 1) % vertices.len()];
            let cross = v1.x * v2.y - v2.x * v1.y;
            area += cross;
            inertia += cross * (v1.x * v1.x + v1.x * v2.x + v2.x * v2.x + v1.y * v1.y + v1.y * v2.y + v2.y * v2.y);
        }

        area = area.abs() / 2.0;
        if area > 0.0 {
            inertia / (6.0 * area) * mass
        } else {
            0.0
        }
    }

    pub fn contains_point(&self, position: Vec2, angle: f64, point: Vec2) -> bool {
        match self {
            ColliderShape::Circle { radius } => {
                (point - position).length_squared() <= radius * radius
            }
            ColliderShape::Rectangle { .. } | ColliderShape::Polygon { .. } => {
                let vertices = self.get_vertices(position, angle);
                Self::point_in_polygon(&vertices, point)
            }
            ColliderShape::Capsule { .. } => {
                let vertices = self.get_vertices(position, angle);
                Self::point_in_polygon(&vertices, point)
            }
        }
    }

    fn point_in_polygon(vertices: &[Vec2], point: Vec2) -> bool {
        let n = vertices.len();
        if n < 3 {
            return false;
        }

        let mut inside = false;
        let mut j = n - 1;

        for i in 0..n {
            let vi = vertices[i];
            let vj = vertices[j];

            if ((vi.y > point.y) != (vj.y > point.y))
                && (point.x < (vj.x - vi.x) * (point.y - vi.y) / (vj.y - vi.y) + vi.x)
            {
                inside = !inside;
            }
            j = i;
        }

        inside
    }

    pub fn get_support(&self, position: Vec2, angle: f64, direction: Vec2) -> Vec2 {
        let vertices = self.get_vertices(position, angle);
        let mut best_vertex = vertices[0];
        let mut best_projection = vertices[0].dot(direction);

        for vertex in &vertices[1..] {
            let projection = vertex.dot(direction);
            if projection > best_projection {
                best_projection = projection;
                best_vertex = *vertex;
            }
        }

        best_vertex
    }
}

// ============================================================================
// AABB
// ============================================================================

/// Axis-Aligned Bounding Box
#[derive(Debug, Clone, Copy)]
pub struct AABB {
    pub min: Vec2,
    pub max: Vec2,
}

impl AABB {
    pub fn new(min: Vec2, max: Vec2) -> Self {
        Self { min, max }
    }

    pub fn from_center_size(center: Vec2, size: Vec2) -> Self {
        let half = size * 0.5;
        Self {
            min: center - half,
            max: center + half,
        }
    }

    pub fn intersects(&self, other: &AABB) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }

    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn half_extents(&self) -> Vec2 {
        self.size() * 0.5
    }

    pub fn include_point(&mut self, point: Vec2) {
        self.min = Vec2::new(self.min.x.min(point.x), self.min.y.min(point.y));
        self.max = Vec2::new(self.max.x.max(point.x), self.max.y.max(point.y));
    }

    pub fn merge(&self, other: &AABB) -> AABB {
        AABB {
            min: Vec2::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Vec2::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    pub fn intersection(&self, other: &AABB) -> Option<AABB> {
        let min = Vec2::new(self.min.x.max(other.min.x), self.min.y.max(other.min.y));
        let max = Vec2::new(self.max.x.min(other.max.x), self.max.y.min(other.max.y));

        if min.x <= max.x && min.y <= max.y {
            Some(AABB { min, max })
        } else {
            None
        }
    }

    pub fn expanded(&self, margin: f64) -> AABB {
        AABB {
            min: self.min - Vec2::new(margin, margin),
            max: self.max + Vec2::new(margin, margin),
        }
    }

    pub fn ray_cast(&self, origin: Vec2, direction: Vec2, max_t: f64) -> Option<f64> {
        let inv_dir = Vec2::new(
            if direction.x != 0.0 { 1.0 / direction.x } else { f64::INFINITY },
            if direction.y != 0.0 { 1.0 / direction.y } else { f64::INFINITY },
        );

        let t1 = (self.min.x - origin.x) * inv_dir.x;
        let t2 = (self.max.x - origin.x) * inv_dir.x;
        let t3 = (self.min.y - origin.y) * inv_dir.y;
        let t4 = (self.max.y - origin.y) * inv_dir.y;

        let tmin = t1.max(t3);
        let tmax = t2.min(t4);

        if tmin > tmax || tmax < 0.0 {
            return None;
        }

        let t = if tmin >= 0.0 { tmin } else { tmax };
        if t <= max_t {
            Some(t)
        } else {
            None
        }
    }

    pub fn perimeter(&self) -> f64 {
        let size = self.size();
        2.0 * (size.x + size.y)
    }

    pub fn area(&self) -> f64 {
        let size = self.size();
        size.x * size.y
    }
}

// ============================================================================
// Collision Detection
// ============================================================================

/// Collision manifold containing contact information
#[derive(Debug, Clone)]
pub struct CollisionManifold {
    pub body_a: u64,
    pub body_b: u64,
    pub normal: Vec2,
    pub depth: f64,
    pub contacts: Vec<ContactPoint>,
    pub is_sensor: bool,
}

#[derive(Debug, Clone)]
pub struct ContactPoint {
    pub point: Vec2,
    pub local_a: Vec2,
    pub local_b: Vec2,
    pub normal_impulse: f64,
    pub tangent_impulse: f64,
}

impl CollisionManifold {
    pub fn new(body_a: u64, body_b: u64, normal: Vec2, depth: f64) -> Self {
        Self {
            body_a,
            body_b,
            normal,
            depth,
            contacts: Vec::new(),
            is_sensor: false,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.depth > 0.0 && self.normal.length_squared() > 0.0
    }
}

/// Collision detector trait
pub trait CollisionDetector: Send + Sync {
    fn detect_collision(&self, body_a: &RigidBody, body_b: &RigidBody) -> Option<CollisionManifold>;
}

// ============================================================================
// Broad Phase Collision Detection
// ============================================================================

/// Broad phase collision detection trait
pub trait BroadPhase: Send + Sync {
    fn update(&mut self, bodies: &[RigidBody], config: &PhysicsConfig);
    fn get_potential_pairs(&self) -> Vec<(u64, u64)>;
    fn clear(&mut self);
}

/// Brute force broad phase
pub struct BruteForceBroadPhase {
    pairs: Vec<(u64, u64)>,
}

impl BruteForceBroadPhase {
    pub fn new() -> Self {
        Self { pairs: Vec::new() }
    }
}

impl Default for BruteForceBroadPhase {
    fn default() -> Self {
        Self::new()
    }
}

impl BroadPhase for BruteForceBroadPhase {
    fn update(&mut self, bodies: &[RigidBody], _config: &PhysicsConfig) {
        self.pairs.clear();
        
        for i in 0..bodies.len() {
            for j in (i + 1)..bodies.len() {
                let body_a = &bodies[i];
                let body_b = &bodies[j];

                if body_a.body_type == BodyType::Static && body_b.body_type == BodyType::Static {
                    continue;
                }

                let aabb_a = body_a.get_aabb();
                let aabb_b = body_b.get_aabb();

                if aabb_a.intersects(&aabb_b) {
                    self.pairs.push((body_a.id, body_b.id));
                }
            }
        }
    }

    fn get_potential_pairs(&self) -> Vec<(u64, u64)> {
        self.pairs.clone()
    }

    fn clear(&mut self) {
        self.pairs.clear();
    }
}

/// Spatial hash broad phase
pub struct SpatialHashBroadPhase {
    cell_size: f64,
    inv_cell_size: f64,
    pairs: Vec<(u64, u64)>,
    hash_map: HashMap<i64, Vec<u64>>,
}

impl SpatialHashBroadPhase {
    pub fn new(cell_size: f64) -> Self {
        Self {
            cell_size,
            inv_cell_size: 1.0 / cell_size,
            pairs: Vec::new(),
            hash_map: HashMap::new(),
        }
    }

    fn hash_coords(&self, x: i64, y: i64) -> i64 {
        (x as i64 * 73856093i64) ^ (y as i64 * 19349663i64) ^ (x as i64 * 83492791i64)
    }

    fn get_cell_coords(&self, pos: f64) -> i64 {
        (pos * self.inv_cell_size).floor() as i64
    }
}

impl BroadPhase for SpatialHashBroadPhase {
    fn update(&mut self, bodies: &[RigidBody], _config: &PhysicsConfig) {
        self.pairs.clear();
        self.hash_map.clear();

        // Insert all bodies into hash map
        for body in bodies {
            let aabb = body.get_aabb();
            let min_cell_x = self.get_cell_coords(aabb.min.x);
            let max_cell_x = self.get_cell_coords(aabb.max.x);
            let min_cell_y = self.get_cell_coords(aabb.min.y);
            let max_cell_y = self.get_cell_coords(aabb.max.y);

            for cx in min_cell_x..=max_cell_x {
                for cy in min_cell_y..=max_cell_y {
                    let hash = self.hash_coords(cx, cy);
                    self.hash_map.entry(hash).or_default().push(body.id);
                }
            }
        }

        // Find pairs
        let mut checked: HashSet<u64> = HashSet::new();
        
        for bodies_vec in self.hash_map.values() {
            for i in 0..bodies_vec.len() {
                for j in (i + 1)..bodies_vec.len() {
                    let id_a = bodies_vec[i];
                    let id_b = bodies_vec[j];
                    let pair_key = if id_a < id_b {
                        id_a * 1000000000 + id_b
                    } else {
                        id_b * 1000000000 + id_a
                    };

                    if !checked.contains(&pair_key) {
                        checked.insert(pair_key);
                        self.pairs.push((id_a, id_b));
                    }
                }
            }
        }
    }

    fn get_potential_pairs(&self) -> Vec<(u64, u64)> {
        self.pairs.clone()
    }

    fn clear(&mut self) {
        self.pairs.clear();
        self.hash_map.clear();
    }
}

/// Sweep and prune broad phase
pub struct SweepAndPruneBroadPhase {
    pairs: Vec<(u64, u64)>,
    body_ids: Vec<u64>,
}

impl SweepAndPruneBroadPhase {
    pub fn new() -> Self {
        Self {
            pairs: Vec::new(),
            body_ids: Vec::new(),
        }
    }
}

impl Default for SweepAndPruneBroadPhase {
    fn default() -> Self {
        Self::new()
    }
}

impl BroadPhase for SweepAndPruneBroadPhase {
    fn update(&mut self, bodies: &[RigidBody], _config: &PhysicsConfig) {
        self.pairs.clear();
        
        // Sort by AABB min x
        let mut sorted: Vec<_> = bodies.iter().enumerate().collect();
        sorted.sort_by(|a, b| {
            let min_a = a.1.get_aabb().min.x.partial_cmp(&b.1.get_aabb().min.x).unwrap();
            let min_b = b.1.get_aabb().min.x.partial_cmp(&a.1.get_aabb().min.x).unwrap();
            min_a.then_with(|| min_b)
        });

        // Sweep
        let mut active: Vec<(usize, f64)> = Vec::new();
        
        for (idx, body) in &sorted {
            let aabb = body.get_aabb();
            let body_id = body.id;

            // Remove bodies that have ended
            active.retain(|(_, max)| *max > aabb.min.x);

            // Check active bodies for overlap
            for (other_idx, other_max) in &active {
                let other_body = &bodies[*other_idx];
                
                if other_body.body_type == BodyType::Static && body.body_type == BodyType::Static {
                    continue;
                }

                if aabb.intersects(&other_body.get_aabb()) {
                    self.pairs.push((body_id, other_body.id));
                }
            }

            active.push((*idx, aabb.max.x));
        }
    }

    fn get_potential_pairs(&self) -> Vec<(u64, u64)> {
        self.pairs.clone()
    }

    fn clear(&mut self) {
        self.pairs.clear();
    }
}

// ============================================================================
// Narrow Phase Collision Detection
// ============================================================================

/// SAT collision detection for convex polygons
pub struct SATCollider;

impl SATCollider {
    pub fn new() -> Self {
        Self
    }

    pub fn detect_collision(&self, body_a: &RigidBody, body_b: &RigidBody) -> Option<CollisionManifold> {
        // Circle vs Circle
        if let (ColliderShape::Circle { radius: r1 }, ColliderShape::Circle { radius: r2 }) =
            (&body_a.shape, &body_b.shape)
        {
            return Self::circle_vs_circle(body_a, *r1, body_b, *r2);
        }

        // Circle vs Polygon
        if let ColliderShape::Circle { radius } = &body_a.shape {
            return Self::circle_vs_polygon(body_a, *radius, body_b);
        }
        if let ColliderShape::Circle { radius } = &body_b.shape {
            let mut manifold = Self::circle_vs_polygon(body_b, *radius, body_a)?;
            manifold.normal = -manifold.normal;
            manifold.body_a = body_b.id;
            manifold.body_b = body_a.id;
            for contact in &mut manifold.contacts {
                std::mem::swap(&mut contact.local_a, &mut contact.local_b);
            }
            return Some(manifold);
        }

        // Polygon vs Polygon
        Self::polygon_vs_polygon(body_a, body_b)
    }

    fn circle_vs_circle(
        body_a: &RigidBody,
        radius_a: f64,
        body_b: &RigidBody,
        radius_b: f64,
    ) -> Option<CollisionManifold> {
        let delta = body_b.position - body_a.position;
        let dist_squared = delta.length_squared();
        let radius_sum = radius_a + radius_b;

        if dist_squared > radius_sum * radius_sum {
            return None;
        }

        let dist = dist_squared.sqrt();
        let normal;
        let depth;

        if dist < 0.0001 {
            // Circles are at same position
            normal = Vec2::new(1.0, 0.0);
            depth = radius_sum;
        } else {
            normal = delta / dist;
            depth = radius_sum - dist;
        }

        let contact_point = body_a.position + normal * radius_a;

        let mut manifold = CollisionManifold::new(body_a.id, body_b.id, normal, depth);
        manifold.contacts.push(ContactPoint {
            point: contact_point,
            local_a: contact_point - body_a.position,
            local_b: contact_point - body_b.position,
            normal_impulse: 0.0,
            tangent_impulse: 0.0,
        });

        Some(manifold)
    }

    fn circle_vs_polygon(
        circle_body: &RigidBody,
        radius: f64,
        polygon_body: &RigidBody,
    ) -> Option<CollisionManifold> {
        let vertices = polygon_body.get_world_vertices();
        if vertices.len() < 3 {
            return None;
        }

        let mut min_distance = f64::INFINITY;
        let mut closest_point = Vec2::ZERO;
        let mut normal = Vec2::ZERO;

        // Find closest edge
        for i in 0..vertices.len() {
            let v1 = vertices[i];
            let v2 = vertices[(i + 1) % vertices.len()];

            let edge = v2 - v1;
            let to_circle = circle_body.position - v1;

            let t = (to_circle.dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            let closest = v1 + edge * t;

            let distance = (circle_body.position - closest).length();
            if distance < min_distance {
                min_distance = distance;
                closest_point = closest;
                normal = (circle_body.position - closest).normalize_or_zero();
            }
        }

        let depth = radius - min_distance;

        if depth < 0.0 {
            return None;
        }

        // Check if circle center is inside polygon
        let inside = ColliderShape::point_in_polygon(&vertices, circle_body.position);
        if inside {
            depth as f64;
            normal = -normal;
        }

        let contact_point = closest_point;

        let mut manifold = CollisionManifold::new(circle_body.id, polygon_body.id, normal, depth);
        manifold.contacts.push(ContactPoint {
            point: contact_point,
            local_a: contact_point - circle_body.position,
            local_b: contact_point - polygon_body.position,
            normal_impulse: 0.0,
            tangent_impulse: 0.0,
        });

        Some(manifold)
    }

    fn polygon_vs_polygon(
        body_a: &RigidBody,
        body_b: &RigidBody,
    ) -> Option<CollisionManifold> {
        let vertices_a = body_a.get_world_vertices();
        let vertices_b = body_b.get_world_vertices();

        if vertices_a.len() < 3 || vertices_b.len() < 3 {
            return None;
        }

        let mut min_depth = f64::INFINITY;
        let mut min_normal = Vec2::ZERO;

        // Test axes from polygon A
        for i in 0..vertices_a.len() {
            let v1 = vertices_a[i];
            let v2 = vertices_a[(i + 1) % vertices_a.len()];
            let edge = v2 - v1;
            let axis = Vec2::new(-edge.y, edge.x).normalize();

            let (min_a, max_a) = Self::project_polygon(&vertices_a, &axis);
            let (min_b, max_b) = Self::project_polygon(&vertices_b, &axis);

            if max_a < min_b || max_b < min_a {
                return None;
            }

            let depth = (max_a.min(max_b) - min_a.max(min_b)).abs();
            if depth < min_depth {
                min_depth = depth;
                min_normal = axis;
            }
        }

        // Test axes from polygon B
        for i in 0..vertices_b.len() {
            let v1 = vertices_b[i];
            let v2 = vertices_b[(i + 1) % vertices_b.len()];
            let edge = v2 - v1;
            let axis = Vec2::new(-edge.y, edge.x).normalize();

            let (min_a, max_a) = Self::project_polygon(&vertices_a, &axis);
            let (min_b, max_b) = Self::project_polygon(&vertices_b, &axis);

            if max_a < min_b || max_b < min_a {
                return None;
            }

            let depth = (max_a.min(max_b) - min_a.max(min_b)).abs();
            if depth < min_depth {
                min_depth = depth;
                min_normal = axis;
            }
        }

        // Ensure normal points from A to B
        let center_a = body_a.position;
        let center_b = body_b.position;
        if (center_b - center_a).dot(min_normal) < 0.0 {
            min_normal = -min_normal;
        }

        // Find contact points
        let contacts = Self::find_contact_points(&vertices_a, &vertices_b, min_normal);

        let mut manifold = CollisionManifold::new(body_a.id, body_b.id, min_normal, min_depth);
        manifold.contacts = contacts;

        Some(manifold)
    }

    fn project_polygon(vertices: &[Vec2], axis: &Vec2) -> (f64, f64) {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;

        for v in vertices {
            let proj = v.dot(*axis);
            min = min.min(proj);
            max = max.max(proj);
        }

        (min, max)
    }

    fn find_contact_points(vertices_a: &[Vec2], vertices_b: &[Vec2], normal: Vec2) -> Vec<ContactPoint> {
        let mut contacts = Vec::new();
        let tangent = Vec2::new(-normal.y, normal.x);

        // Find reference and incident edges
        let (ref_edge, ref_vertices) = Self::find_incident_edge(vertices_a, vertices_b, tangent);
        let (inc_edge, _) = Self::find_incident_edge(vertices_b, vertices_a, -tangent);

        // Clip incident edge against reference edge
        let clipped = Self::clip_segment_to_line(&inc_edge, &ref_edge.0, ref_edge.1, 0.0);
        let clipped = Self::clip_segment_to_line(&clipped, &-ref_edge.0, -ref_edge.1, 0.0);

        for point in clipped {
            let separation = (point - ref_vertices.0).dot(ref_edge.1);
            if separation <= 0.0 {
                contacts.push(ContactPoint {
                    point,
                    local_a: point - (Vec2::ZERO), // Would need body positions
                    local_b: point - (Vec2::ZERO),
                    normal_impulse: 0.0,
                    tangent_impulse: 0.0,
                });
            }
        }

        if contacts.is_empty() {
            // Fallback: use polygon centroids
            let center_a = Self::polygon_centroid(vertices_a);
            let center_b = Self::polygon_centroid(vertices_b);
            let contact = (center_a + center_b) * 0.5;
            contacts.push(ContactPoint {
                point: contact,
                local_a: contact,
                local_b: contact,
                normal_impulse: 0.0,
                tangent_impulse: 0.0,
            });
        }

        contacts
    }

    fn find_incident_edge<'a>(
        vertices: &'a [Vec2],
        other: &[Vec2],
        tangent: Vec2,
    ) -> ((Vec2, Vec2), (Vec2, Vec2)) {
        let mut min_dot = f64::INFINITY;
        let mut ref_edge = (Vec2::ZERO, Vec2::ZERO);

        for i in 0..vertices.len() {
            let v1 = vertices[i];
            let v2 = vertices[(i + 1) % vertices.len()];
            let dot = tangent.dot((v2 - v1).normalize());
            if dot < min_dot {
                min_dot = dot;
                ref_edge = (v2 - v1, -Vec2::new(v2.y - v1.y, v1.x - v2.x).normalize());
            }
        }

        // Find most anti-parallel edge in other polygon
        let mut max_dot = f64::NEG_INFINITY;
        let mut inc_edge = (Vec2::ZERO, Vec2::ZERO);

        for i in 0..other.len() {
            let v1 = other[i];
            let v2 = other[(i + 1) % other.len()];
            let dot = tangent.dot((v2 - v1).normalize());
            if dot > max_dot {
                max_dot = dot;
                inc_edge = (v1, v2);
            }
        }

        (ref_edge, inc_edge)
    }

    fn clip_segment_to_line(v1: &[Vec2], normal: &Vec2, c: &Vec2, offset: f64) -> Vec<Vec2> {
        let mut out = Vec::new();

        let d1 = normal.dot(*v1.get_or_init(Vec2::ZERO)) - offset;
        let d2 = normal.dot(*v1.get_or_init(Vec2::ZERO)) - offset;

        if d1 >= 0.0 {
            out.push(*v1.first().unwrap_or(&Vec2::ZERO));
        }
        if d2 >= 0.0 {
            out.push(*v1.get(1).unwrap_or(&Vec2::ZERO));
        }

        if out.len() == 2 {
            out
        } else {
            Vec::new()
        }
    }

    fn polygon_centroid(vertices: &[Vec2]) -> Vec2 {
        if vertices.is_empty() {
            return Vec2::ZERO;
        }
        let sum: Vec2 = vertices.iter().sum();
        sum / vertices.len() as f64
    }
}

impl Default for SATCollider {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Constraint Solver
// ============================================================================

/// Constraint trait for joints
pub trait Constraint: Send + Sync {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], dt: f64);
    fn solve_position(&mut self, bodies: &mut [RigidBody], dt: f64);
    fn get_body_ids(&self) -> [u64; 2];
}

/// Distance constraint (rope, rod)
pub struct DistanceConstraint {
    body_a: u64,
    body_b: u64,
    local_a: Vec2,
    local_b: Vec2,
    distance: f64,
    stiffness: f64,
}

impl DistanceConstraint {
    pub fn new(body_a: u64, body_b: u64, local_a: Vec2, local_b: Vec2, distance: f64) -> Self {
        Self {
            body_a,
            body_b,
            local_a,
            local_b,
            distance,
            stiffness: 1.0,
        }
    }
}

impl Constraint for DistanceConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let world_a = self.local_a.rotate(a.angle) + a.position;
            let world_b = self.local_b.rotate(b.angle) + b.position;
            let delta = world_b - world_a;
            let current_dist = delta.length();

            if current_dist > 0.0001 {
                let normal = delta / current_dist;
                let relative_velocity = b.velocity - a.velocity;
                let normal_velocity = relative_velocity.dot(normal);

                let impulse = normal_velocity * self.stiffness;
                a.velocity += impulse * normal * a.inv_mass;
                b.velocity -= impulse * normal * b.inv_mass;
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let world_a = self.local_a.rotate(a.angle) + a.position;
            let world_b = self.local_b.rotate(b.angle) + b.position;
            let delta = world_b - world_a;
            let current_dist = delta.length();

            if current_dist > 0.0001 {
                let error = current_dist - self.distance;
                let normal = delta / current_dist;
                let correction = error * self.stiffness * 0.8;

                let total_inv_mass = a.inv_mass + b.inv_mass;
                if total_inv_mass > 0.0 {
                    a.position += normal * correction * (a.inv_mass / total_inv_mass);
                    b.position -= normal * correction * (b.inv_mass / total_inv_mass);
                }
            }
        }
    }

    fn get_body_ids(&self) -> [u64; 2] {
        [self.body_a, self.body_b]
    }
}

/// Revolute constraint (pin joint)
pub struct RevoluteConstraint {
    body_a: u64,
    body_b: u64,
    local_a: Vec2,
    local_b: Vec2,
    enable_limits: bool,
    lower_angle: f64,
    upper_angle: f64,
}

impl RevoluteConstraint {
    pub fn new(body_a: u64, body_b: u64, world_anchor: Vec2) -> Self {
        Self {
            body_a,
            body_b,
            local_a: Vec2::ZERO, // Would calculate from world anchor
            local_b: Vec2::ZERO,
            enable_limits: false,
            lower_angle: 0.0,
            upper_angle: 0.0,
        }
    }
}

impl Constraint for RevoluteConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        // Simplified: just anchor the bodies together
        let body_a = bodies.iter_mut().find(|b| b.id == self.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let world_a = self.local_a.rotate(a.angle) + a.position;
            let world_b = self.local_b.rotate(b.angle) + b.position;
            let error = world_b - world_a;

            let total_inv_mass = a.inv_mass + b.inv_mass;
            if total_inv_mass > 0.0 {
                let impulse = error * 0.9;
                a.position += impulse * (a.inv_mass / total_inv_mass);
                b.position -= impulse * (b.inv_mass / total_inv_mass);
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        self.solve_velocity(bodies, 0.0);
    }

    fn get_body_ids(&self) -> [u64; 2] {
        [self.body_a, self.body_b]
    }
}

/// Prismatic constraint (slider joint)
pub struct PrismaticConstraint {
    body_a: u64,
    body_b: u64,
    local_a: Vec2,
    local_b: Vec2,
    axis: Vec2,
}

impl PrismaticConstraint {
    pub fn new(body_a: u64, body_b: u64, world_anchor: Vec2, axis: Vec2) -> Self {
        Self {
            body_a,
            body_b,
            local_a: Vec2::ZERO,
            local_b: Vec2::ZERO,
            axis: axis.normalize(),
        }
    }
}

impl Constraint for PrismaticConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let world_a = self.local_a.rotate(a.angle) + a.position;
            let world_b = self.local_b.rotate(b.angle) + b.position;

            let delta = world_b - world_a;
            let proj_delta = delta.dot(self.axis);
            let error = delta - self.axis * proj_delta;

            let total_inv_mass = a.inv_mass + b.inv_mass;
            if total_inv_mass > 0.0 {
                let correction = error * 0.9;
                a.position += correction * (a.inv_mass / total_inv_mass);
                b.position -= correction * (b.inv_mass / total_inv_mass);
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        self.solve_velocity(bodies, 0.0);
    }

    fn get_body_ids(&self) -> [u64; 2] {
        [self.body_a, self.body_b]
    }
}

/// Weld constraint
pub struct WeldConstraint {
    body_a: u64,
    body_b: u64,
    local_a: Vec2,
    local_b: Vec2,
    reference_angle: f64,
}

impl WeldConstraint {
    pub fn new(body_a: u64, body_b: u64, world_anchor: Vec2) -> Self {
        Self {
            body_a,
            body_b,
            local_a: Vec2::ZERO,
            local_b: Vec2::ZERO,
            reference_angle: 0.0,
        }
    }
}

impl Constraint for WeldConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            // Position correction
            let world_a = self.local_a.rotate(a.angle) + a.position;
            let world_b = self.local_b.rotate(b.angle) + b.position;
            let pos_error = world_b - world_a;

            let total_inv_mass = a.inv_mass + b.inv_mass;
            if total_inv_mass > 0.0 {
                let pos_correction = pos_error * 0.8;
                a.position += pos_correction * (a.inv_mass / total_inv_mass);
                b.position -= pos_correction * (b.inv_mass / total_inv_mass);
            }

            // Angle correction
            let angle_error = b.angle - a.angle - self.reference_angle;
            let total_inv_inertia = a.inv_inertia + b.inv_inertia;
            if total_inv_inertia > 0.0 {
                let angle_correction = angle_error * 0.5;
                a.angle += angle_correction * (a.inv_inertia / total_inv_inertia);
                b.angle -= angle_correction * (b.inv_inertia / total_inv_inertia);
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        self.solve_velocity(bodies, 0.0);
    }

    fn get_body_ids(&self) -> [u64; 2] {
        [self.body_a, self.body_b]
    }
}

/// Rope constraint (distance with max length)
pub struct RopeConstraint {
    inner: DistanceConstraint,
    max_length: f64,
}

impl RopeConstraint {
    pub fn new(body_a: u64, body_b: u64, local_a: Vec2, local_b: Vec2, max_length: f64) -> Self {
        Self {
            inner: DistanceConstraint::new(body_a, body_b, local_a, local_b, 0.0),
            max_length,
        }
    }
}

impl Constraint for RopeConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], dt: f64) {
        self.inner.solve_velocity(bodies, dt);

        // Additional check for max length
        let body_a = bodies.iter().find(|b| b.id == self.inner.body_a);
        let body_b = bodies.iter().find(|b| b.id == self.inner.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let world_a = self.inner.local_a.rotate(a.angle) + a.position;
            let world_b = self.inner.local_b.rotate(b.angle) + b.position;
            let delta = world_b - world_a;
            let current_length = delta.length();

            if current_length > self.max_length {
                let correction = (current_length - self.max_length) * 0.5;
                let normal = delta.normalize_or_zero();
                
                if let (Some(a_mut), Some(b_mut)) = (
                    bodies.iter_mut().find(|b| b.id == self.inner.body_a),
                    bodies.iter_mut().find(|b| b.id == self.inner.body_b),
                ) {
                    a_mut.position += normal * correction;
                    b_mut.position -= normal * correction;
                }
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], dt: f64) {
        self.inner.solve_position(bodies, dt);
    }

    fn get_body_ids(&self) -> [u64; 2] {
        self.inner.get_body_ids()
    }
}

/// Contact constraint for collision response
pub struct ContactConstraint {
    manifold: CollisionManifold,
    friction: f64,
    restitution: f64,
}

impl ContactConstraint {
    pub fn new(manifold: CollisionManifold) -> Self {
        Self {
            friction: 0.5,
            restitution: 0.3,
            manifold,
        }
    }
}

impl Constraint for ContactConstraint {
    fn solve_velocity(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.manifold.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.manifold.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let tangent = Vec2::new(-self.manifold.normal.y, self.manifold.normal.x);

            for contact in &mut self.manifold.contacts {
                let r_a = contact.point - a.position;
                let r_b = contact.point - b.position;

                let vel_a = a.velocity + Vec2::new(-r_a.y * a.angular_velocity, r_a.x * a.angular_velocity);
                let vel_b = b.velocity + Vec2::new(-r_b.y * b.angular_velocity, r_b.x * b.angular_velocity);
                let relative_velocity = vel_b - vel_a;

                let normal_velocity = relative_velocity.dot(self.manifold.normal);
                let tangent_velocity = relative_velocity.dot(tangent);

                // Normal impulse
                let total_inv_mass = a.inv_mass + b.inv_mass
                    + (r_a.x * r_a.x + r_a.y * r_a.y) * a.inv_inertia
                    + (r_b.x * r_b.x + r_b.y * r_b.y) * b.inv_inertia;

                if total_inv_mass > 0.0 {
                    let restitution_impulse = -(1.0 + self.restitution) * normal_velocity / total_inv_mass;
                    let impulse_magnitude = restitution_impulse.clamp(0.0, f64::INFINITY);

                    let impulse = self.manifold.normal * impulse_magnitude;
                    a.velocity -= impulse * a.inv_mass;
                    b.velocity += impulse * b.inv_mass;
                    a.angular_velocity -= r_a.cross(impulse) * a.inv_inertia;
                    b.angular_velocity += r_b.cross(impulse) * b.inv_inertia;

                    contact.normal_impulse = impulse_magnitude;
                }

                // Friction impulse
                let friction_impulse = tangent_velocity / total_inv_mass.max(0.0001);
                let max_friction = self.friction * contact.normal_impulse;
                let friction_impulse = friction_impulse.clamp(-max_friction, max_friction);

                let friction_impulse_vec = tangent * friction_impulse;
                a.velocity -= friction_impulse_vec * a.inv_mass;
                b.velocity += friction_impulse_vec * b.inv_mass;
                a.angular_velocity -= r_a.cross(friction_impulse_vec) * a.inv_inertia;
                b.angular_velocity += r_b.cross(friction_impulse_vec) * b.inv_inertia;

                contact.tangent_impulse = friction_impulse;
            }
        }
    }

    fn solve_position(&mut self, bodies: &mut [RigidBody], _dt: f64) {
        let body_a = bodies.iter_mut().find(|b| b.id == self.manifold.body_a);
        let body_b = bodies.iter_mut().find(|b| b.id == self.manifold.body_b);

        if let (Some(a), Some(b)) = (body_a, body_b) {
            let total_inv_mass = a.inv_mass + b.inv_mass;
            if total_inv_mass > 0.0 {
                let correction = self.manifold.normal * self.manifold.depth * 0.8;
                a.position -= correction * (a.inv_mass / total_inv_mass);
                b.position += correction * (b.inv_mass / total_inv_mass);
            }
        }
    }

    fn get_body_ids(&self) -> [u64; 2] {
        [self.manifold.body_a, self.manifold.body_b]
    }
}

// ============================================================================
// Spatial Partitioning
// ============================================================================

/// Quadtree for spatial partitioning
pub struct Quadtree {
    bounds: AABB,
    max_objects: usize,
    max_levels: usize,
    level: usize,
    objects: Vec<(u64, AABB)>,
    children: Option<Box<[Quadtree; 4]>>,
}

impl Quadtree {
    pub fn new(bounds: AABB) -> Self {
        Self {
            bounds,
            max_objects: 4,
            max_levels: 8,
            level: 0,
            objects: Vec::new(),
            children: None,
        }
    }

    pub fn clear(&mut self) {
        self.objects.clear();
        self.children = None;
    }

    pub fn insert(&mut self, body_id: u64, aabb: AABB) -> bool {
        if !self.bounds.intersects(&aabb) {
            return false;
        }

        if let Some(ref mut children) = self.children {
            for child in children.iter_mut() {
                child.insert(body_id, aabb);
            }
            return true;
        }

        self.objects.push((body_id, aabb));

        if self.objects.len() > self.max_objects && self.level < self.max_levels {
            self.split();
        }

        true
    }

    fn split(&mut self) {
        let center = self.bounds.center();
        let half_size = self.bounds.half_extents();

        let nw = AABB::new(
            self.bounds.min,
            center,
        );
        let ne = AABB::new(
            Vec2::new(center.x, self.bounds.min.y),
            Vec2::new(self.bounds.max.x, center.y),
        );
        let sw = AABB::new(
            Vec2::new(self.bounds.min.x, center.y),
            Vec2::new(center.x, self.bounds.max.y),
        );
        let se = AABB::new(
            center,
            self.bounds.max,
        );

        let mut children = Box::new([
            Quadtree {
                bounds: nw,
                max_objects: self.max_objects,
                max_levels: self.max_levels,
                level: self.level + 1,
                objects: Vec::new(),
                children: None,
            },
            Quadtree {
                bounds: ne,
                max_objects: self.max_objects,
                max_levels: self.max_levels,
                level: self.level + 1,
                objects: Vec::new(),
                children: None,
            },
            Quadtree {
                bounds: sw,
                max_objects: self.max_objects,
                max_levels: self.max_levels,
                level: self.level + 1,
                objects: Vec::new(),
                children: None,
            },
            Quadtree {
                bounds: se,
                max_objects: self.max_objects,
                max_levels: self.max_levels,
                level: self.level + 1,
                objects: Vec::new(),
                children: None,
            },
        ]);

        // Redistribute objects
        for (id, aabb) in self.objects.drain(..) {
            for child in children.iter_mut() {
                child.insert(id, aabb);
            }
        }

        self.children = Some(children);
    }

    pub fn query(&self, aabb: &AABB) -> Vec<u64> {
        let mut result = Vec::new();
        self.query_impl(aabb, &mut result);
        result
    }

    fn query_impl(&self, aabb: &AABB, result: &mut Vec<u64>) {
        if !self.bounds.intersects(aabb) {
            return;
        }

        for (id, obj_aabb) in &self.objects {
            if obj_aabb.intersects(aabb) {
                result.push(*id);
            }
        }

        if let Some(ref children) = self.children {
            for child in children.iter() {
                child.query_impl(aabb, result);
            }
        }
    }

    pub fn ray_cast<F>(&self, origin: Vec2, direction: Vec2, max_t: f64, callback: F) -> bool
    where
        F: Fn(u64, f64) -> f64,
    {
        let mut closest_t = max_t;

        if let Some(t) = self.bounds.ray_cast(origin, direction, max_t) {
            if t < closest_t {
                closest_t = t;
            }
        }

        if let Some(ref children) = self.children {
            for child in children.iter() {
                if !child.ray_cast(origin, direction, closest_t, &callback) {
                    return false;
                }
            }
        }

        true
    }
}

// ============================================================================
// Physics World
// ============================================================================

/// Main physics world
pub struct PhysicsWorld {
    pub bodies: Vec<RigidBody>,
    constraints: Vec<Box<dyn Constraint>>,
    broad_phase: Box<dyn BroadPhase>,
    narrow_phase: SATCollider,
    config: PhysicsConfig,
    collision_callback: Option<Box<dyn CollisionCallback>>,
    body_id_counter: u64,
    contact_events: VecDeque<CollisionEvent>,
    sleep_threshold_squared: f64,
}

impl PhysicsWorld {
    pub fn new() -> Self {
        Self {
            bodies: Vec::new(),
            constraints: Vec::new(),
            broad_phase: Box::new(BruteForceBroadPhase::new()),
            narrow_phase: SATCollider::new(),
            config: PhysicsConfig::default(),
            collision_callback: None,
            body_id_counter: 0,
            contact_events: VecDeque::new(),
            sleep_threshold_squared: 0.0001, // 0.01^2
        }
    }

    pub fn with_config(config: PhysicsConfig) -> Self {
        Self {
            bodies: Vec::new(),
            constraints: Vec::new(),
            broad_phase: Box::new(BruteForceBroadPhase::new()),
            narrow_phase: SATCollider::new(),
            config,
            collision_callback: None,
            body_id_counter: 0,
            contact_events: VecDeque::new(),
            sleep_threshold_squared: 0.0001,
        }
    }

    pub fn set_broad_phase(&mut self, broad_phase: Box<dyn BroadPhase>) {
        self.broad_phase = broad_phase;
    }

    pub fn set_collision_callback<C: CollisionCallback + 'static>(&mut self, callback: C) {
        self.collision_callback = Some(Box::new(callback));
    }

    pub fn create_body(&mut self, body: RigidBody) -> u64 {
        let id = self.body_id_counter;
        self.body_id_counter += 1;
        let mut body = body;
        body.id = id;
        self.bodies.push(body);
        id
    }

    pub fn create_dynamic(&mut self, position: Vec2, mass: f64, shape: ColliderShape) -> u64 {
        let mut body = RigidBody::new_dynamic(mass, shape);
        body.position = position;
        self.create_body(body)
    }

    pub fn create_static(&mut self, position: Vec2, shape: ColliderShape) -> u64 {
        let mut body = RigidBody::new_static(shape);
        body.position = position;
        self.create_body(body)
    }

    pub fn create_kinematic(&mut self, position: Vec2, shape: ColliderShape) -> u64 {
        let mut body = RigidBody::new_kinematic(shape);
        body.position = position;
        self.create_body(body)
    }

    pub fn remove_body(&mut self, body_id: u64) -> bool {
        if let Some(pos) = self.bodies.iter().position(|b| b.id == body_id) {
            self.bodies.remove(pos);
            // Remove constraints involving this body
            self.constraints.retain(|c| !c.get_body_ids().contains(&body_id));
            true
        } else {
            false
        }
    }

    pub fn get_body(&self, body_id: u64) -> Option<&RigidBody> {
        self.bodies.iter().find(|b| b.id == body_id)
    }

    pub fn get_body_mut(&mut self, body_id: u64) -> Option<&mut RigidBody> {
        self.bodies.iter_mut().find(|b| b.id == body_id)
    }

    pub fn add_constraint(&mut self, constraint: Box<dyn Constraint>) {
        self.constraints.push(constraint);
    }

    pub fn remove_constraint(&mut self, body_a: u64, body_b: u64) {
        self.constraints.retain(|c| {
            let ids = c.get_body_ids();
            !(ids[0] == body_a && ids[1] == body_b)
        });
    }

    pub fn distance_constraint(
        &mut self,
        body_a: u64,
        body_b: u64,
        local_a: Vec2,
        local_b: Vec2,
        distance: f64,
    ) {
        let constraint = Box::new(DistanceConstraint::new(body_a, body_b, local_a, local_b, distance));
        self.add_constraint(constraint);
    }

    pub fn revolute_joint(&mut self, body_a: u64, body_b: u64, world_anchor: Vec2) {
        let constraint = Box::new(RevoluteConstraint::new(body_a, body_b, world_anchor));
        self.add_constraint(constraint);
    }

    pub fn prismatic_joint(&mut self, body_a: u64, body_b: u64, world_anchor: Vec2, axis: Vec2) {
        let constraint = Box::new(PrismaticConstraint::new(body_a, body_b, world_anchor, axis));
        self.add_constraint(constraint);
    }

    pub fn weld_joint(&mut self, body_a: u64, body_b: u64, world_anchor: Vec2) {
        let constraint = Box::new(WeldConstraint::new(body_a, body_b, world_anchor));
        self.add_constraint(constraint);
    }

    pub fn rope_constraint(
        &mut self,
        body_a: u64,
        body_b: u64,
        local_a: Vec2,
        local_b: Vec2,
        max_length: f64,
    ) {
        let constraint = Box::new(RopeConstraint::new(body_a, body_b, local_a, local_b, max_length));
        self.add_constraint(constraint);
    }

    pub fn step(&mut self, dt: f64) {
        // Apply gravity and integrate forces
        for body in &mut self.bodies {
            if body.body_type == BodyType::Dynamic {
                body.integrate_forces(dt, self.config.gravity);
            }
        }

        // Broad phase collision detection
        self.broad_phase.update(&self.bodies, &self.config);

        // Narrow phase collision detection
        let pairs = self.broad_phase.get_potential_pairs();
        let mut manifolds: Vec<CollisionManifold> = Vec::new();

        for (id_a, id_b) in pairs {
            let body_a = self.bodies.iter().find(|b| b.id == id_a);
            let body_b = self.bodies.iter().find(|b| b.id == id_b);

            if let (Some(a), Some(b)) = (body_a, body_b) {
                if let Some(mut manifold) = self.narrow_phase.detect_collision(a, b) {
                    // Skip sensor collisions for physics response
                    if a.is_sensor || b.is_sensor {
                        self.contact_events.push_back(CollisionEvent {
                            body_a: id_a,
                            body_b: id_b,
                            started: true,
                            manifold: manifold.clone(),
                        });
                    } else {
                        manifolds.push(manifold);
                    }
                }
            }
        }

        // Solve velocity constraints
        for _ in 0..self.config.velocity_iterations {
            // Contact constraints
            let mut contact_constraints: Vec<ContactConstraint> = manifolds
                .iter()
                .map(|m| ContactConstraint::new(m.clone()))
                .collect();

            for mut constraint in &mut contact_constraints {
                constraint.solve_velocity(&mut self.bodies, dt);
            }

            // User constraints
            for constraint in &mut self.constraints {
                constraint.solve_velocity(&mut self.bodies, dt);
            }
        }

        // Integrate velocities to get new positions
        for body in &mut self.bodies {
            body.integrate_velocities(dt);
        }

        // Solve position constraints
        for _ in 0..self.config.position_iterations {
            // Contact constraints
            let contact_constraints: Vec<ContactConstraint> = manifolds
                .iter()
                .map(|m| ContactConstraint::new(m.clone()))
                .collect();

            for constraint in &contact_constraints {
                constraint.solve_position(&mut self.bodies, dt);
            }

            // User constraints
            for constraint in &self.constraints {
                constraint.solve_position(&mut self.bodies, dt);
            }
        }

        // Emit collision events
        for manifold in &manifolds {
            self.contact_events.push_back(CollisionEvent {
                body_a: manifold.body_a,
                body_b: manifold.body_b,
                started: true,
                manifold: manifold.clone(),
            });

            if let Some(ref callback) = self.collision_callback {
                callback.on_collision(manifold);
            }
        }

        // Sleep management
        if self.config.enable_sleeping {
            for body in &mut self.bodies {
                body.update_sleep(dt, self.sleep_threshold_squared);
                if body.sleep_timer > self.config.sleep_time_threshold {
                    body.sleep();
                }
            }
        }
    }

    pub fn ray_cast(
        &self,
        origin: Vec2,
        direction: Vec2,
        max_t: f64,
    ) -> Option<(u64, f64, Vec2)> {
        let mut closest_t = max_t;
        let mut closest_body = None;
        let mut closest_normal = Vec2::ZERO;

        for body in &self.bodies {
            if body.body_type == BodyType::Static {
                let vertices = body.get_world_vertices();
                if let Some((t, normal)) = Self::ray_polygon_intersection(origin, direction, &vertices) {
                    if t < closest_t && t >= 0.0 {
                        closest_t = t;
                        closest_body = Some(body.id);
                        closest_normal = normal;
                    }
                }
            }
        }

        closest_body.map(|id| (id, closest_t, closest_normal))
    }

    fn ray_polygon_intersection(
        origin: Vec2,
        direction: Vec2,
        vertices: &[Vec2],
    ) -> Option<(f64, Vec2)> {
        let mut closest_t = f64::INFINITY;
        let mut hit_normal = Vec2::ZERO;

        for i in 0..vertices.len() {
            let v1 = vertices[i];
            let v2 = vertices[(i + 1) % vertices.len()];

            let edge = v2 - v1;
            let normal = Vec2::new(-edge.y, edge.x).normalize();

            let denom = direction.dot(normal);
            if denom.abs() < 0.0001 {
                continue;
            }

            let t = (v1 - origin).dot(normal) / denom;

            if t >= 0.0 && t < closest_t {
                // Check if intersection is on edge
                let point = origin + direction * t;
                let proj = (point - v1).dot(edge.normalize());
                if proj >= 0.0 && proj <= edge.length() {
                    closest_t = t;
                    hit_normal = if denom < 0.0 { normal } else { -normal };
                }
            }
        }

        if closest_t < f64::INFINITY {
            Some((closest_t, hit_normal))
        } else {
            None
        }
    }

    pub fn query_point(&self, point: Vec2) -> Vec<u64> {
        self.bodies
            .iter()
            .filter(|b| b.shape.contains_point(b.position, b.angle, point))
            .map(|b| b.id)
            .collect()
    }

    pub fn query_aabb(&self, aabb: &AABB) -> Vec<u64> {
        self.bodies
            .iter()
            .filter(|b| b.get_aabb().intersects(aabb))
            .map(|b| b.id)
            .collect()
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.constraints.clear();
        self.broad_phase.clear();
        self.contact_events.clear();
    }

    pub fn set_gravity(&mut self, gravity: Vec2) {
        self.config.gravity = gravity;
    }

    pub fn get_gravity(&self) -> Vec2 {
        self.config.gravity
    }

    pub fn drain_events(&mut self) -> VecDeque<CollisionEvent> {
        std::mem::take(&mut self.contact_events)
    }
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Collision Events and Callbacks
// ============================================================================

#[derive(Debug, Clone)]
pub struct CollisionEvent {
    pub body_a: u64,
    pub body_b: u64,
    pub started: bool,
    pub manifold: CollisionManifold,
}

/// Collision callback trait
pub trait CollisionCallback: Send + Sync {
    fn on_collision(&self, manifold: &CollisionManifold);
}

/// No-op collision callback
pub struct NoopCollisionCallback;

impl CollisionCallback for NoopCollisionCallback {
    fn on_collision(&self, _manifold: &CollisionManifold) {}
}

// ============================================================================
// Integration with ECS
// ============================================================================

/// System to synchronize physics with ECS transforms
pub struct PhysicsSyncSystem;

impl PhysicsSyncSystem {
    pub fn new() -> Self {
        Self
    }

    pub fn sync_to_physics(
        &self,
        world: &crate::game::ecs::World,
        physics: &PhysicsWorld,
    ) {
        // Would sync ECS transforms to physics bodies
    }

    pub fn sync_from_physics(
        &self,
        world: &mut crate::game::ecs::World,
        physics: &PhysicsWorld,
    ) {
        // Would sync physics positions to ECS transforms
        for body in &physics.bodies {
            // Find entity by user_data (maps body_id to entity)
            if let Some(entity) = body.user_data.and_then(|id| crate::game::ecs::Entity::new(id)) {
                if let Some(transform) = world.get_mut::<crate::game::ecs::Transform>(entity) {
                    transform.position = body.position;
                    transform.rotation = body.angle;
                    transform.dirty = true;
                }
            }
        }
    }
}

impl Default for PhysicsSyncSystem {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_circle_collision() {
        let mut world = PhysicsWorld::new();

        let body_a = RigidBody::new_dynamic(1.0, ColliderShape::circle(1.0));
        let body_b = RigidBody::new_dynamic(1.0, ColliderShape::circle(1.0));

        let id_a = world.create_body(body_a);
        let id_b = world.create_body(body_b);

        // Position bodies overlapping
        if let Some(body) = world.get_body_mut(id_a) {
            body.position = Vec2::new(0.0, 0.0);
        }
        if let Some(body) = world.get_body_mut(id_b) {
            body.position = Vec2::new(1.5, 0.0);
        }

        // Step physics
        world.step(1.0 / 60.0);

        // Bodies should be separated
        let pos_a = world.get_body(id_a).unwrap().position;
        let pos_b = world.get_body(id_b).unwrap().position;

        let dist = (pos_b - pos_a).length();
        assert!(dist >= 1.9, "Bodies should separate, distance = {}", dist);
    }

    #[test]
    fn test_gravity() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(Vec2::new(0.0, -10.0));

        let body = RigidBody::new_dynamic(1.0, ColliderShape::circle(1.0));
        let id = world.create_body(body);

        if let Some(body) = world.get_body_mut(id) {
            body.position = Vec2::new(0.0, 0.0);
        }

        world.step(0.1);

        let body = world.get_body(id).unwrap();
        assert!(body.velocity.y < 0.0, "Body should have downward velocity");
        assert!(body.position.y < 0.0, "Body should have moved down");
    }

    #[test]
    fn test_static_body() {
        let mut world = PhysicsWorld::new();

        let static_body = RigidBody::new_static(ColliderShape::rectangle(10.0, 1.0));
        let dynamic_body = RigidBody::new_dynamic(1.0, ColliderShape::circle(0.5));

        let static_id = world.create_body(static_body);
        let dynamic_id = world.create_body(dynamic_body);

        if let Some(body) = world.get_body_mut(dynamic_id) {
            body.position = Vec2::new(0.0, 5.0);
        }

        // Step multiple times to let body fall
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }

        let dynamic = world.get_body(dynamic_id).unwrap();
        let static_body = world.get_body(static_id).unwrap();

        // Dynamic body should rest on static body
        assert!(dynamic.position.y < 4.0, "Body should have fallen");
        assert!(dynamic.position.y > 0.0, "Body should not have fallen through");
    }

    #[test]
    fn test_ray_cast() {
        let mut world = PhysicsWorld::new();

        let body = RigidBody::new_static(ColliderShape::rectangle(2.0, 2.0));
        let id = world.create_body(body);

        if let Some(body) = world.get_body_mut(id) {
            body.position = Vec2::new(5.0, 0.0);
        }

        let result = world.ray_cast(Vec2::ZERO, Vec2::new(1.0, 0.0), 100.0);

        assert!(result.is_some(), "Ray should hit the body");
        let (hit_id, t, _normal) = result.unwrap();
        assert_eq!(hit_id, id);
        assert!(t > 3.0 && t < 5.0, "Hit should be around x=4");
    }
}
