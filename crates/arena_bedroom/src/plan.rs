//! The floor plan: where every big thing in the bedroom stands, in centimetres.
//!
//! `+X` is east, `+Z` is south, `Y` is up, the floor is `y = 0`. The generators in `asset_gen` build
//! furniture to these sizes and the layout places everything relative to them.

use bevy::prelude::*;

/// An axis-aligned block of space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub min: Vec3,
    pub max: Vec3,
}

impl Span {
    pub const fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    pub fn center(self) -> Vec3 {
        (self.min + self.max) / 2.0
    }

    pub fn size(self) -> Vec3 {
        self.max - self.min
    }

    pub fn contains(self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    /// Middle of the bottom face, where generators put their origin.
    pub fn base(self) -> Vec3 {
        self.center().with_y(self.min.y)
    }
}

pub const fn span(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> Span {
    Span::new(Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1))
}

/// Inside of the four walls.
pub const ROOM: Span = span(-240.0, 0.0, -210.0, 240.0, 250.0, 210.0);

/// Single bed along the west wall, headboard to the north. The top of the frame's side rails is at
/// 30; the space below, from the floor to 26, is the Under-the-Bed Cavern.
pub const BED: Span = span(-238.0, 0.0, -96.0, -128.0, 96.0, 116.0);
/// Drivable height of the made bed.
pub const BED_TOP: f32 = 52.0;
/// Free height under the bed.
pub const BED_CLEARANCE: f32 = 26.0;
/// Edge length of the square bed posts, one in each corner of [`BED`].
pub const BED_POST: f32 = 7.0;

/// Nightstand between the headboard and the north wall, with a glowing alarm clock.
pub const NIGHTSTAND: Span = span(-236.0, 0.0, -152.0, -194.0, 50.0, -108.0);

/// Bookshelf on the north wall. Shelf boards are at [`SHELF_HEIGHTS`].
pub const BOOKSHELF: Span = span(-92.0, 0.0, -208.0, 4.0, 190.0, -178.0);
/// Top faces of the shelf boards. The third one lines up with the desk; above it is a tall
/// compartment that cars climb through.
pub const SHELF_HEIGHTS: [f32; 4] = [8.0, 41.0, 75.0, 146.0];

/// Study desk on the north wall, below the window.
pub const DESK: Span = span(24.0, 0.0, -208.0, 164.0, 75.0, -146.0);

/// Desk chair, turned away. Legs are obstacles, the seat is a stepping stone.
pub const CHAIR: Span = span(70.0, 0.0, -138.0, 114.0, 88.0, -94.0);
pub const CHAIR_SEAT: f32 = 45.0;

/// Dresser on the east wall, drawers pull out to the west. Four rows, two columns.
pub const DRESSER: Span = span(192.0, 0.0, -62.0, 238.0, 84.0, 58.0);
pub const DRESSER_ROWS: usize = 4;
pub const DRESSER_COLUMNS: usize = 2;
/// How far each drawer is pulled out: `[row from the bottom][north column, south column]`. The
/// bottom row is a long step at 25, the third drawer of the south column a landing at 62.
pub const DRAWER_PULL: [[f32; 2]; 4] = [[38.0, 28.0], [0.0, 0.0], [0.0, 24.0], [0.0, 0.0]];

/// Closet: a recess in the south wall behind open sliding doors.
pub const CLOSET: Span = span(56.0, 0.0, 210.0, 206.0, 205.0, 270.0);

/// Shag rug in the middle of the room, 1.2 thick with a rounded lip.
pub const RUG: Span = span(-104.0, 0.0, -84.0, 122.0, 1.2, 96.0);

/// Window in the north wall above the desk. The sun comes in here through the blinds.
pub const WINDOW: Span = span(34.0, 98.0, -216.0, 158.0, 218.0, -210.0);
/// Direction the sunlight travels.
pub const SUN_DIRECTION: Vec3 = Vec3::new(-0.42, -0.62, 0.66);

/// Milky plastic storage bins in the south-west corner: two stacked in the west, one beside them.
pub const BINS: Span = span(-236.0, 0.0, 146.0, -140.0, 44.0, 206.0);
/// Width, height with lid, and depth of one bin.
pub const BIN: Vec3 = Vec3::new(48.0, 22.0, 60.0);

/// Toy chest in the north-east corner. The fan stands on its lid.
pub const CHEST: Span = span(176.0, 0.0, -206.0, 238.0, 40.0, -166.0);

/// The closet's sliding doors, both parked in the middle: a way in at each end.
pub const CLOSET_DOORS: Span = span(93.0, 0.0, 210.5, 168.0, 204.0, 214.0);
/// Shelf board in the east half of the closet.
pub const LOFT: Span = span(160.0, 38.0, 214.0, 206.0, 40.0, 270.0);

/// The bulb of the desk lamp, and the spot on the desk it shines on.
pub const DESK_LAMP_BULB: Vec3 = Vec3::new(140.0, 116.0, -186.0);
pub const DESK_LAMP_TARGET: Vec3 = Vec3::new(108.0, 75.0, -170.0);
/// The socket of the night light on the west wall, just behind the foot of the bed.
pub const NIGHT_LIGHT: Vec3 = Vec3::new(-240.0, 13.0, 129.0);

/// Room door in the south wall, closed.
pub const DOOR: Span = span(-96.0, 0.0, 208.0, -10.0, 205.0, 212.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furniture_is_inside_the_room_and_does_not_overlap() {
        let pieces = [
            ("bed", BED),
            ("nightstand", NIGHTSTAND),
            ("bookshelf", BOOKSHELF),
            ("desk", DESK),
            ("chair", CHAIR),
            ("dresser", DRESSER),
            ("bins", BINS),
            ("chest", CHEST),
        ];
        for (i, (name, a)) in pieces.iter().enumerate() {
            assert!(
                ROOM.contains(a.min) && ROOM.contains(a.max),
                "{name} sticks out"
            );
            for (other, b) in &pieces[i + 1..] {
                let apart = a.max.cmple(b.min).any() || b.max.cmple(a.min).any();
                assert!(apart, "{name} overlaps {other}");
            }
        }
    }

    #[test]
    fn the_desk_meets_a_shelf() {
        assert!(SHELF_HEIGHTS.iter().any(|h| (h - DESK.max.y).abs() < 0.5));
    }
}
