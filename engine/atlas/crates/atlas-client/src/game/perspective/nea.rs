//! Sample the world properties used by the Not Enough Animations player poses.
use crate::game::Game;
use atlas_client::{
    items::ItemStack,
    mesher::Vertex,
    mobs::{
        Mob, Species,
        nea::{self, Interaction, Sample, Settings, Vehicle},
        render,
    },
};
use atlas_core::{geometry::Vec3, position::BlockPos, random::RandomSource};
use atlas_world::consumable::UseAnimation;
use glam::{DVec3, Mat4, Vec3 as FVec3};
use std::sync::Arc;

impl Game<'_> {
    pub(super) fn tick_nea_players(&mut self) {
        if !self.atlas_port_on(nea::ID) {
            if self
                .player_model
                .as_mut()
                .is_some_and(|mob| mob.extra.nea.take().is_some())
            {
                for mob in &mut self.mobs {
                    mob.extra.nea = None;
                }
            }
            return;
        }
        let settings = Arc::clone(&self.atlas_ports.nea);
        if let Some(mob) = self.player_model.as_ref() {
            let (sample, sword) = self.nea_sample(mob, &settings, true);
            if let Some(mob) = self.player_model.as_mut() {
                let previous = mob.extra.nea.take();
                mob.extra.nea = Some(nea::Runtime::tick(
                    previous,
                    Arc::clone(&settings),
                    mob,
                    sample,
                    sword,
                ));
            }
        }
        for i in 0..self.mobs.len() {
            let mob = &self.mobs[i];
            if &*mob.kind.id != "minecraft:player" {
                continue;
            }
            let (sample, sword) = self.nea_sample(mob, &settings, false);
            let mob = &mut self.mobs[i];
            let previous = mob.extra.nea.take();
            mob.extra.nea = Some(nea::Runtime::tick(
                previous,
                Arc::clone(&settings),
                mob,
                sample,
                sword,
            ));
        }
    }

    fn nea_stack(&self, mob: &Mob, local: bool, off: bool) -> Option<ItemStack> {
        if local {
            if off {
                self.offhand.clone()
            } else {
                self.inventory[self.selected].clone()
            }
        } else {
            render::held_item_stack(&mob.extra, off)
        }
    }

    fn nea_sample(
        &self,
        mob: &Mob,
        settings: &Settings,
        local: bool,
    ) -> (Sample, Option<ItemStack>) {
        let player = self.player.as_ref().filter(|_| local);
        let grounded = player.map_or(mob.on_ground, |p| p.ground.on_ground);
        let running = player.map_or(mob.extra.sprinting, |p| p.sprinting);
        let fire = player.map_or(mob.fire_ticks, |p| p.fire_ticks) > 0;
        let fire_resist = if local {
            self.potions.effects.get("fire_resistance").is_some()
        } else {
            mob.extra
                .effects
                .iter()
                .any(|e| e.0 == "minecraft:fire_resistance" || e.0 == "fire_resistance")
        };
        let mut input = Sample {
            local,
            camera: if local {
                self.controls_camera()
            } else {
                self.remote_camera_id() == Some(mob.id)
            },
            first_person: self.camera_type.first_person(),
            ladder: if settings.enable_ladder_animation && !grounded {
                if let Some(p) = player {
                    if p.on_climbable {
                        p.last_climbable.and_then(|pos| self.nea_ladder(pos))
                    } else {
                        None
                    }
                } else {
                    let p = mob.position;
                    self.nea_ladder(BlockPos::new(
                        p.x.floor() as i32,
                        p.y.floor() as i32,
                        p.z.floor() as i32,
                    ))
                }
            } else {
                None
            },
            on_ground: grounded,
            sprinting: running,
            burning: fire && !fire_resist,
            freezing: settings.freezing_animation && self.nea_freezing(mob, local),
            vehicle: self.nea_vehicle(mob, local),
            interaction: if mob.extra.crouching
                && (settings.pet_animation || settings.hugging_animation)
            {
                self.nea_interaction(mob)
            } else {
                Interaction::None
            },
            ..Sample::default()
        };
        if settings.falling_animation
            && !grounded
            && !mob.extra.passenger
            && !mob.extra.fall_flying
            && !mob.fluids.in_water
            && !mob.extra.spectator
        {
            input.fall_speed = if let Some(p) = player {
                (!p.flying && p.fall_distance > 3.0)
                    .then_some((p.velocity.length_squared() / 11.0) as f32)
            } else {
                let speed = (mob.previous.y - mob.position.y) as f32 / 3.5;
                (speed > 1.0 / 7.0).then_some(speed)
            };
        }

        let mut sword = None;
        for (hand, off) in [false, true].into_iter().enumerate() {
            let Some(stack) = self.nea_stack(mob, local, off) else {
                continue;
            };
            input.custom_models[hand] = stack
                .data()
                .is_some_and(|data| data.other("minecraft:custom_model_data").is_some());
            input.loaded_crossbows[hand] = stack.item.as_ref() == "minecraft:crossbow"
                && stack.data().is_some_and(|data| !data.charged.is_empty());
            if mob.extra.using_item > 0
                && mob.extra.using_off_hand == off
                && let Some(component) = self.consumable(&stack)
                && matches!(component.animation, UseAnimation::Eat | UseAnimation::Drink)
            {
                let elapsed = if local {
                    self.using.map_or(0, |(_, ticks)| ticks as i32)
                } else {
                    mob.extra.using_item - 1
                };
                input.consume = Some(component.ticks().saturating_sub(elapsed).max(1) as f32);
            }
            if settings.show_last_used_sword && settings.sheath_swords.contains(stack.item.as_ref())
            {
                sword = Some(stack);
            }
        }
        (input, sword)
    }

    fn nea_ladder(&self, pos: BlockPos) -> Option<f32> {
        let registry = &self.pack.assets.registry;
        let state = registry.state(self.world.block(pos.x, pos.y, pos.z))?;
        let facing = state.properties.get("facing")?;
        if state.name != "minecraft:ladder" {
            // LivingEntity.trapdoorUsableAsLadder: only an open trapdoor
            // above a ladder aligned with its facing.
            if !state.name.ends_with("_trapdoor")
                || state.properties.get("open")?.as_str() != "true"
            {
                return None;
            }
            let below = registry.state(self.world.block(pos.x, pos.y - 1, pos.z))?;
            if below.name != "minecraft:ladder" || below.properties.get("facing") != Some(facing) {
                return None;
            }
        }
        match facing.as_str() {
            "north" => Some(0.0),
            "east" => Some(90.0),
            "south" => Some(180.0),
            "west" => Some(270.0),
            _ => None,
        }
    }

    fn nea_freezing(&self, mob: &Mob, local: bool) -> bool {
        if local && self.wears_freeze_immune() {
            return false;
        }
        if !local
            && mob.extra.armor.iter().flatten().any(|stack| {
                self.items()
                    .item_tags
                    .get("minecraft:freeze_immune_wearables")
                    .is_some_and(|tag| tag.contains(&*stack.item))
            })
        {
            return false;
        }
        let bounds = mob.hitbox().deflate(Vec3::new(1e-6, 1e-6, 1e-6));
        let min = bounds.min_position();
        let max = bounds.max_position();
        let block_floor = |v: f64| v.floor() as i32;
        (block_floor(min.x)..=block_floor(max.x)).any(|x| {
            (block_floor(min.y)..=block_floor(max.y)).any(|y| {
                (block_floor(min.z)..=block_floor(max.z)).any(|z| {
                    self.pack
                        .assets
                        .registry
                        .state(self.world.block(x, y, z))
                        .is_some_and(|state| {
                            matches!(
                                state.name.as_str(),
                                "minecraft:powder_snow" | "minecraft:powder_snow_cauldron"
                            )
                        })
                })
            })
        })
    }

    fn nea_vehicle(&self, mob: &Mob, local: bool) -> Vehicle {
        let Some(id) = (if local { self.riding } else { mob.extra.mount }) else {
            return Vehicle::None;
        };
        if let Some(boat) = self.boats.iter().find(|boat| boat.id == id) {
            let first = if local {
                self.controls_boat(id)
            } else {
                mob.extra.first_passenger
            };
            let paddles = first.then(|| {
                std::array::from_fn(|side| {
                    [boat.rowing_time(side, 0.0), boat.rowing_time(side, 1.0)]
                })
            });
            return Vehicle::Boat { paddles };
        }
        if let Some(horse) = self.mobs.iter().find(|horse| horse.id == id)
            && atlas_client::mobs::equine::is_equine(horse.species())
            && horse.extra.saddled
        {
            return Vehicle::Horse {
                phase: horse.limb_position,
                rears: horse.extra.counter > 0,
            };
        }
        Vehicle::Passenger
    }

    fn nea_interaction(&self, mob: &Mob) -> Interaction {
        let eye = Vec3::new(
            mob.previous.x,
            mob.previous.y + mob.eye_height(),
            mob.previous.z,
        );
        let look = Vec3::direction_from_rotation(mob.head_pitch, mob.head_yaw);
        let target = eye.add_vector(look);
        let hit = self
            .mobs
            .iter()
            .chain(self.player_model.iter())
            .filter(|other| {
                other.id != mob.id
                    && other.alive()
                    && !other.extra.spectator
                    && other.position.distance_squared(eye) <= 16.0
            })
            .filter_map(|other| {
                let bounds = other.hitbox();
                let point = if bounds.contains(eye) {
                    eye
                } else {
                    bounds.clip(eye, target)?
                };
                Some((other, point.distance_squared(eye)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((other, _)) = hit else {
            return Interaction::None;
        };
        let y = (other.position.y - mob.position.y).abs();
        if matches!(other.species(), Species::Cat | Species::Wolf) && y < 0.6 {
            Interaction::Pet(other.id)
        } else if other.kind.id == "minecraft:player" && other.extra.crouching && y < 0.3 {
            Interaction::Hug
        } else {
            Interaction::None
        }
    }

    pub(in crate::game) fn nea_world_maps(
        &mut self,
        camera: DVec3,
        alpha: f64,
        local: bool,
        out: &mut Vec<Vertex>,
    ) {
        let settings = &self.atlas_ports.nea;
        if !self.atlas_port_on(nea::ID)
            || local && !self.player_model_shown()
            || !(settings.enable_in_world_map_rendering || settings.pet_animation)
        {
            return;
        }
        let mut maps = Vec::new();
        let mut petted = Vec::new();
        let scale = self.view_scale();
        let players: &[Mob] = if local {
            self.player_model.as_slice()
        } else {
            &self.mobs
        };
        for mob in players {
            if !local && self.hides_as_camera(mob.id) {
                continue;
            }
            let Some(runtime) = &mob.extra.nea else {
                continue;
            };
            if mob.extra.spectator || !render::layers_shown(mob) {
                continue;
            }
            if !local {
                let (width, height, _) = mob.dims();
                let range = (2.0 * width + height) / 3.0 * 640.0 * scale;
                let offset = DVec3::new(mob.position.x, mob.position.y, mob.position.z) - camera;
                if offset.length_squared() >= range * range {
                    continue;
                }
                if let Some(view) = &self.view_frustum {
                    let (lo, hi) = super::super::entity_culling::cull_box(mob, alpha);
                    if !view.intersects(
                        (lo - camera - DVec3::splat(0.5)).as_vec3(),
                        (hi - camera + DVec3::splat(0.5)).as_vec3(),
                    ) {
                        continue;
                    }
                }
            }
            if let Some(target) = runtime.pet_target(mob) {
                petted.push(target);
            }
            for off in [false, true] {
                if !runtime.map_replaces_item(mob, off) {
                    continue;
                }
                let Some(stack) = self
                    .nea_stack(mob, local, off)
                    .filter(|stack| stack.item.as_ref() == "minecraft:filled_map")
                else {
                    continue;
                };
                let left = off != mob.main_arm_left();
                let Some(hand) = render::held_item_transform(
                    mob,
                    alpha as f32,
                    camera,
                    self.res.mob_data(),
                    left,
                ) else {
                    continue;
                };
                let matrix = map_transform(hand, off, left, mob.extra.off_hand.is_some());
                let [x, y, z] = mob.light_probe(alpha);
                let light = self.world.light(x, y, z);
                let block_light = if mob.fire_ticks > 0 { 15 } else { light & 15 };
                let packed = (u32::from(light >> 4) * 16) | ((u32::from(block_light) * 16) << 8);
                maps.push((mob.id, super::super::maps::map_id(&stack), matrix, packed));
            }
        }
        for pet in petted {
            if self.particles.random().next_double() < 0.005 {
                self.entity_event_particles(pet, 18);
            }
        }
        for (id, map, matrix, light) in maps {
            if !local {
                self.mark_motion(out.len(), (1 << 32) | u64::from(id));
                self.mark_entity(out.len(), "minecraft:player");
            }
            self.nea_map_sheet(map, matrix, light, out);
        }
    }

    fn nea_map_sheet(&mut self, id: Option<i32>, m: Mat4, light: u32, out: &mut Vec<Vertex>) {
        let data = id.filter(|&id| self.map(id).is_some());
        let mut side = |texture: &str, reverse: bool, depth: f32| {
            let Some(r) = self.gui.atlas.sprites.get(texture) else {
                return;
            };
            let quad = [
                ([-7.0, 135.0, depth], [r.u0, r.v1]),
                ([135.0, 135.0, depth], [r.u1, r.v1]),
                ([135.0, -7.0, depth], [r.u1, r.v0]),
                ([-7.0, -7.0, depth], [r.u0, r.v0]),
            ];
            for (c, uv) in if reverse {
                [quad[3], quad[2], quad[1], quad[0]]
            } else {
                quad
            } {
                out.push(Vertex {
                    normal: [0; 4],
                    pos: m.transform_point3(FVec3::from_array(c)).to_array(),
                    uv,
                    layer: 0,
                    color: 0xFFFF_FFFF,
                    light,
                    glint_uv: [0.0, 0.0],
                });
            }
        };
        side(
            if data.is_some() {
                "map/map_background_checkerboard"
            } else {
                "map/map_background"
            },
            false,
            0.0,
        );
        side("map/map_background", true, 0.001);
        if let Some(id) = data {
            self.map_vertices(id, false, m, light, out);
        }
    }
}

fn map_transform(hand: Mat4, off: bool, left: bool, other_hand: bool) -> Mat4 {
    let x = if left { -0.0625 } else { 0.0625 };
    let yaw = |d: f32| Mat4::from_rotation_y(d.to_radians());
    let roll = |d: f32| Mat4::from_rotation_z(d.to_radians());
    let at = |x, y, z| Mat4::from_translation(FVec3::new(x, y, z));
    let scale = |s| Mat4::from_scale(FVec3::splat(s));
    let small = off || other_hand;
    let placement = if off {
        yaw(20.0) * at(x, 0.125, -0.625)
    } else {
        yaw(25.0) * roll(10.0) * at(x, if other_hand { 0.09 } else { 0.24 }, -0.625)
    };
    let map = if small {
        yaw(160.0) * roll(180.0) * scale(0.38) * at(-0.1, -1.2, 0.0) * scale(0.0098125)
    } else if left {
        yaw(154.5) * roll(166.5) * scale(0.38) * at(0.585, -1.225, 0.15) * scale(0.0138125)
    } else {
        yaw(155.0) * roll(213.5) * scale(0.38) * at(-0.955, -1.8, 0.0) * scale(0.0138125)
    };
    hand * at(-x, -0.125, 0.625) * placement * map
}
