//! The plain look: the average colour with a little unevenness.

use crate::look::look;
use crate::surface::Surface;
use crate::textures::maps::{Maps, Texel};
use crate::textures::recipe::Ctx;

/// Average colour, roughness and metallic of the kind with soft blotches.
pub fn plain(ctx: &Ctx) -> Maps {
    let l = look(Surface::new(ctx.kind));
    let base = [l.color.red, l.color.green, l.color.blue];
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let blotch = ctx.fbm(p.u, p.v, 6.0, 4, 1);
        let k = 1.0 + 0.08 * blotch;
        Texel {
            albedo: base.map(|c| (c * k).min(1.0)),
            mask: 1.0,
            rough: (l.roughness + 0.05 * blotch).clamp(0.03, 1.0),
            metal: l.metallic,
            ..Texel::default()
        }
    });
    maps
}
