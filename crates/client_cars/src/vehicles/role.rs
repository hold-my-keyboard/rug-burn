//! What the nodes of a model are for. Decided once, when a model is loaded, from their names (see
//! `docs/ART.md` and `docs/notes/assembly.md`).

use asset_gen::model::{ModelData, ModelNode};
use asset_gen::surface::SurfaceKind;
use asset_gen::weapons::{WeaponModel, WeaponNode};
use bevy::prelude::*;
use core_sim::combat::PartId;
use core_sim::shells::WheelSpec;

/// A corner of the car. Also the ending of the node names `Arm_FL`, `Shock_RR` and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
}

impl Corner {
    pub fn from_suffix(text: &str) -> Option<Self> {
        Some(match text {
            "FL" => Self::FrontLeft,
            "FR" => Self::FrontRight,
            "RL" => Self::RearLeft,
            "RR" => Self::RearRight,
            _ => return None,
        })
    }

    pub fn is_front(self) -> bool {
        matches!(self, Self::FrontLeft | Self::FrontRight)
    }

    pub fn is_left(self) -> bool {
        matches!(self, Self::FrontLeft | Self::RearLeft)
    }

    /// The wheel of a shell in this corner: the front-most or rear-most one on that side.
    pub fn wheel(self, wheels: &[WheelSpec]) -> Option<usize> {
        let towards_end = if self.is_front() { -1.0 } else { 1.0 };
        wheels
            .iter()
            .enumerate()
            .filter(|(_, w)| (w.pos.x < 0.0) == self.is_left())
            .max_by(|(_, a), (_, b)| (a.pos.z * towards_end).total_cmp(&(b.pos.z * towards_end)))
            .map(|(i, _)| i)
    }
}

/// Which wheel a suspension part belongs to: `Arm_FL` names a corner, `Arm_3` an entry of the wheel
/// table (tanks have more wheels than corners).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    Corner(Corner),
    Wheel(u8),
}

impl Station {
    fn parse(text: &str) -> Option<Self> {
        Corner::from_suffix(text)
            .map(Self::Corner)
            .or_else(|| text.parse().ok().map(Self::Wheel))
    }

    /// Index into the wheel table of the shell.
    pub fn wheel(self, wheels: &[WheelSpec]) -> Option<usize> {
        match self {
            Self::Corner(corner) => corner.wheel(wheels),
            Self::Wheel(n) => Some(usize::from(n)).filter(|n| *n < wheels.len()),
        }
    }
}

/// What a node of a model does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Nothing happens to it: it is melted into its parent.
    Plain,
    Body,
    /// Comes off when destroyed.
    Part(PartId),
    /// Tank turret: yaws and carries the gun.
    Turret,
    /// Suspension arm: swings with its wheel.
    Arm(Station),
    /// Upright between arms and wheel: only rises with it.
    Hub(Station),
    /// Solid axle: follows the pair of wheels at its place.
    Axle,
    /// Spring strut: its upper end is fixed, its lower end follows the suspension.
    Shock(Station),
    /// Rod between the body and the wheel or axle.
    Link(Station),
    /// Drive shaft to an axle: a link that turns.
    Shaft,
    /// Marks the far end of the arm, strut or rod it hangs on.
    End,
    /// End piece of a strut that keeps its shape while the spring is squeezed.
    StrutEnd,
    /// Part of a mast or boom: goes to the pose of its sibling [`Role::Open`] as the lift rises.
    Lift,
    /// Half of a grapple: open while the lift is up and nothing is held.
    Claw,
    /// `X_Open` marks where its sibling `X` goes.
    Open,
    /// The tines of a forklift. A plow takes their place.
    Forks,
    /// Turns all the time around this axis of the game (fans, propellers).
    Spin(Vec3),
    /// The wind-up key of a tin toy: turns slowly, faster while driving.
    Key(Vec3),
    /// Sways on its stem when the car accelerates.
    Antenna,
    /// Exhaust pipe: shakes with the engine.
    Exhaust,
    /// Blinking warning light.
    Beacon,
    /// Air rudder behind a propeller: turns around its post when the car turns.
    Rudder,
    /// The pivot of one wheel: it rises and falls with the suspension and steers.
    Wheel(u8),
    /// The pivot of the track along one side of a tank.
    Belt {
        right: bool,
    },
    /// Entry of the parts list of a [`RunningGear`](asset_gen::wheels::RunningGear).
    Gear(u16),
    /// A node of a weapon that moves, lights up or disappears; `asset_gen::weapons` knows how.
    Weapon,
}

impl Role {
    pub fn of(name: &str) -> Self {
        // Blender appends `.001` to names it has seen before.
        let name = name.split('.').next().unwrap_or(name);
        if let Some(part) = PartId::ALL
            .into_iter()
            .find(|p| p.node_name() == Some(name))
        {
            return Self::Part(part);
        }
        if name.ends_with("_Open") {
            return Self::Open;
        }
        let (kind, rest) = name.split_once('_').unwrap_or((name, ""));
        let bolted = matches!(kind, "Arm" | "Shock" | "Link" | "Shaft");
        if bolted && rest.ends_with("_End") {
            return Self::End;
        }
        let first = rest.split('_').next().unwrap_or(rest);
        let station = || Station::parse(first);
        let axis = || match rest.chars().next() {
            Some('X') => Some(Vec3::X),
            Some('Y') => Some(Vec3::Y),
            Some('Z') => Some(Vec3::Z),
            _ => None,
        };
        let found = match kind {
            "Arm" => station().map(Self::Arm),
            "Hub" => station().map(Self::Hub),
            "Shock" => station().map(Self::Shock),
            "Link" => station().map(Self::Link),
            "Shaft" => Some(Self::Shaft),
            "Axle" => Some(Self::Axle),
            "Spin" if rest.contains("Key") => axis().map(Self::Key),
            "Spin" => axis().map(Self::Spin),
            "Body" => Some(Self::Body),
            "Turret" => Some(Self::Turret),
            _ if kind.starts_with("Lift") => Some(Self::Lift),
            "Claw" => Some(Self::Claw),
            "Forks" => Some(Self::Forks),
            "Antenna" => Some(Self::Antenna),
            "Exhaust" => Some(Self::Exhaust),
            "Beacon" => Some(Self::Beacon),
            "Rudder" => Some(Self::Rudder),
            _ => None,
        };
        found.unwrap_or(Self::Plain)
    }

    /// Parts that are aimed at their [`Role::End`] and stretched to reach it.
    pub fn is_strut(self) -> bool {
        matches!(self, Self::Shock(_) | Self::Link(_) | Self::Shaft)
    }
}

/// What a lens or a hot piece of metal is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Head,
    /// White lens at the back.
    Reverse,
    /// Red: dim with the headlights, bright when braking.
    Tail,
    /// Amber marker: on with the headlights.
    Marker,
    /// Blinks all the time.
    Beacon,
    /// Exhaust tip that glows when the vehicle is hot.
    Hot,
    /// Light tubes under the car, hover pads, instruments: on as long as there is power, brighter with
    /// the boost.
    Neon,
}

impl Lamp {
    /// Decided by the material, and for white lenses by the end of the car they sit on. `at` is the
    /// place in the axes of the car.
    pub fn of(kind: SurfaceKind, role: Role, at: Vec3) -> Option<Self> {
        Some(match kind {
            SurfaceKind::HeadlightLens if at.z > 0.0 => Self::Reverse,
            SurfaceKind::HeadlightLens => Self::Head,
            SurfaceKind::TaillightLens => Self::Tail,
            SurfaceKind::SignalLens if role == Role::Beacon => Self::Beacon,
            SurfaceKind::SignalLens => Self::Marker,
            SurfaceKind::HotMetal => Self::Hot,
            SurfaceKind::EnergyGlow | SurfaceKind::ColorGlow => Self::Neon,
            _ => return None,
        })
    }
}

/// The roles of the nodes of a body.
pub fn vehicle_roles(data: &ModelData) -> Vec<Role> {
    data.nodes
        .iter()
        .map(|node| {
            let parent = node.parent.map(|p| data.nodes[p].name.as_str());
            let strut_end = parent
                .filter(|p| p.starts_with("Shock_"))
                .and_then(|p| node.name.strip_prefix(p))
                .is_some_and(|rest| matches!(rest, "_Upper" | "_Lower"));
            if strut_end {
                Role::StrutEnd
            } else {
                Role::of(&node.name)
            }
        })
        .collect()
}

/// The roles of the nodes of a weapon: everything `asset_gen::weapons` does something with has to
/// stay a node of its own.
pub fn weapon_roles(slug: &str, data: &ModelData) -> Vec<Role> {
    // `X` moves to its sibling `X_Open` in use, and to `X_Low` as the magazine empties.
    let guide = |name: &str| {
        name.strip_suffix("_Open")
            .or_else(|| name.strip_suffix("_Low"))
            .map(str::to_owned)
    };
    let jobs = WeaponModel::from_data(slug, skeleton(data)).jobs;
    data.nodes
        .iter()
        .zip(jobs)
        .map(|(node, job)| {
            let guided = data.nodes.iter().any(|other| {
                other.parent == node.parent && guide(&other.name).as_ref() == Some(&node.name)
            });
            if job != WeaponNode::Fixed || guided || guide(&node.name).is_some() {
                Role::Weapon
            } else {
                Role::Plain
            }
        })
        .collect()
}

/// The node tree of a model without its meshes.
pub fn skeleton(data: &ModelData) -> ModelData {
    ModelData {
        nodes: data
            .nodes
            .iter()
            .map(|n| ModelNode {
                name: n.name.clone(),
                parent: n.parent,
                transform: n.transform,
                lods: Vec::new(),
            })
            .collect(),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::shells::Shell;

    #[test]
    fn node_names_decide_the_role() {
        let front_left = Station::Corner(Corner::FrontLeft);
        for (name, role) in [
            ("Body", Role::Body),
            ("Part_Hood", Role::Part(PartId::Hood)),
            ("Part_Hood.001", Role::Part(PartId::Hood)),
            ("Arm_FL", Role::Arm(front_left)),
            ("Arm_FL_Upper", Role::Arm(front_left)),
            ("Arm_FL_Upper_End", Role::End),
            ("Arm_7", Role::Arm(Station::Wheel(7))),
            ("Shock_FL_A", Role::Shock(front_left)),
            ("Shock_FL_A_End", Role::End),
            ("Shock_FL_End", Role::End),
            ("Link_FL_TieRod", Role::Link(front_left)),
            ("Hub_FL", Role::Hub(front_left)),
            ("Shaft_R", Role::Shaft),
            ("Axle_R2", Role::Axle),
            ("Spin_Y_Fan", Role::Spin(Vec3::Y)),
            ("Rudder_L", Role::Rudder),
            ("Spin_Z_Key", Role::Key(Vec3::Z)),
            ("Antenna_0", Role::Antenna),
            ("Exhaust_L", Role::Exhaust),
            ("Rudder_R", Role::Rudder),
            ("Grille", Role::Plain),
            ("Shock_XX", Role::Plain),
            ("High_End", Role::Plain),
        ] {
            assert_eq!(Role::of(name), role, "{name}");
        }
    }

    #[test]
    fn corners_find_the_outermost_wheels() {
        let wheels = Shell::Longhaul.spec().wheels;
        let front = Corner::FrontLeft.wheel(wheels).unwrap();
        let rear = Corner::RearRight.wheel(wheels).unwrap();
        assert!(wheels[front].pos.z < 0.0 && wheels[front].pos.x < 0.0);
        assert!(wheels[rear].pos.z > 4.0 && wheels[rear].pos.x > 0.0);
        assert_eq!(Station::Wheel(3).wheel(wheels), Some(3));
        assert_eq!(Station::Wheel(9).wheel(wheels), None);
    }

    fn tree(nodes: &[(&str, Option<usize>)]) -> ModelData {
        ModelData {
            nodes: nodes
                .iter()
                .map(|(name, parent)| ModelNode {
                    name: (*name).into(),
                    parent: *parent,
                    ..default()
                })
                .collect(),
            ..default()
        }
    }

    #[test]
    fn end_pieces_belong_to_struts_only() {
        let data = tree(&[
            ("Shock_FL", None),
            ("Shock_FL_Upper", Some(0)),
            ("Link_FL_Upper", None),
        ]);
        let roles = vehicle_roles(&data);
        assert_eq!(roles[1], Role::StrutEnd);
        assert!(roles[2].is_strut());
    }

    #[test]
    fn weapons_keep_what_moves_and_melt_the_rest() {
        let data = tree(&[
            ("Base", None),
            ("Yoke", Some(0)),
            ("Pitch", Some(0)),
            ("Lid_L", Some(0)),
            ("Lid_L_Open", Some(0)),
            ("Follower", Some(0)),
            ("Follower_Low", Some(0)),
            ("Ammo_2", Some(0)),
        ]);
        let kept: Vec<bool> = weapon_roles("test", &data)
            .into_iter()
            .map(|role| role == Role::Weapon)
            .collect();
        assert_eq!(kept, [false, false, true, true, true, true, true, true]);
    }
}
