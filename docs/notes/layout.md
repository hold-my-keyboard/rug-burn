# layout: The Kid's Bedroom

Files: `crates/arena_bedroom` and `core_sim/src/{arena,nav}.rs`.

## How it works

* `plan.rs` holds every size and place. `level/` builds the room as plain data (`Level`): one file per area (`bed`,
  `helix`, `desk`, `shelf`, `dresser`, `spans`, `closet`, `south`, `floor`) adds its solids and its nav nodes together.
* `level/kit.rs`: `Kit::road(&Route, &Road)` builds what cars drive on. `Road::track` = orange snap track with rails,
  towers, clamps and boosters (`asset_gen::toys::track`), `Road::{ruler, steel, notebook, cardboard}` = one long thing
  bent over the edges it leans on (`asset_gen::sweep::bend`). Distances of `open`, `clamped`, `booster` are measured on
  the plan. A route comes from `route::Draft` (go, left, right, shift, finish); crests are rounded over 6 units.
* Tracks are 12 wide (the drawer road 10, there is no more room between the clothes and the handles) and **open like a
  funnel** toward an end with an apron: 5 wider at the lip, over 15 units (`Road::opens` for another funnel). `Kit::mouth` puts
  flared boards in front of a track that one has to hit at speed (both sides of the orange track, the outside of the turn at
  the drawer road).
* **The turn onto the drawer road** is a hairpin on the floor in front of the desk. The funnel there is 18 wide and 38 long,
  the gate before it lies far to the left so that one swings wide, and one more gate stands in the mouth itself. The places
  `dr_west`, `dr_turn` and `dr_foot` lead bots along the widest curve that fits in. In four races of four minutes eight
  bots used to lose 71 s there, and every fifth try missed the road; now they lose 9 s, and every eleventh try misses it.
* **Where cars used to fall**: `league --mode race` lists it (`cars fell off here`). Three places made up most of it. The
  inner side of the windy track was open where the fan blows; it has a rail now and the fan is a push, not a throw. The north
  edge of the dresser has a rail up to the mouth of that track. And the two lines down the quilt were not joined, so bots
  turned off to the side in the middle of the slope. From 1.2 falls per car and race to 0.75
  (sixteen races of eight bots; among twelve it is 1.1). The first version had 3.8.
* `Lane::middle` hands the middle of every road to the game (`ArenaInfo::lanes`) for the lane help in the steering.
  `Road::filled_to(base)` closes the space below a road for the physics; `skirt` in the same file shows it as walls of
  cardboard, 1.4 behind the edges, so that nobody stops in front of nothing.
* **A track lifts itself** wherever something solid is less than 6.5 above the foot of its edge (half its width + 1 beside the
  middle, 0.78 below the road), and its towers stand on whatever they find. `Kit::keep_free` lists the boxes in which nothing counts as
  ground for either: the clothes beside the drawer road, the crook of its bend, the east door of the closet, the strip north
  of the dresser. Whoever puts something next to a road adds a box or looks at the unit test in `level/dresser.rs`.
* `level/stacks.rs`: piles of books, shirts, a towel and shoeboxes that end exactly at a height. Clothes that reach out
  over the rims of a drawer are `shirts_over_rims`: the lowest layer ends inside the side walls. It used to end flush with
  the outside of the wood, at a very flat angle, and the two came out of each other in wedges. `level/props.rs`: loose
  things.
* `level/dress/` belongs to furniture (`walls`), soft (`soft`) and toys (`toys`); `prints` lays out the paper, none of it solid.
* `level/world.rs`: `StaticWorld` answers "how high is the ground, is this free, can a car roll from A to B" without a
  physics world. The builder settles nodes, spawns, pads, gates and props with it. Its meshes are plain skins; the ones in the
  physics are prepared against catching wheels on seams, and that gives them an inside (all of the space below the quilt).
* `level/crown.rs`: **the physics looks at four corners of a face, however many it has.** The top of the rug has twelve, so
  less than a hundredth of it counted, and every block on the rug stood on a single point: once woken it tipped, was pushed
  up, and shook for ever. Hulls now keep the four best corners of a wide face where they are, and the strips outside fall away
  by less than two degrees, which makes them faces of their own (0.05 lower at the rim of the rug, 0.1 on the seat of the
  chair). In the room that goes for what looks up, on toys for all sides. A unit test asks for it everywhere.
* `level/places.rs`: the first free-for-all spawn is the finest, the player of a new match gets it. Every start has 80 free
  units in front of it; `every_start_looks_into_the_room` measures that. The pickups are set there too. Some hang where only
  those who fly get (`air`): the supercharge pads, two boost bottles and trails of fuel from one high place to the next (`TRAILS`).
* `Level::problems` lists every mistake found while building: steps and low ceilings on roads, nodes in the air, places
  nobody can leave. A test wants it empty. The game logs them as warnings.
* `lib.rs` spawns everything solid in `Startup`. `look.rs` makes meshes and their simpler versions on worker threads and
  moves them in bit by bit; `Furnishing { done, all, wait }` is for the loading screen, which lets them wait until it
  is in the window itself.
* `props.rs`: `PropHome::returns_in` alone says whether a prop is there; every role hides from that number. What stands
  together (a `Cluster`) comes back together: 25 s after something in it broke, 45 s after it was only pushed over, and
  only while nobody looks or stands there. Things are held in their place for three ticks and then sleep. In the tick in
  which they fall asleep nothing may be written to them, or the physics wakes them at once and towers creep. The authority
  also starts the marbles again. `PropId` = place in `Level::props`, the same with and without meshes.
* What a car has knocked over must fall asleep by itself, and does within fifteen seconds. Two more things keep it awake if
  nobody minds them: the physics goes on using the speed of the first impact while a thing hardly moves, so balls hopped for
  ever (`core_sim/src/bounce.rs` works that speed out anew in every tick), and a ball on a level floor never stops rolling
  (`ROLLING_OUT` brakes its spin, not its flight).
* `level/props.rs`: a cluster looks for room by itself, up to 20 around its place on the plan. So new things may be put
  into the room without moving the loose ones. If it finds none, that is a line in `Level::problems`.
* `movers.rs`: fan and booster rollers follow `ArenaClock`.
* `clothes.rs`: the clothes in the closet as numbers, `hanging.rs` shows them. They do not know the furniture, so each has a
  **reach** to both sides: the bathrobe once swung through the pine shelf beside it whenever a car had pushed it, 28 units
  out of the other side. The two long ones hang in gaps of 10 between shoeboxes. They are flat and small enough for that,
  and before one swings its hem goes up over the boxes. Neighbours push each other along.

## Tools

* `cargo run -p arena_bedroom --example plan -- --out captures/plan.png [--top 40] [--bare]`: map from above and all problems.
* `--example probe -- --x " -20,20" --z "0,40" --step 2 [--top 40]`: grid of ground heights. `--example stats`: counts and times.
* `tools/game test arena_bedroom links:: --no-capture`: a follower drives every link with every shell that may use
  it. `GAME_SHELLS=dustmite,longhaul` picks shells, `GAME_LINK="hx3 hb1"` traces one link.
* `tools/game test arena_bedroom drops::`: cars fall on a grid over the whole room and must drive away. `GAME_SHELLS=all`.
* `pockets::`: searches the whole room for places that a car drives or falls into and cannot leave, with the smallest,
  the highest and the widest car. No physics, only a grid of all spots where the car fits and the ways between them, so it
  takes five seconds. It also prints the places a car only gets into when it is thrown there. `drops` does not see a pit in
  which a car can still move: there 8 units count as away.
* `--example settle -- --scene topple`: does everything come to rest again? Wakes, pushes, drops, blasts or scatters all loose
  things, or sends cars through them, and names whoever still moves in the last five seconds. `--trace 12` follows one thing
  with all its contacts.
* `--example walls`: invisible walls, and things one drives through. `--example whatis -- 187,11.7,-8` names what is at a place.
* `cloth::`: no cloth goes through furniture or lies in one plane with it, in the room and in the closet at every
  swing. `--example clip` lists such places with numbers, `-- --closet` prints how far each garment can swing (for the lists
  in `clothes.rs`), and `-- --picture out.png --camera "x,y,z:tx,ty,tz"` draws the room in plain colours in a second, without a
  graphics card.
* `links::` and `drops::` take three shells unless told otherwise; all twelve take seven minutes for the links.

## Decisions

* The orange track is one-way from the desk to the bed: its booster would throw back whoever comes the other way.
* The slid-off quilt is a one-way slide: heavy cars cannot climb 30 degrees of cloth. Three other ways lead up.
* Low cars stop at a step of 0.3, so roads are level before the edge they lean on, and clothes beside a road end at the
  height of its deck.
* No bean bag: every corner has a lane.
* A floor node of the grid moves over by 8 to get off an edge or a cloth. If no way leads to it from a node with a name of
  its own, it is left out, also when it has neighbours that nobody reaches either.
* Slots between furniture and wall that swallow cars are filled with something to be seen: a folded moving box behind the
  nightstand and behind the storage bins, a long wedge cushion between the quilt and the wall, a second notebook beside the
  ramps at both ends of the bookshelf. That one is a `Kit::verge`: as high as the road beside it, but no lane, so nobody is
  led along it. What stops cars is always to be seen: three books lie on the row between the desk's two flights, exactly as
  high as the barrier there.
* Large things near a wall stand against it, or the widest car (5.4) fits past them. What lies in between holds cars: behind
  the toy crane, the boot and the dinosaurs it used to. The frame of the crane is a cage as well, so for the physics it is a
  solid block (`Kit::blocker`).
* From the drawers nobody drops from the stage to the clothes below any more: eight of twelve cars ended on their roofs.
* The bots drive around the snake and the whale, not over them. The scarf is `Air`: cars push through it.
