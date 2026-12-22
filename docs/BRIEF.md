<!-- The design brief as given. Later decision: Blender may be used for models. -->

# MASTER ENGINEERING & GAME DESIGN PROMPT: "SCALE 64: ROOM RAIDERS" (WORKING TITLE)
**Target Engine:** Bevy 0.20 (Rust, ECS, BSN) on Vulkan (`wgpu`) with Real-Time Ray Tracing (Bevy Solari + Hybrid Fallback)
**Genre:** Oversized-Room Vehicular Combat Arena (Original IP inspired by Micro Machines + Twisted Metal — strictly non-copyrighted)
**Directive:** Do NOT summarize, stub, or leave `todo!()` placeholders. Design and implement a production-grade, multi-crate Rust workspace with full physics, modular vehicle customization, high-detail procedural/PBR assets, authoritative multiplayer + tactical bot AI, and hardware-scaled ray tracing.

---

## 1. HARDWARE TARGETS & RENDERING ARCHITECTURE (VULKAN + RAY TRACING)
You must architect the renderer around **Bevy 0.20 on the Vulkan backend** with **Bevy Solari** (real-time path/ray tracing with unified ReSTIR and denoising) plus a configurable hybrid raster+RT pipeline so the game scales cleanly across three explicit hardware tiers:

| Tier | Target GPU | Resolution | Target FPS | Rendering Configuration |
| :--- | :--- | :--- | :--- | :--- |
| **Baseline** | RTX 2080 Ti | 1920x1080 | **60+ FPS** | Hybrid Deferred + RT Reflections/Shadows (half-res denoised), TAA, medium shadow cascades |
| **Recommended** | RTX 3090 / 3090 Ti | 2560x1440 / 3840x2160 | **60–120 FPS** | Full Solari RTGI + RT Reflections + Contact Shadows, full-res PBR, high particle density |
| **Ultra-Wide Extreme** | RTX 4090 | **7680x2160** (Dual 4K) | **30+ FPS** (45–60 w/ upscaling) | Solari RTGI + Denoiser, dynamic resolution scaling / TAAU, aggressive GPU-driven frustum & occlusion culling, LOD0–LOD3 mesh switching |

### Visual Identity: "Hyper-Detailed 1:64 Toy Scale"
To sell the miniature scale immediately, implement:
- **Physical Camera & Tilt-Shift DoF:** Macro-lens depth of field calibrated to 1:64 world units (1 Bevy meter = 1 cm real-world scale, or scaled consistently with physics gravity adjusted to match toy-car weight and hangtime).
- **Micro-Surface PBR Materials:** Custom WGSL shaders / StandardMaterial extensions for:
  - **Injection-Molded ABS Plastic:** Subtle subsurface scattering, micro-roughness variation, mold-seam lines, and specular edge wear.
  - **Die-Cast Painted Metal:** Clearcoat layer, metallic flake normal/roughness maps, chipped paint revealing raw zinc alloy underneath when damaged.
  - **Oversized Household Surfaces:** Woven carpet fibers (parallax occlusion mapping), varnished oak wood grain on dressers, dusty baseboards, brushed brass drawer pulls, translucent plastic storage bins.
- **Ray-Traced Lighting Payoff:** Sunbeams cutting through window blinds with volumetric dust motes, glowing desk lamps casting warm area lights, dark under-the-bed combat zones illuminated exclusively by dynamic vehicle headlights, muzzle flashes, and glowing plasma/incendiary projectiles.

---

## 2. VEHICLE CLASSES & ASYMMETRIC COMBAT BALANCE
Design **6 distinct vehicle archetypes** with strict physics-driven asymmetry. Balance is enforced through a **Mass-to-Power-to-Hitbox Matrix** using **Avian3D** (or `bevy_rapier3d`) rigid-body physics:

1. **Micro-Buggy / RC Stunt Car (Light)**
   - *Stats:* Tiny hitbox, blistering acceleration, tightest turn radius, high jump-ramp hangtime, lowest HP.
   - *Role:* Flanker, objective runner, dodges slow tank shells and weaves between chair legs.
   - *Weakness:* **Crushable**—if a Heavy or Tank impacts it above a relative momentum threshold, it takes massive crush damage or gets flattened/launched.
2. **Die-Cast Muscle / Street Tuner (Medium-Light)**
   - *Stats:* High top speed, drift-friendly rear-wheel bias, balanced armor and dual weapon mounts.
   - *Role:* All-rounder skirmisher and mid-range duelist.
3. **Off-Road Crawler / Monster Truck (Medium-Heavy)**
   - *Stats:* Oversized articulated suspension, high ground clearance, climbs over books, extension cords, pencils, and carpet lips without losing speed.
   - *Role:* Verticality brawler; can drive *over* Micro-Buggies to deal crush damage.
4. **Heavy Big Rig / Semi-Hauler (Heavy)**
   - *Stats:* Massive mass, unstoppable straight-line momentum, wide ramming plow, slow turning.
   - *Role:* Area denial, ramming juggernaut, deploys rear mines/oil slicks or a detachable turret trailer.
5. **Mini-Tank / Tracked Behemoth (Super-Heavy)**
   - *Stats:* Dual-track differential steering (zero-point turn), independent 360° rotating turret, devastating high-recoil main cannon, heaviest armor.
   - *Role:* Chokepoint anchor and long-range artillery.
   - *Weakness:* Slowest top speed, slow turret traverse, vulnerable to Micro-Buggies circling inside its turn arc or attacking from elevated dresser drawers.
6. **Utility Loader / Hover-Skimmer (Specialist)**
   - *Stats:* Strafe-capable or forklift/grappler-equipped; manipulates arena hazards (pushes toy blocks, flips ramps, launches marbles).

### Physics-Based Crush & Damage System
- **Kinetic Crush Formula:** When `mass_A / mass_B >= 2.5` and impact impulse exceeds threshold, apply crush multiplier + suspension squash animation + sparks/plastic-shatter VFX.
- **Locational / Detachable Parts:** Bumpers, spoilers, roof racks, and wheel hubs visually dent, smoke, and shear off as physical debris rigid bodies that persist briefly in the arena.

---

## 3. DEEP MODULAR CAR CUSTOMIZATION (GARAGE SYSTEM)
Build a full **3D Interactive Garage** (on a sunlit workbench with ray-traced reflections) where players assemble and tune vehicles using a **Weight / Power / Heat Budget** (no strictly superior "god builds"—every upgrade has a physical trade-off):

- **Chassis & Body Shell:** Determines base mass, hardpoint count, and wheelbase.
- **Drivetrain & Wheels/Treads:**
  - *Slick Rubber:* Max grip on hardwood/track, slips on carpet/spills.
  - *Spiked Foam / Knobby:* Ignores carpet drag and climbs books, lower top speed.
  - *Tank Treads:* Zero-turn pivot, immune to tire-pop hazards, heavy weight penalty.
- **Primary Weapon (Roof/Turret Hardpoint):** Rapid-fire BB/Nail Gatling, High-Explosive Mortar/Cannon, Rail-Coil Zapper, Flamethrower/Torch, Sawblade Launcher.
- **Secondary / Tactical (Bumper/Rear):** Homing Micro-Missiles, Proximity Cap-Mines, Glue/Oil Dispenser, EMP Static Shock, Ramming Plow/Spikes.
- **Engine / Battery Core:** High-RPM Brushless (fast accel, high heat), High-Torque Twin-Motor (heavy towing/ramming), Nitro-Capacitor (burst boost).
- **Cosmetics & Paint Shop:** Layered PBR material editor (base coat, metallic/roughness, clearcoat, weathering/scratches, racing stripes, custom decals/stickers).
- **Serialization:** Save/load custom loadouts to JSON/RON and sync compact loadout descriptors over the network.

---

## 4. OVERSIZED ARENA DESIGN ("THE KID'S BEDROOM" FLAGSHIP MAP)
Design the flagship arena—**The Kid's Bedroom**—as a multi-tiered, fully navigable vehicular combat playground with interconnected vertical loops, shortcuts, and destructible toy props:

- **Floor Level (Hardwood & Shag Rug):** Wide drifting lanes around bedposts, scattered wooden alphabet blocks (destructible cover), a dark **Under-the-Bed Cavern** (dust bunnies, lost socks, glowing nightlight, headlight-only combat), and a **Closet Chicane** (shoeboxes, sneakers as ramps, hanging jackets as visual curtains).
- **Mid-Tier (Open Dresser Drawers & Bed Frame):**
  - Staggered **open dresser drawers** functioning as stepped ramps, tunnels, and sniper nests—drive *into* a half-open drawer, through a cutout cardboard tunnel, and launch out the side.
  - Snap-together **orange plastic stunt tracks** bridging the bed to the study desk, complete with banked turns and a booster pad.
- **High-Tier (Desk & Bookshelf):** High-risk/high-reward sniper perch with a glowing desk lamp, ruler bridges, and stacked hardcover books forming hairpins.
- **Dynamic Arena Hazards:**
  - Rolling giant glass marbles (physics-driven knockback).
  - Knockable stacks of interlocking plastic bricks (blocking chokepoints).
  - Oscillating desk fan creating a directional wind-force volume on the upper track.
  - Spilled soda puddle (high drag/sticky) and loose pencil rollers (spin-out hazard).

---

## 5. EXTREMELY DETAILED PROCEDURAL & PBR ASSET PIPELINE
Because this is a pure-code Bevy project without external Maya/Blender binaries, **do not use primitive cubes or spheres for vehicles or props**. Build a dedicated `crates/asset_gen` procedural geometry & texture synthesis crate that generates high-detail `Mesh` and `Image` assets at startup (with disk caching):
- **Vehicles:** Multi-part beveled chassis meshes, recessed wheel wells, detailed rims with spokes/lug nuts, suspension wishbones, exhaust pipes, headlights with emissive lenses, and articulated weapon turrets.
- **Environment Props:** Chamfered wooden blocks with recessed carved letters, ribbed plastic interlocking bricks with studs, dresser drawers with dovetail joints and brass handles, spiral-bound notebooks, and realistic curved stunt-track segments with guardrails.
- **Procedural PBR Textures:** Runtime-generated Albedo, Normal, Roughness, Metallic, and Ambient Occlusion maps (wood grain, brushed metal, tire treads, woven carpet, plastic micro-noise).

---

## 6. MULTIPLAYER NETWORKING & TACTICAL BOT AI
- **Authoritative Client-Server Architecture:** Use **`lightyear`** (or `bevy_replicon`) with UDP/WebTransport, fixed-timestep simulation (`60 Hz`), client-side prediction, rollback/reconciliation for local player driving, and entity interpolation for remote players.
- **Seamless Bot Backfill & Offline Play:** Matches support up to **12 combatants** (any mix of humans and bots).
- **Tactical Bot AI (Behavior Tree / Utility AI):**
  - **3D Navigation:** Waypoint graph + jump-link annotations (ramps, drawers, track boosters) + raycast obstacle avoidance.
  - **Class-Aware Tactics:** Tanks hold elevated sightlines and lead moving targets; Micro-Buggies strafe, use boost to dodge incoming projectiles, and grab health/ammo pickups; Big Rigs actively line up ramming vectors.
  - **Difficulty Scaling:** Configurable reaction time, aim-lead accuracy, and hazard awareness.

---

## 7. GAME MODES, HUD & AUDIO
- **Modes:** Free-For-All Deathmatch, Team Demolition, King of the Dresser (moving capture zone), and Race-to-Kill (checkpoint laps with weapons hot).
- **Diegetic & Clean HUD (`bevy_ui`):** Speedometer/boost gauge, heat/cooldown bars, vehicle damage silhouette (showing part integrity), 3D/2D radar minimap with elevation indicators, killfeed, and a live **Performance & RT Telemetry Overlay** (FPS, frame time ms, draw calls, active RT mode, VRAM estimate).
- **Spatial Audio (`bevy_kira_audio`):** RPM-pitched engine loops (electric RC whine vs. deep V8 rumble vs. tank track clatter), Doppler-shifted passing cars, metallic crunches, plastic clatters, and directional explosions.

---

## 8. ARCHITECTURE & EXECUTION DELIVERABLES
Structure the project as a clean Cargo workspace:
- `crates/core_sim` — Shared deterministic physics, vehicle stats, weapon ballistics, damage/crush math.
- `crates/asset_gen` — High-detail procedural 3D meshes, UV unwrapping, and PBR texture synthesis.
- `crates/arena_bedroom` — Multi-tier Bedroom arena layout, BSN scenes, destructible props, and hazard volumes.
- `crates/net_sync` — Authoritative server, client prediction, lobby, and state replication.
- `crates/bot_ai` — Navigation graph, steering, weapon lead-prediction, and class-specific utility AI.
- `crates/render_rt` — Bevy 0.20 Vulkan/Solari RT configuration, quality presets (2080 Ti / 3090 / 4090 7680x2160), custom WGSL shaders, tilt-shift DoF.
- `crates/game_client` — Main binary, Garage UI, HUD, camera rig, input (`leafwing-input-manager`), audio.

**START NOW:**
1. Output the complete `Cargo.toml` workspace and crate dependency graph (pinned to Bevy 0.20 compatible crates).
2. Implement the core rendering & hardware-tier RT configuration (`render_rt`), the procedural high-detail vehicle/prop generator (`asset_gen`), and the physics-driven vehicle controller with crush mechanics (`core_sim`).
3. Then proceed systematically through the Bedroom Arena, Garage Customization, Bot AI, and Multiplayer Sync until the full playable vertical slice compiles and runs cleanly.
