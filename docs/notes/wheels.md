# Running gear (`asset_gen::wheels`)

Everything a vehicle stands on, made in Rust from the shell table: `running_gear(shell, drivetrain,
rim_style(shell, &paint))` returns a flat list of `GearPart`s. A part hangs on an `Anchor` (a wheel, or one
tank track), has a `Turn` (still, rolls, belt, fan), a `When` (tyre popped or not), one surface and its
shapes with four levels of detail. Turning simulation state into transforms: `gear.anchor_pose`,
`part.pose`, `part.shape_at`.

## Decisions

* Right wheels are modelled, left ones are the same mesh turned round (`GearPart::rest`), so letters stay
  readable and memory is shared. Parts that only steer (caliper, hub, flat tyre) are mirrored instead.
* Generators make only the finest level; the rest comes from `simplify::levels`.
* Tyres: a superellipse section (`section.rs`) turned around the axle, blocks stand on it as closed
  shapes of their own.
* Rims come from three builders: `plate.rs` (cast centres, any relief around windows), `rim/pressed.rs`
  (steel wheels: a turned line with windows in one straight stretch), `stamp.rs` (flat plates of equal
  sectors: toothed rings, webs, flanges). All give one closed surface.
* `kit::finish` weights normals by the size of the faces: flat stays flat, the rounded edge takes the turn.
* Words on a side wall sit between the lugs' ends and the rim; biters leave them free (`under_a_word`).
* Belts (`track/`): the line around the wheels is made of arcs and sagging spans (`path.rs`), pins sit on
  it at equal distances, the length of a link is adjusted a little so that a whole number fits, and the
  sprocket gets the radius on which its teeth meet the pins. Links have four hand-drawn levels, because a
  simplifier would treat every link differently and the eight shapes would shimmer.
* Tank belts are symmetric, so left and right share the shapes. The belt follows the mean line of its road
  wheels (`track_ride`); every road wheel then moves a little on its own.
* `shape_at` shows the nearest of the eight shapes, so the pins stay within a sixteenth of a link of the
  teeth of the sprocket, which turns smoothly.
* There is no rim menu: `rim_style` picks design and finish from shell and paint job. `RimFinish::painted`
  is for wheels inside a belt, roller wheels and pads: in accent colour they show between the rubber.
* Popped tyres do not turn, their flat side stays at the bottom. The rim and a set of torn strips do.
* No suspension parts here: every vehicle model brings its own arms, shocks and shafts. Forkful has upright
  slots in its flanks instead; the axle stub of the roller wheel ends in them. The hub carrier of an
  ordinary wheel ends at the inner edge of the tyre.
* Skiff's pads sit in the round seats of its base plate (`PAD_IN_SKIRT`, `PAD_INBOARD`), agreed with v-loader.

## Looking at it

`tools/game shot captures/x.png --scene viewer --model wheels:big_gulch:knobby --rt reference --camera
"4,3,6:2,1.7,2.6:26"`. More words after further colons: `popped`, `matte`, `flake`, the name of a rim design
(`deepdish`), `step3` (belts). A fixed camera stops the turntable, so the
reference lighting can add up.
