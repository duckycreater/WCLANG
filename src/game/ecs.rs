//! Entity-Component-System architecture for game engine
//! Phase 7: Game Engine

use std::{
    any::{Any, TypeId},
    collections::{HashMap, HashSet, VecDeque},
    fmt::Debug,
    hash::{Hash, Hasher},
    marker::PhantomData,
    mem::MaybeUninit,
    num::NonZeroU64,
    sync::{Arc, RwLock},
};

use crate::Vec2;

// ============================================================================
// Entity and Component Types
// ============================================================================

/// Unique identifier for an entity in the ECS world
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity {
    id: NonZeroU64,
}

impl Entity {
    pub fn new(id: u64) -> Option<Self> {
        NonZeroU64::new(id).map(|id| Self { id })
    }

    pub fn index(&self) -> u64 {
        self.id.get() - 1
    }

    pub fn from_raw(id: u64) -> Self {
        Self {
            id: NonZeroU64::new(id).unwrap_or(NonZeroU64::MIN),
        }
    }

    pub fn to_raw(&self) -> u64 {
        self.id.get()
    }
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: NonZeroU64::MIN,
        }
    }
}

// ============================================================================
// Entity Manager - Handles entity creation/destruction with generation IDs
// ============================================================================

/// Manages entity allocation and lifecycle with generational indices
pub struct EntityManager {
    next_id: u64,
    generation: Vec<u64>,
    alive: BitSet,
    free_list: Vec<u64>,
    archetype_entities: HashMap<u64, Vec<u64>>,
}

impl EntityManager {
    pub fn new() -> Self {
        Self {
            next_id: 0,
            generation: Vec::new(),
            alive: BitSet::new(),
            free_list: Vec::new(),
            archetype_entities: HashMap::new(),
        }
    }

    /// Create a new entity, reusing freed IDs when available
    pub fn create(&mut self) -> Entity {
        let id = if let Some(free_id) = self.free_list.pop() {
            let index = free_id - 1;
            if index as usize >= self.generation.len() {
                self.generation.push(0);
            }
            self.generation[index as usize] += 1;
            free_id
        } else {
            let id = self.next_id + 1;
            self.next_id = id;
            self.generation.push(0);
            id
        };

        self.alive.insert(id - 1);
        Entity::new(id).unwrap_or_default()
    }

    /// Destroy an entity, making its ID available for reuse
    pub fn destroy(&mut self, entity: Entity) -> bool {
        let index = entity.index();
        if !self.is_alive(entity) {
            return false;
        }

        self.alive.remove(index);
        self.free_list.push(entity.to_raw());
        
        // Remove from archetype tracking
        self.archetype_entities.retain(|_, ids| {
            ids.retain(|&id| id != entity.to_raw());
            !ids.is_empty()
        });
        
        true
    }

    /// Check if an entity is still alive
    pub fn is_alive(&self, entity: Entity) -> bool {
        let index = entity.index();
        let gen_index = index as usize;
        
        if gen_index >= self.generation.len() {
            return false;
        }

        let expected_gen = self.generation[gen_index];
        let actual_gen = (entity.to_raw() - 1) >> 32;
        
        expected_gen == actual_gen && self.alive.contains(index)
    }

    /// Get total count of alive entities
    pub fn alive_count(&self) -> usize {
        self.alive.count()
    }

    /// Get total capacity (alive + freed but not reused)
    pub fn capacity(&self) -> usize {
        self.generation.len()
    }

    /// Iterate over all alive entities
    pub fn iter(&self) -> EntityIter {
        EntityIter {
            alive: &self.alive,
            position: 0,
        }
    }

    /// Track entity in archetype
    pub fn track_archetype(&mut self, archetype_id: u64, entity: Entity) {
        self.archetype_entities
            .entry(archetype_id)
            .or_default()
            .push(entity.to_raw());
    }

    /// Get entities for archetype
    pub fn get_archetype_entities(&self, archetype_id: u64) -> Vec<Entity> {
        self.archetype_entities
            .get(&archetype_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|&id| Entity::new(id))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Default for EntityManager {
    fn default() -> Self {
        Self::new()
    }
}

pub struct EntityIter<'a> {
    alive: &'a BitSet,
    position: usize,
}

impl<'a> Iterator for EntityIter<'a> {
    type Item = Entity;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(next) = self.alive.next_set_bit(self.position) {
            self.position = next + 1;
            if let Some(entity) = Entity::new(next + 1) {
                return Some(entity);
            }
        }
        None
    }
}

// ============================================================================
// BitSet Implementation
// ============================================================================

/// Simple bitset for tracking alive entities
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn new() -> Self {
        Self { words: Vec::new() }
    }

    pub fn with_capacity(bits: usize) -> Self {
        let words = (bits + 63) / 64;
        Self {
            words: vec![0; words],
        }
    }

    pub fn insert(&mut self, index: usize) {
        self.ensure_capacity(index);
        let word = index / 64;
        let bit = index % 64;
        self.words[word] |= 1 << bit;
    }

    pub fn remove(&mut self, index: usize) {
        if index / 64 >= self.words.len() {
            return;
        }
        let word = index / 64;
        let bit = index % 64;
        self.words[word] &= !(1 << bit);
    }

    pub fn contains(&self, index: usize) -> bool {
        let word = match index / 64 {
            w if w < self.words.len() => w,
            _ => return false,
        };
        let bit = index % 64;
        (self.words[word] >> bit) & 1 == 1
    }

    pub fn count(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn next_set_bit(&self, from: usize) -> Option<usize> {
        let word_start = from / 64;
        let bit_start = from % 64;

        for (i, word) in self.words.iter().enumerate().skip(word_start) {
            if *word == 0 {
                continue;
            }
            let bit = if i == word_start { bit_start } else { 0 };
            let shifted = *word >> bit;
            if shifted != 0 {
                return Some(i * 64 + bit + shifted.trailing_zeros() as usize);
            }
        }
        None
    }

    fn ensure_capacity(&mut self, index: usize) {
        let required_words = index / 64 + 1;
        if required_words > self.words.len() {
            self.words.resize(required_words, 0);
        }
    }

    pub fn clear(&mut self) {
        self.words.fill(0);
    }
}

impl Default for BitSet {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Component Storage
// ============================================================================

/// Trait for component storage pools
pub trait ComponentPool: Send + Sync {
    fn contains(&self, entity: Entity) -> bool;
    fn insert(&mut self, entity: Entity, component: Box<dyn Any>);
    fn remove(&mut self, entity: Entity);
    fn get(&self, entity: Entity) -> Option<&dyn Any>;
    fn get_mut(&mut self, entity: Entity) -> Option<&mut dyn Any>;
    fn iter_entities(&self) -> Vec<Entity>;
    fn clear(&mut self);
}

/// Storage for components of a specific type
pub struct DenseComponentPool<T: 'static> {
    entities: Vec<Entity>,
    components: Vec<T>,
    entity_to_index: HashMap<u64, usize>,
    version: Vec<u32>,
}

impl<T: 'static> DenseComponentPool<T> {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            components: Vec::new(),
            entity_to_index: HashMap::new(),
            version: Vec::new(),
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entities: Vec::with_capacity(capacity),
            components: Vec::with_capacity(capacity),
            entity_to_index: HashMap::with_capacity(capacity),
            version: Vec::with_capacity(capacity),
        }
    }
}

impl<T: 'static> Default for DenseComponentPool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static> ComponentPool for DenseComponentPool<T> {
    fn contains(&self, entity: Entity) -> bool {
        self.entity_to_index.contains_key(&entity.to_raw())
    }

    fn insert(&mut self, entity: Entity, component: Box<dyn Any>) {
        let raw = entity.to_raw();
        if let Some(index) = self.entity_to_index.get(&raw) {
            self.components[*index] = *component.downcast().unwrap_or_else(|_| {
                panic!("Type mismatch in component pool")
            });
            self.version[*index] += 1;
        } else {
            let index = self.entities.len();
            self.entities.push(entity);
            self.components.push(*component.downcast().unwrap_or_else(|_| {
                panic!("Type mismatch in component pool")
            }));
            self.entity_to_index.insert(raw, index);
            self.version.push(0);
        }
    }

    fn remove(&mut self, entity: Entity) {
        let raw = entity.to_raw();
        if let Some(index) = self.entity_to_index.remove(&raw) {
            let last = self.entities.len() - 1;
            if index != last {
                let last_entity = self.entities[last];
                self.entities[index] = last_entity;
                self.components[index] = self.components.swap_remove(last);
                self.entity_to_index.insert(last_entity.to_raw(), index);
                self.version[index] = self.version.swap_remove(last);
            } else {
                self.entities.pop();
                self.components.pop();
                self.version.pop();
            }
        }
    }

    fn get(&self, entity: Entity) -> Option<&dyn Any> {
        self.entity_to_index
            .get(&entity.to_raw())
            .map(|&index| &self.components[index] as &dyn Any)
    }

    fn get_mut(&mut self, entity: Entity) -> Option<&mut dyn Any> {
        let raw = entity.to_raw();
        let index = *self.entity_to_index.get(&raw)?;
        Some(&mut self.components[index] as &mut dyn Any)
    }

    fn iter_entities(&self) -> Vec<Entity> {
        self.entities.clone()
    }

    fn clear(&mut self) {
        self.entities.clear();
        self.components.clear();
        self.entity_to_index.clear();
        self.version.clear();
    }
}

/// Manager for all component types
pub struct ComponentStore {
    pools: HashMap<TypeId, Box<dyn ComponentPool>>,
}

impl ComponentStore {
    pub fn new() -> Self {
        Self {
            pools: HashMap::new(),
        }
    }

    pub fn with_capacity(types: usize) -> Self {
        Self {
            pools: HashMap::with_capacity(types),
        }
    }

    pub fn register<T: 'static + Send + Sync>(&mut self) {
        let type_id = TypeId::of::<T>();
        if !self.pools.contains_key(&type_id) {
            self.pools.insert(type_id, Box::new(DenseComponentPool::<T>::new()));
        }
    }

    pub fn contains<T: 'static>(&self, entity: Entity) -> bool {
        self.pools
            .get(&TypeId::of::<T>())
            .map(|pool| pool.contains(entity))
            .unwrap_or(false)
    }

    pub fn insert<T: 'static>(&mut self, entity: Entity, component: T) {
        let type_id = TypeId::of::<T>();
        self.pools
            .entry(type_id)
            .or_insert_with(|| Box::new(DenseComponentPool::<T>::new()))
            .insert(entity, Box::new(component));
    }

    pub fn remove<T: 'static>(&mut self, entity: Entity) {
        if let Some(pool) = self.pools.get_mut(&TypeId::of::<T>()) {
            pool.remove(entity);
        }
    }

    pub fn get<T: 'static>(&self, entity: Entity) -> Option<&T> {
        self.pools
            .get(&TypeId::of::<T>())?
            .get(entity)?
            .downcast_ref()
    }

    pub fn get_mut<T: 'static>(&mut self, entity: Entity) -> Option<&mut T> {
        let pool = self.pools.get_mut(&TypeId::of::<T>())?;
        pool.get_mut(entity)?.downcast_mut()
    }

    pub fn query<T: 'static>(&self) -> ComponentQuery<T> {
        ComponentQuery {
            pool: self.pools.get(&TypeId::of::<T>()),
            _marker: PhantomData,
        }
    }

    pub fn entities_with<T: 'static>(&self) -> Vec<Entity> {
        self.pools
            .get(&TypeId::of::<T>())
            .map(|pool| pool.iter_entities())
            .unwrap_or_default()
    }

    pub fn clear(&mut self) {
        for pool in self.pools.values_mut() {
            pool.clear();
        }
    }

    pub fn clear_type<T: 'static>(&mut self) {
        if let Some(pool) = self.pools.get_mut(&TypeId::of::<T>()) {
            pool.clear();
        }
    }
}

impl Default for ComponentStore {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ComponentQuery<'a, T: 'static> {
    pool: Option<&'a Box<dyn ComponentPool>>,
    _marker: PhantomData<T>,
}

impl<'a, T: 'static> Iterator for ComponentQuery<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        None
    }
}

// ============================================================================
// Archetype Storage - Cache-efficient component storage
// ============================================================================

/// Unique identifier for an archetype based on component types
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArchetypeId(usize);

/// Archetype representing a specific combination of component types
pub struct Archetype {
    pub id: ArchetypeId,
    pub types: Vec<TypeId>,
    pub entities: Vec<Entity>,
}

impl Archetype {
    pub fn new(id: ArchetypeId, types: Vec<TypeId>) -> Self {
        Self {
            id,
            types,
            entities: Vec::new(),
        }
    }

    pub fn contains_type(&self, type_id: TypeId) -> bool {
        self.types.contains(&type_id)
    }
}

/// Manages archetypes for cache-efficient storage
pub struct ArchetypeStore {
    archetypes: Vec<Archetype>,
    type_to_archetype: HashMap<Vec<TypeId>, ArchetypeId>,
    entity_to_archetype: HashMap<u64, ArchetypeId>,
}

impl ArchetypeStore {
    pub fn new() -> Self {
        Self {
            archetypes: Vec::new(),
            type_to_archetype: HashMap::new(),
            entity_to_archetype: HashMap::new(),
        }
    }

    pub fn get_or_create(&mut self, types: &[TypeId]) -> ArchetypeId {
        let mut sorted_types = types.to_vec();
        sorted_types.sort();
        sorted_types.dedup();

        if let Some(&id) = self.type_to_archetype.get(&sorted_types) {
            return id;
        }

        let id = ArchetypeId(self.archetypes.len());
        let archetype = Archetype::new(id.clone(), sorted_types.clone());
        self.archetypes.push(archetype);
        self.type_to_archetype.insert(sorted_types, id.clone());
        id
    }

    pub fn get(&self, id: ArchetypeId) -> Option<&Archetype> {
        self.archetypes.get(id.0)
    }

    pub fn get_mut(&mut self, id: ArchetypeId) -> Option<&mut Archetype> {
        self.archetypes.get_mut(id.0)
    }

    pub fn move_entity(&mut self, entity: Entity, new_archetype: ArchetypeId) {
        let raw = entity.to_raw();
        if let Some(old_id) = self.entity_to_archetype.get(&raw).copied() {
            if let Some(archetype) = self.get_mut(old_id) {
                archetype.entities.retain(|e| e != &entity);
            }
        }
        self.entity_to_archetype.insert(raw, new_archetype);
        if let Some(archetype) = self.get_mut(new_archetype) {
            archetype.entities.push(entity);
        }
    }

    pub fn remove_entity(&mut self, entity: Entity) {
        let raw = entity.to_raw();
        if let Some(archetype_id) = self.entity_to_archetype.remove(&raw) {
            if let Some(archetype) = self.get_mut(archetype_id) {
                archetype.entities.retain(|e| e != &entity);
            }
        }
    }

    pub fn archetype_count(&self) -> usize {
        self.archetypes.len()
    }
}

impl Default for ArchetypeStore {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Built-in Components
// ============================================================================

/// Transform component for position, rotation, scale
#[derive(Debug, Clone)]
pub struct Transform {
    pub position: Vec2,
    pub rotation: f64,
    pub scale: Vec2,
    pub dirty: bool,
}

impl Transform {
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            rotation: 0.0,
            scale: Vec2::new(1.0, 1.0),
            dirty: true,
        }
    }

    pub fn with_transform(position: Vec2, rotation: f64, scale: Vec2) -> Self {
        Self {
            position,
            rotation,
            scale,
            dirty: true,
        }
    }

    pub fn translate(&mut self, delta: Vec2) {
        self.position += delta;
        self.dirty = true;
    }

    pub fn rotate(&mut self, angle: f64) {
        self.rotation += angle;
        self.dirty = true;
    }

    pub fn set_scale(&mut self, scale: Vec2) {
        self.scale = scale;
        self.dirty = true;
    }

    pub fn local_to_world(&self, local: Vec2) -> Vec2 {
        let cos = self.rotation.cos();
        let sin = self.rotation.sin();
        Vec2::new(
            local.x * cos - local.y * sin,
            local.x * sin + local.y * cos,
        ) + self.position
    }

    pub fn world_to_local(&self, world: Vec2) -> Vec2 {
        let local = world - self.position;
        let cos = self.rotation.cos();
        let sin = self.rotation.sin();
        Vec2::new(
            local.x * cos + local.y * sin,
            -local.x * sin + local.y * cos,
        )
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.rotation.cos(), self.rotation.sin())
    }

    pub fn right(&self) -> Vec2 {
        Vec2::new(-self.rotation.sin(), self.rotation.cos())
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::new(Vec2::ZERO)
    }
}

/// Sprite component for rendering
#[derive(Debug, Clone)]
pub struct Sprite {
    pub texture_path: Option<String>,
    pub color: [f32; 4],
    pub size: Vec2,
    pub origin: Vec2,
    pub visible: bool,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Sprite {
    pub fn new(size: Vec2) -> Self {
        Self {
            texture_path: None,
            color: [1.0, 1.0, 1.0, 1.0],
            size,
            origin: Vec2::ZERO,
            visible: true,
            flip_x: false,
            flip_y: false,
        }
    }

    pub fn with_texture(path: &str, size: Vec2) -> Self {
        Self {
            texture_path: Some(path.to_string()),
            color: [1.0, 1.0, 1.0, 1.0],
            size,
            origin: Vec2::ZERO,
            visible: true,
            flip_x: false,
            flip_y: false,
        }
    }
}

impl Default for Sprite {
    fn default() -> Self {
        Self::new(Vec2::new(32.0, 32.0))
    }
}

/// Rigid body for physics
#[derive(Debug, Clone)]
pub struct RigidBody {
    pub body_type: RigidBodyType,
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub linear_velocity: Vec2,
    pub angular_velocity: f64,
    pub forces: Vec2,
    pub torque: f64,
    pub fixed_rotation: bool,
}

impl RigidBody {
    pub fn new_dynamic(mass: f64) -> Self {
        Self {
            body_type: RigidBodyType::Dynamic,
            mass,
            restitution: 0.3,
            friction: 0.5,
            linear_velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            forces: Vec2::ZERO,
            torque: 0.0,
            fixed_rotation: false,
        }
    }

    pub fn new_static() -> Self {
        Self {
            body_type: RigidBodyType::Static,
            mass: 0.0,
            restitution: 0.3,
            friction: 0.5,
            linear_velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            forces: Vec2::ZERO,
            torque: 0.0,
            fixed_rotation: true,
        }
    }

    pub fn apply_force(&mut self, force: Vec2) {
        if self.body_type == RigidBodyType::Dynamic {
            self.forces += force;
        }
    }

    pub fn apply_impulse(&mut self, impulse: Vec2, point: Option<Vec2>) {
        if self.body_type == RigidBodyType::Dynamic {
            self.linear_velocity += impulse / self.mass;
            if let Some(p) = point {
                let r = p; // TODO: cross product for torque
                self.angular_velocity += 0.0; // TODO: calculate torque
            }
        }
    }
}

impl Default for RigidBody {
    fn default() -> Self {
        Self::new_dynamic(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RigidBodyType {
    Static,
    Dynamic,
    Kinematic,
}

/// Collider component
#[derive(Debug, Clone)]
pub struct Collider {
    pub shape: ColliderShape,
    pub offset: Vec2,
    pub is_sensor: bool,
    pub density: f64,
    pub friction: f64,
    pub restitution: f64,
}

impl Collider {
    pub fn new(shape: ColliderShape) -> Self {
        Self {
            shape,
            offset: Vec2::ZERO,
            is_sensor: false,
            density: 1.0,
            friction: 0.5,
            restitution: 0.3,
        }
    }

    pub fn with_offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    pub fn as_sensor(mut self) -> Self {
        self.is_sensor = true;
        self
    }
}

#[derive(Debug, Clone)]
pub enum ColliderShape {
    Circle { radius: f64 },
    Rectangle { width: f64, height: f64 },
    Polygon { vertices: Vec<Vec2> },
    Capsule { radius: f64, height: f64 },
}

impl ColliderShape {
    pub fn compute_aabb(&self, position: Vec2, rotation: f64) -> AABB {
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
                let rotated: Vec<Vec2> = corners
                    .iter()
                    .map(|c| {
                        let cos = rotation.cos();
                        let sin = rotation.sin();
                        Vec2::new(c.x * cos - c.y * sin, c.x * sin + c.y * cos) + position
                    })
                    .collect();
                let min_x = rotated.iter().map(|v| v.x).fold(f64::INFINITY, f64::min);
                let max_x = rotated.iter().map(|v| v.x).fold(f64::NEG_INFINITY, f64::max);
                let min_y = rotated.iter().map(|v| v.y).fold(f64::INFINITY, f64::min);
                let max_y = rotated.iter().map(|v| v.y).fold(f64::NEG_INFINITY, f64::max);
                AABB {
                    min: Vec2::new(min_x, min_y),
                    max: Vec2::new(max_x, max_y),
                }
            }
            ColliderShape::Polygon { vertices } => {
                if vertices.is_empty() {
                    return AABB {
                        min: position,
                        max: position,
                    };
                }
                let rotated: Vec<Vec2> = vertices
                    .iter()
                    .map(|v| {
                        let cos = rotation.cos();
                        let sin = rotation.sin();
                        Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos) + position
                    })
                    .collect();
                let min_x = rotated.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
                let max_x = rotated.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
                let min_y = rotated.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
                let max_y = rotated.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
                AABB {
                    min: Vec2::new(min_x, min_y),
                    max: Vec2::new(max_x, max_y),
                }
            }
            ColliderShape::Capsule { radius, height } => {
                let half_height = *height / 2.0 - *radius;
                AABB {
                    min: position - Vec2::new(*radius, half_height + *radius),
                    max: position + Vec2::new(*radius, half_height + *radius),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AABB {
    pub min: Vec2,
    pub max: Vec2,
}

impl AABB {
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
        (self.min + self.max) / 2.0
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }
}

/// Camera component
#[derive(Debug, Clone)]
pub struct Camera {
    pub priority: i32,
    pub fov: f64,
    pub near: f64,
    pub far: f64,
    pub target: Option<Entity>,
    pub smoothing: f64,
}

impl Camera {
    pub fn new(priority: i32) -> Self {
        Self {
            priority,
            fov: 60.0,
            near: 0.1,
            far: 1000.0,
            target: None,
            smoothing: 0.0,
        }
    }

    pub fn perspective(fov: f64, aspect: f64, near: f64, far: f64) -> Self {
        Self {
            priority: 0,
            fov,
            near,
            far,
            target: None,
            smoothing: 0.0,
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Light component
#[derive(Debug, Clone)]
pub struct Light {
    pub light_type: LightType,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub angle: f32,
    pub shadows: bool,
}

impl Light {
    pub fn point(position: Vec2, color: [f32; 3], intensity: f32, range: f32) -> Self {
        Self {
            light_type: LightType::Point { position },
            color,
            intensity,
            range,
            angle: 360.0,
            shadows: true,
        }
    }

    pub fn directional(direction: Vec2, color: [f32; 3], intensity: f32) -> Self {
        Self {
            light_type: LightType::Directional { direction },
            color,
            intensity,
            range: 0.0,
            angle: 0.0,
            shadows: true,
        }
    }

    pub fn spot(position: Vec2, direction: Vec2, angle: f32, intensity: f32, range: f32) -> Self {
        Self {
            light_type: LightType::Spot { position, direction },
            color: [1.0, 1.0, 1.0],
            intensity,
            range,
            angle,
            shadows: true,
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::point(Vec2::ZERO, [1.0, 1.0, 1.0], 1.0, 100.0)
    }
}

#[derive(Debug, Clone)]
pub enum LightType {
    Point { position: Vec2 },
    Directional { direction: Vec2 },
    Spot { position: Vec2, direction: Vec2 },
}

/// Name component for entity identification
#[derive(Debug, Clone)]
pub struct Name {
    pub name: String,
}

impl Name {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
        }
    }
}

/// Tag component for grouping entities
#[derive(Debug, Clone)]
pub struct Tag {
    pub tags: HashSet<String>,
}

impl Tag {
    pub fn new(tag: &str) -> Self {
        let mut tags = HashSet::new();
        tags.insert(tag.to_string());
        Self { tags }
    }

    pub fn with_tags(tags: &[&str]) -> Self {
        let tags: HashSet<String> = tags.iter().map(|s| s.to_string()).collect();
        Self { tags }
    }

    pub fn add(&mut self, tag: &str) {
        self.tags.insert(tag.to_string());
    }

    pub fn remove(&mut self, tag: &str) {
        self.tags.remove(tag);
    }

    pub fn has(&self, tag: &str) -> bool {
        self.tags.contains(tag)
    }
}

impl Default for Tag {
    fn default() -> Self {
        Self::new("Untagged")
    }
}

/// Parent component for hierarchy
#[derive(Debug, Clone)]
pub struct Parent {
    pub entity: Entity,
}

impl Parent {
    pub fn new(entity: Entity) -> Self {
        Self { entity }
    }
}

/// Children component for hierarchy
#[derive(Debug, Clone)]
pub struct Children {
    pub entities: Vec<Entity>,
}

impl Children {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
        }
    }

    pub fn with_children(children: Vec<Entity>) -> Self {
        Self { entities: children }
    }

    pub fn add_child(&mut self, child: Entity) {
        if !self.entities.contains(&child) {
            self.entities.push(child);
        }
    }

    pub fn remove_child(&mut self, child: Entity) {
        self.entities.retain(|e| e != &child);
    }
}

impl Default for Children {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// System Trait and Scheduling
// ============================================================================

/// System trait for game logic
pub trait System: Send + Sync {
    fn name(&self) -> &str;
    fn update(&mut self, world: &mut World, delta: f64);
    fn on_start(&mut self, _world: &mut World) {}
    fn on_stop(&mut self, _world: &mut World) {}
}

/// System stages for ordering
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SystemStage {
    PreUpdate,
    Update,
    PostUpdate,
    Render,
}

/// System wrapper with scheduling info
pub struct SystemEntry {
    pub system: Box<dyn System>,
    pub stage: SystemStage,
    pub priority: i32,
    pub enabled: bool,
}

impl SystemEntry {
    pub fn new(system: Box<dyn System>, stage: SystemStage, priority: i32) -> Self {
        Self {
            system,
            stage,
            priority,
            enabled: true,
        }
    }
}

// ============================================================================
// Query System
// ============================================================================

/// Query for iterating over entities with specific components
pub struct Query<'w> {
    world: &'w World,
    component_types: Vec<TypeId>,
    archetype_cache: Option<Vec<ArchetypeId>>,
}

impl<'w> Query<'w> {
    pub fn new(world: &'w World) -> Self {
        Self {
            world,
            component_types: Vec::new(),
            archetype_cache: None,
        }
    }

    pub fn with<T: 'static>(mut self) -> Self {
        self.component_types.push(TypeId::of::<T>());
        self
    }

    pub fn build(&mut self) {
        let archetype_store = &self.world.archetypes;
        let mut matching = Vec::new();
        
        for (id, archetype) in archetype_store.archetypes.iter().enumerate() {
            if self.component_types.iter().all(|t| archetype.contains_type(*t)) {
                matching.push(ArchetypeId(id));
            }
        }
        
        self.archetype_cache = Some(matching);
    }

    pub fn iter(&self) -> QueryIter {
        QueryIter {
            world: self.world,
            archetype_cache: self.archetype_cache.clone(),
            archetype_index: 0,
            entity_index: 0,
        }
    }
}

pub struct QueryIter<'w> {
    world: &'w World,
    archetype_cache: Option<Vec<ArchetypeId>>,
    archetype_index: usize,
    entity_index: usize,
}

impl<'w> Iterator for QueryIter<'w> {
    type Item = Entity;

    fn next(&mut self) -> Option<Self::Item> {
        let archetypes = self.archetype_cache.as_ref()?;
        
        while self.archetype_index < archetypes.len() {
            let archetype_id = archetypes[self.archetype_index];
            if let Some(archetype) = self.world.archetypes.get(archetype_id) {
                if self.entity_index < archetype.entities.len() {
                    let entity = archetype.entities[self.entity_index];
                    self.entity_index += 1;
                    return Some(entity);
                }
            }
            self.archetype_index += 1;
            self.entity_index = 0;
        }
        
        None
    }
}

// ============================================================================
// Event System
// ============================================================================

/// Event type for the ECS event system
pub trait Event: Any + Send + Sync {
    fn as_any(&self) -> &dyn Any;
}

/// Wrapper for boxed events
struct EventWrapper {
    type_id: TypeId,
    event: Box<dyn Event>,
}

impl EventWrapper {
    fn new<T: Event + 'static>(event: T) -> Self {
        Self {
            type_id: TypeId::of::<T>(),
            event: Box::new(event),
        }
    }
}

/// Event bus for publishing and subscribing to events
pub struct EventBus {
    listeners: HashMap<TypeId, Vec<Box<dyn Fn(&dyn Event) + Send + Sync>>>,
    queue: Vec<EventWrapper>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            listeners: HashMap::new(),
            queue: Vec::new(),
        }
    }

    pub fn subscribe<E: Event + 'static, F>(&mut self, callback: F)
    where
        F: Fn(&E) + Send + Sync + 'static,
    {
        let type_id = TypeId::of::<E>();
        let wrapper = move |event: &dyn Event| {
            if let Some(e) = event.as_any().downcast_ref::<E>() {
                callback(e);
            }
        };
        self.listeners
            .entry(type_id)
            .or_default()
            .push(Box::new(wrapper));
    }

    pub fn publish<E: Event + 'static>(&mut self, event: E) {
        self.queue.push(EventWrapper::new(event));
    }

    pub fn flush(&mut self) {
        for wrapper in self.queue.drain(..) {
            if let Some(listeners) = self.listeners.get(&wrapper.type_id) {
                for listener in listeners {
                    listener(wrapper.event.as_ref().as_any().as_ref());
                }
            }
        }
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

/// Common event types
#[derive(Debug, Clone)]
pub struct CollisionEvent {
    pub entity_a: Entity,
    pub entity_b: Entity,
    pub manifold: CollisionManifold,
    pub started: bool,
}

impl Event for CollisionEvent {}

#[derive(Debug, Clone)]
pub struct CollisionManifold {
    pub normal: Vec2,
    pub depth: f64,
    pub contacts: Vec<Vec2>,
}

/// Transform changed event
#[derive(Debug, Clone)]
pub struct TransformChangedEvent {
    pub entity: Entity,
}

impl Event for TransformChangedEvent {}

/// Entity spawned event
#[derive(Debug, Clone)]
pub struct EntitySpawnedEvent {
    pub entity: Entity,
}

impl Event for EntitySpawnedEvent {}

/// Entity destroyed event
#[derive(Debug, Clone)]
pub struct EntityDestroyedEvent {
    pub entity: Entity,
}

impl Event for EntityDestroyedEvent {}

// ============================================================================
// Commands - Queue-based Entity Manipulation
// ============================================================================

/// Command for deferred entity manipulation
pub enum Command {
    SpawnEntity {
        entity: Entity,
    },
    DespawnEntity {
        entity: Entity,
    },
    InsertComponent {
        entity: Entity,
        type_id: TypeId,
        data: Box<dyn Any>,
    },
    RemoveComponent {
        entity: Entity,
        type_id: TypeId,
    },
    InsertResource {
        type_id: TypeId,
        data: Box<dyn Any>,
    },
    RemoveResource {
        type_id: TypeId,
    },
}

/// Command buffer for deferred operations
pub struct CommandBuffer {
    commands: VecDeque<Command>,
}

impl CommandBuffer {
    pub fn new() -> Self {
        Self {
            commands: VecDeque::new(),
        }
    }

    pub fn spawn_entity(&mut self) -> Entity {
        let entity = Entity::new(0).unwrap(); // Placeholder
        self.commands.push_back(Command::SpawnEntity { entity });
        entity
    }

    pub fn despawn(&mut self, entity: Entity) {
        self.commands.push_back(Command::DespawnEntity { entity });
    }

    pub fn insert_component<T: 'static>(&mut self, entity: Entity, component: T) {
        self.commands.push_back(Command::InsertComponent {
            entity,
            type_id: TypeId::of::<T>(),
            data: Box::new(component),
        });
    }

    pub fn remove_component<T: 'static>(&mut self, entity: Entity) {
        self.commands.push_back(Command::RemoveComponent {
            entity,
            type_id: TypeId::of::<T>(),
        });
    }

    pub fn insert_resource<T: 'static>(&mut self, resource: T) {
        self.commands.push_back(Command::InsertResource {
            type_id: TypeId::of::<T>(),
            data: Box::new(resource),
        });
    }

    pub fn remove_resource<T: 'static>(&mut self) {
        self.commands.push_back(Command::RemoveResource {
            type_id: TypeId::of::<T>(),
        });
    }

    pub fn execute(self, world: &mut World) {
        for command in self.commands {
            world.execute_command(command);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }
}

impl Default for CommandBuffer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Resource Management
// ============================================================================

/// Resources are singleton data accessible by all systems
pub struct ResourceStore {
    resources: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl ResourceStore {
    pub fn new() -> Self {
        Self {
            resources: HashMap::new(),
        }
    }

    pub fn insert<T: 'static + Send + Sync>(&mut self, resource: T) {
        self.resources.insert(TypeId::of::<T>(), Box::new(resource));
    }

    pub fn remove<T: 'static + Send + Sync>(&mut self) {
        self.resources.remove(&TypeId::of::<T>());
    }

    pub fn get<T: 'static + Send + Sync>(&self) -> Option<&T> {
        self.resources
            .get(&TypeId::of::<T>())?
            .downcast_ref()
    }

    pub fn get_mut<T: 'static + Send + Sync>(&mut self) -> Option<&mut T> {
        self.resources
            .get_mut(&TypeId::of::<T>())?
            .downcast_mut()
    }

    pub fn contains<T: 'static + Send + Sync>(&self) -> bool {
        self.resources.contains_key(&TypeId::of::<T>())
    }
}

impl Default for ResourceStore {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// World - Main ECS Container
// ============================================================================

/// The main ECS world container
pub struct World {
    entities: EntityManager,
    components: ComponentStore,
    archetypes: ArchetypeStore,
    systems: Vec<SystemEntry>,
    events: EventBus,
    resources: ResourceStore,
    command_buffer: CommandBuffer,
    delta_time: f64,
    time_scale: f64,
    running: bool,
}

impl World {
    pub fn new() -> Self {
        let mut world = Self {
            entities: EntityManager::new(),
            components: ComponentStore::new(),
            archetypes: ArchetypeStore::new(),
            systems: Vec::new(),
            events: EventBus::new(),
            resources: ResourceStore::new(),
            command_buffer: CommandBuffer::new(),
            delta_time: 0.0,
            time_scale: 1.0,
            running: false,
        };

        // Register default resources
        world.resources.insert(Time::new());
        world.resources.insert(FrameCount(0));
        
        world
    }

    pub fn create_entity(&mut self) -> Entity {
        let entity = self.entities.create();
        self.events.publish(EntitySpawnedEvent { entity });
        entity
    }

    pub fn spawn(&mut self, entity: Entity) {
        self.entities.create();
    }

    pub fn destroy_entity(&mut self, entity: Entity) -> bool {
        if self.entities.destroy(entity) {
            // Remove from archetypes
            self.archetypes.remove_entity(entity);
            
            // Clear all components
            self.components.clear();
            
            self.events.publish(EntityDestroyedEvent { entity });
            true
        } else {
            false
        }
    }

    pub fn is_alive(&self, entity: Entity) -> bool {
        self.entities.is_alive(entity)
    }

    pub fn entity_count(&self) -> usize {
        self.entities.alive_count()
    }

    pub fn register_component<T: 'static + Send + Sync>(&mut self) {
        self.components.register::<T>();
    }

    pub fn insert<T: 'static + Send + Sync>(&mut self, entity: Entity, component: T) {
        self.components.insert(entity, component);
    }

    pub fn remove<T: 'static + Send + Sync>(&mut self, entity: Entity) {
        self.components.remove::<T>(entity);
    }

    pub fn get<T: 'static + Send + Sync>(&self, entity: Entity) -> Option<&T> {
        self.components.get::<T>(entity)
    }

    pub fn get_mut<T: 'static + Send + Sync>(&mut self, entity: Entity) -> Option<&mut T> {
        self.components.get_mut::<T>(entity)
    }

    pub fn has<T: 'static + Send + Sync>(&self, entity: Entity) -> bool {
        self.components.contains::<T>(entity)
    }

    pub fn query<T: 'static + Send + Sync>(&self) -> Vec<(Entity, &T)> {
        let mut results = Vec::new();
        for entity in self.entities.iter() {
            if let Some(component) = self.get::<T>(entity) {
                results.push((entity, component));
            }
        }
        results
    }

    pub fn query_mut<T: 'static + Send + Sync>(&mut self) -> Vec<(Entity, &mut T)> {
        let mut results = Vec::new();
        for entity in self.entities.iter() {
            if let Some(component) = self.components.get_mut::<T>(entity) {
                results.push((entity, component));
            }
        }
        results
    }

    pub fn query_with<T1: 'static + Send + Sync, T2: 'static + Send + Sync>(
        &self,
    ) -> Vec<(Entity, &T1, &T2)> {
        let mut results = Vec::new();
        for entity in self.entities.iter() {
            if let (Some(c1), Some(c2)) = (self.get::<T1>(entity), self.get::<T2>(entity)) {
                results.push((entity, c1, c2));
            }
        }
        results
    }

    pub fn entities_with<T: 'static + Send + Sync>(&self) -> Vec<Entity> {
        self.components.entities_with::<T>()
    }

    pub fn add_system(&mut self, system: Box<dyn System>, stage: SystemStage, priority: i32) {
        self.systems.push(SystemEntry::new(system, stage, priority));
        self.systems.sort_by_key(|s| (s.stage, -s.priority));
    }

    pub fn get_system<T: System + 'static>(&self) -> Option<&T> {
        for entry in &self.systems {
            if let Some(system) = entry.system.as_ref().downcast_ref::<T>() {
                return Some(system);
            }
        }
        None
    }

    pub fn get_system_mut<T: System + 'static>(&mut self) -> Option<&mut T> {
        for entry in &mut self.systems {
            if let Some(system) = entry.system.as_mut().downcast_mut::<T>() {
                return Some(system);
            }
        }
        None
    }

    pub fn start(&mut self) {
        self.running = true;
        for entry in &mut self.systems {
            entry.system.on_start(self);
        }
    }

    pub fn stop(&mut self) {
        self.running = false;
        for entry in &mut self.systems {
            entry.system.on_stop(self);
        }
    }

    pub fn update(&mut self, delta: f64) {
        self.delta_time = delta * self.time_scale;
        
        // Execute command buffer
        if !self.command_buffer.is_empty() {
            self.command_buffer.execute(self);
        }

        // Update systems by stage
        for stage in [
            SystemStage::PreUpdate,
            SystemStage::Update,
            SystemStage::PostUpdate,
            SystemStage::Render,
        ] {
            for entry in &mut self.systems {
                if entry.enabled && entry.stage == stage {
                    entry.system.update(self, self.delta_time);
                }
            }
        }

        // Flush events
        self.events.flush();

        // Update frame counter
        if let Some(frame) = self.resources.get_mut::<FrameCount>() {
            frame.0 += 1;
        }
    }

    pub fn execute_command(&mut self, command: Command) {
        match command {
            Command::SpawnEntity { entity } => {
                self.entities.create();
            }
            Command::DespawnEntity { entity } => {
                self.destroy_entity(entity);
            }
            Command::InsertComponent { entity, type_id, data } => {
                // Re-insert component
            }
            Command::RemoveComponent { entity, type_id } => {
                // Remove component
            }
            Command::InsertResource { type_id, data } => {
                // Insert resource
            }
            Command::RemoveResource { type_id } => {
                // Remove resource
            }
        }
    }

    pub fn commands(&mut self) -> &mut CommandBuffer {
        &mut self.command_buffer
    }

    pub fn resource<T: 'static + Send + Sync>(&self) -> Option<&T> {
        self.resources.get::<T>()
    }

    pub fn resource_mut<T: 'static + Send + Sync>(&mut self) -> Option<&mut T> {
        self.resources.get_mut::<T>()
    }

    pub fn insert_resource<T: 'static + Send + Sync>(&mut self, resource: T) {
        self.resources.insert(resource);
    }

    pub fn delta_time(&self) -> f64 {
        self.delta_time
    }

    pub fn time_scale(&self) -> f64 {
        self.time_scale
    }

    pub fn set_time_scale(&mut self, scale: f64) {
        self.time_scale = scale.max(0.0);
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn clear(&mut self) {
        self.entities = EntityManager::new();
        self.components.clear();
        self.archetypes = ArchetypeStore::new();
        self.events = EventBus::new();
    }

    pub fn iter_entities(&self) -> EntityIter {
        self.entities.iter()
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Resource Types
// ============================================================================

/// Time resource
#[derive(Debug, Clone)]
pub struct Time {
    pub elapsed: f64,
    pub delta: f64,
}

impl Time {
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            delta: 0.0,
        }
    }

    pub fn fps(&self) -> f64 {
        if self.delta > 0.0 {
            1.0 / self.delta
        } else {
            0.0
        }
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}

/// Frame counter resource
#[derive(Debug, Clone, Copy)]
pub struct FrameCount(pub u64);

/// Input state resource
#[derive(Debug, Clone)]
pub struct InputState {
    pub keys_pressed: HashSet<String>,
    pub keys_just_pressed: HashSet<String>,
    pub keys_just_released: HashSet<String>,
    pub mouse_position: Vec2,
    pub mouse_delta: Vec2,
    pub mouse_buttons: HashSet<u8>,
}

impl InputState {
    pub fn new() -> Self {
        Self {
            keys_pressed: HashSet::new(),
            keys_just_pressed: HashSet::new(),
            keys_just_released: HashSet::new(),
            mouse_position: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            mouse_buttons: HashSet::new(),
        }
    }

    pub fn is_key_pressed(&self, key: &str) -> bool {
        self.keys_pressed.contains(key)
    }

    pub fn is_key_just_pressed(&self, key: &str) -> bool {
        self.keys_just_pressed.contains(key)
    }

    pub fn is_key_just_released(&self, key: &str) -> bool {
        self.keys_just_released.contains(key)
    }
}

impl Default for InputState {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Serialization Support
// ============================================================================

/// Serialization trait for components
pub trait Serialize {
    fn serialize(&self) -> Vec<u8>;
}

/// Deserialization trait for components
pub trait Deserialize: Sized {
    fn deserialize(data: &[u8]) -> Option<Self>;
}

// ============================================================================
// Example Systems
// ============================================================================

/// Example movement system
pub struct MovementSystem {
    speed: f64,
}

impl MovementSystem {
    pub fn new(speed: f64) -> Self {
        Self { speed }
    }
}

impl System for MovementSystem {
    fn name(&self) -> &str {
        "MovementSystem"
    }

    fn update(&mut self, world: &mut World, delta: f64) {
        // Example: move all entities with Transform
        for (entity, transform) in world.query_mut::<Transform>() {
            let input = world.resource::<InputState>();
            if let Some(input) = input {
                let mut direction = Vec2::ZERO;
                if input.is_key_pressed("W") || input.is_key_pressed("ArrowUp") {
                    direction.y += 1.0;
                }
                if input.is_key_pressed("S") || input.is_key_pressed("ArrowDown") {
                    direction.y -= 1.0;
                }
                if input.is_key_pressed("A") || input.is_key_pressed("ArrowLeft") {
                    direction.x -= 1.0;
                }
                if input.is_key_pressed("D") || input.is_key_pressed("ArrowRight") {
                    direction.x += 1.0;
                }
                
                if direction.length() > 0.0 {
                    let normalized = direction.normalize();
                    transform.translate(normalized * self.speed * delta);
                }
            }
        }
    }
}

/// Example physics sync system
pub struct PhysicsSyncSystem;

impl PhysicsSyncSystem {
    pub fn new() -> Self {
        Self
    }
}

impl System for PhysicsSyncSystem {
    fn name(&self) -> &str {
        "PhysicsSyncSystem"
    }

    fn update(&mut self, world: &mut World, _delta: f64) {
        // Sync transforms with physics bodies
        for (entity, transform) in world.query_mut::<Transform>() {
            if let Some(rigid_body) = world.get_mut::<RigidBody>(entity) {
                // Rigid body would update transform position
            }
        }
    }
}

/// Example sprite render system (placeholder)
pub struct SpriteRenderSystem;

impl SpriteRenderSystem {
    pub fn new() -> Self {
        Self
    }
}

impl System for SpriteRenderSystem {
    fn name(&self) -> &str {
        "SpriteRenderSystem"
    }

    fn update(&mut self, world: &mut World, _delta: f64) {
        // Would render sprites here
    }
}

// ============================================================================
// Change Detection
// ============================================================================

/// Tracks component changes for optimization
#[derive(Debug, Clone)]
pub struct ChangeTracker {
    changed_entities: HashMap<u64, HashSet<TypeId>>,
}

impl ChangeTracker {
    pub fn new() -> Self {
        Self {
            changed_entities: HashMap::new(),
        }
    }

    pub fn mark_changed(&mut self, entity: Entity, type_id: TypeId) {
        self.changed_entities
            .entry(entity.to_raw())
            .or_default()
            .insert(type_id);
    }

    pub fn is_changed(&self, entity: Entity, type_id: TypeId) -> bool {
        self.changed_entities
            .get(&entity.to_raw())
            .map(|types| types.contains(&type_id))
            .unwrap_or(false)
    }

    pub fn clear(&mut self) {
        self.changed_entities.clear();
    }

    pub fn clear_entity(&mut self, entity: Entity) {
        self.changed_entities.remove(&entity.to_raw());
    }
}

impl Default for ChangeTracker {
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
    fn test_entity_creation() {
        let mut world = World::new();
        
        let entity1 = world.create_entity();
        let entity2 = world.create_entity();
        
        assert_ne!(entity1, entity2);
        assert!(world.is_alive(entity1));
        assert!(world.is_alive(entity2));
        assert_eq!(world.entity_count(), 2);
    }

    #[test]
    fn test_entity_destruction() {
        let mut world = World::new();
        
        let entity = world.create_entity();
        assert!(world.destroy_entity(entity));
        assert!(!world.is_alive(entity));
    }

    #[test]
    fn test_component_insertion() {
        let mut world = World::new();
        world.register_component::<Transform>();
        
        let entity = world.create_entity();
        world.insert(entity, Transform::new(Vec2::new(10.0, 20.0)));
        
        let transform = world.get::<Transform>(entity);
        assert!(transform.is_some());
        assert_eq!(transform.unwrap().position, Vec2::new(10.0, 20.0));
    }

    #[test]
    fn test_query() {
        let mut world = World::new();
        world.register_component::<Transform>();
        world.register_component::<Sprite>();
        
        let e1 = world.create_entity();
        world.insert(e1, Transform::new(Vec2::ZERO));
        world.insert(e1, Sprite::new(Vec2::new(32.0, 32.0)));
        
        let e2 = world.create_entity();
        world.insert(e2, Transform::new(Vec2::new(100.0, 100.0)));
        
        let with_sprite: Vec<_> = world.query_with::<Transform, Sprite>()
            .iter()
            .map(|(e, _, _)| *e)
            .collect();
        
        assert_eq!(with_sprite.len(), 1);
        assert_eq!(with_sprite[0], e1);
    }

    #[test]
    fn test_transform_hierarchy() {
        let mut transform = Transform::new(Vec2::ZERO);
        
        transform.rotate(std::f64::consts::PI / 2.0);
        
        let local = Vec2::new(1.0, 0.0);
        let world = transform.local_to_world(local);
        
        assert!((world.x - 1.0).abs() < 0.001);
        assert!((world.y - 1.0).abs() < 0.001);
    }
}
