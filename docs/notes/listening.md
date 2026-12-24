# listening: how an AI judged the recorded sounds

> [!NOTE]
> This page is about the recorded sounds and songs, those of the film. **None of them is in this repository**
> ([why](../../README.md#the-second-pass-the-sound)). A game that you build from it computes its own sounds, and nobody has judged those.
> Where this page says "the game", it means the game with the recordings.

Opus 5.6 made these sounds and cannot hear. On 22 December 2026 another AI listened for it. This page is the record:
what it was asked, what it answered, and how far that can be trusted. How the sounds are made is in [sounds.md](sounds.md).

## The listener

* **Gemini Neon** (`gemini-4-neon-high`), the model that also wrote the [design brief](../BRIEF.md). A Python script asked it through
  `agy`, Google's command line agent, in a new talk for every question: it never knew what it had said before.
* It was asked 1,365 times and answered 1,326 times. 1,056 of the answers are blind comparisons with 5,783 candidates, the rest are
  single hearings: the whole set of the first night, clicks over the music of the garage, shouts in songs. All clips together are
  about 22 hours long.
* The logs of its talks show that it opened the clip 1,361 times (the other 4 gave no answer), ten times only in part, and
  that it never opened another file or ran another program.

| Compared | Comparisons | Candidates heard |
| :-- | --: | --: |
| Single sounds | 268 | 2,974 |
| Songs | 260 | 817 |
| Announcer lines | 224 | 980 |
| Motors, tyres and other loops | 158 | 571 |
| Mixes and blasts of whole fights | 60 | 176 |
| Clicks of menu and garage | 43 | 150 |
| Sound of the film | 43 | 115 |
| **All** | **1,056** | **5,783** |

## One comparison

All candidates for a sound go into one clip: the one of the first night and the new takes, most of them twice, plain and with
more punch. They are made equally loud, so that loudness does not win, and shuffled. The question names them by letters only, and
only the script knows which is which. This is the question for `hit/tin_light`, word for word:

> You are the audio director of a loud, fast arcade game: twelve die-cast toy cars with real weapons fight and race through a bedroom. Attitude: hyper-energetic 1990s arcade, playfully aggressive, big, punchy, crunchy, thick, tactile, exciting; never polite, thin, muddy, cutesy or like a stock library. The clip holds 13 candidates for one sound, one after the other, all at the same loudness: A at 0.0 s, B at 0.8 s, C at 1.9 s, D at 2.7 s, E at 3.4 s, F at 4.5 s, G at 5.3 s, H at 6.5 s, I at 7.6 s, J at 8.3 s, K at 9.4 s, L at 10.6 s, M at 11.6 s.
>
> What it is for: a car knocks an empty soda can.
>
> Be brutally honest and use the whole scale from 1 to 10: 5 is passable, 8 would ship in a big production, 10 is unforgettable. A sound that is not what it is for gets at most 3. Score every candidate by its letter, say in a few words what you hear and what is wrong (empty if nothing), name the best letter, and give one sentence of advice how to make the best one better by processing or layering.

The answer is a form: for every letter a score, what it heard and what is wrong, then the best letter and a piece of advice. The
whole answer to this question (! is a take with more punch):

| | Candidate | Score | Heard | Wrong |
| :-- | :-- | --: | :-- | :-- |
| A | take 1! | 6 | Crisp, tight hollow aluminum soda-can knock with quick decay | Too dry, polite, and thin for a loud 90s arcade impact; lacks weight and crunch |
| B | take 2 | 2 | Deep, hollow, thick-walled metallic bonk with a long low-mid ring | Sounds like a heavy metal pot or pipe, far too thick and boomy for an empty soda can |
| C | take 1 | 5 | Solid, tight hollow metallic thock-tink with decent low-mid body | Slightly boxy and muted on top; lacks bright thin-aluminum soda-can snap and arcade crunch |
| D | take 3! | 4 | Tiny, brittle, thin metallic double-click rattle | Way too small, weak, and polite; sounds like flicking a tab rather than a car slamming a can |
| E | take 4! | 3 | Loud, harsh metallic clang-ping with a lingering pitched ring | Too heavy, thick-walled, and ringy—reads like a steel pan lid or stock metal hit, not a soda can |
| F | take 5! | 6 | Sharp, bright, snappy thin-aluminum soda-can slap-tink | Too thin, high-pitched, and light on its own; lacks low-mid punch and meaty impact body |
| G | first night | 2 | Sharp, piercing high metallic ping with long crystalline sustain | Sounds like hitting thick steel or a wrench, not a light hollow aluminum soda can |
| H | take 6! | 1 | Pure, resonant musical bell or chime ding with long sustain | Completely wrong object—sounds like a small bell or triangle, not a soda can |
| I | take 3 | 4 | Very short, dull, muffled hollow tok | Too dead, polite, and muted; lacks bright aluminum character and arcade energy |
| J | take 6 | 1 | Clean, bright resonant bell chime ding with long tonal ring | Completely wrong object—sounds like a service bell or chime, not a soda can |
| K | take 2! | 2 | Heavy, boomy hollow metal bonk with a slow decaying hum | Sounds like a thick metal bucket or saucepan—far too deep, heavy, and muddy for a soda can |
| L | take 4 | 3 | Bright metallic clink-ping with a sustained high tonal ring | Too heavy-walled, ringy, and polite; sounds like tapping a metal mug or thick tin rather than a soda can |
| M | take 5 | 7 | Punchy, crunchy, snappy hollow aluminum crack-tink with fast decay | Still a bit thin, dry, and abrupt on its own without extra low-mid arcade punch or bounce tail |

Best: M. Advice: “Layer a tight die-cast thump transient underneath for car-impact weight, drive it through gritty analog saturation with fast transient shaping for 90s arcade crunch, and add a brief skittering aluminum bounce tail so the can feels like it actually got knocked flying”

## Songs from Suno against songs from ElevenLabs

Songs for the same place in the game, played the way the game plays them, at the same loudness and in changing order. Every number
is the score of one round.

| Place in the game | Suno | ElevenLabs | Average | Rounds won by Suno |
| :-- | :-- | :-- | :-- | --: |
| King of the Dresser | 8 8 8 8 | 4 5 5 5 | 8.0 to 4.8 | 4 of 4 |
| Deathmatch, second song | 7 8 8 7 | 4 4 4 3 | 7.5 to 3.8 | 4 of 4 |
| Menu, second song | 8 7 7 | 5 6 6 | 7.3 to 5.7 | 3 of 3 |
| Team Demolition | 6 8 6 8 · 6 8 8 8 | 8 6 8 6 · 8 5 6 5 | 7.3 to 6.5 | 5 of 8 |
| Race-to-Kill | 6 8 8 7 · 7 8 7 7 | 8 6 5 6 · 8 6 8 6 | 7.3 to 6.6 | 5 of 8 |

* Team Demolition and Race-to-Kill are close to a coin toss. After four rounds nothing was clear, so both got four more (after the dot).
* The race song had lost its first final, 5 7 5 5 against 7 6 8 7. It came back without the bars in which somebody shouts.
* An earlier final of Team Demolition, 8 8 5 7 against 6 6 8 5, does not count, because the game went from the band to the groove in another
  way then. Eight rounds of the race were thrown away: two comparisons had written over each other's clips.
* The menu was decided with whole loops and two cuts of the Suno song. The one that went in is shown; the other got the same average.

## How far to trust it

* **One judge, and it wavers.** 54 sets of songs and loops were heard two to six times, each time in another order. The same candidate then
  got a score 1.1 points off on average, and 2 or more off in 27 % of the cases. Two rounds agreed on the best one 127 times out of
  226. So half a point says nothing, four points do.
* **It prefers what it hears second.** In the finals the second song won 28 of 40 rounds. Both songs were first equally often, so that
  evens out. In 20 early pairs of motors, tyres and loops the newer one always came second, because of a mistake in the script, and
  won 17 times. Among a dozen short sounds the place made no difference.
* **It read the names of the files.** Asked which of five car parts a click in the garage belongs to, it was right 29 times out of 30 as
  long as the file was named after the part. With a name that says nothing it was right 8 times out of 30. In the comparisons the
  name of the file never said which candidate was new.
* **It lost count.** In long clips it was one place off with its letters. Since then as many short beeps as its place in the row
  announce every candidate.
* **It misses shouts in songs.** Suno's separate file with the voices showed some that it had not reported.
* **The winners look a little better than they are.** The best of a dozen wavering scores is always a bit too high, and the winners were
  not scored again one by one.
* **No person compared anything.** All this says that one AI prefers the new sounds, not that people will.

## Whole fights

In the first round of mixes four fights of 24 seconds were heard, each in four mixes. The one in the game at that time got 4.2 points
overall, the best new one 7.2. In the seventh and last round the mix that went in got 6.8, two variants of it 6.5 and 6.2. Scores
from different rounds have different rivals, so "from 4 to 7" is the direction, not a measurement.

## The 200 single sounds

The scores of the first night and of the best new take, from one comparison each. On average 3.1 and 7.4. In 15 cases the old one won
(in bold), and 12 of those are still in the game. Of the 185 new winners 165 are in the game, the others were replaced by something later.
What it said is copied word for word.

| Sound | What it is for | Candidates | First night | Best new | About the first night's | About the winner |
| :-- | :-- | --: | --: | --: | :-- | :-- |
| `boost/end` | the nitro boost ends | 13 | **8** | 7 | Leans slightly clean and sci-fi synth-thruster; could use a touch of raw exhaust grit to anchor it in a physical toy car | the old one won |
| `boost/loop` | the nitro boost burns: the car shoots forward, heard very often; must feel fast | 9 | 4 | 7 | Too thin, polite, and static; lacks low-end thrust, crunch, and arcade propulsion | Thick, crunchy rocket afterburner roar with turbulent low-mid flame rumble and gritty exhaust crackle |
| `boost/start` | the nitro boost kicks in | 13 | 1 | 8 | Wispy aerosol or leaky-tire puff with zero punch, weight, or arcade attitude—completely wrong for nitro | Thick, ferocious rising engine-to-afterburner roar with crunchy combustion grit |
| `engine/air_brake` | the air brake of a truck | 11 | 4 | 8 | Too sluggish and stretched out for a fast arcade racer; trails off like a deflating tire | Snappy metallic valve clank bursting into a tight, crunchy, high-pressure air blast |
| `engine/backfire` | a gunshot bang from the exhaust | 13 | 3 | 8 | Reads like a thin rimshot or dry clack rather than a heavy exhaust explosion | Big, thick, crunchy gunshot bang with heavy low-mid punch and fiery crack |
| `engine/blowoff` | the blow-off valve of a big turbo when the driver lifts | 11 | 4 | 7 | Tiny, wispy, and weightless like an aerosol spray can, with zero big-turbo body or punch | Punchy, gritty metallic BOV whistle-chirp with a tight pressurized hiss burst |
| `engine/flip` | an upside-down car is thrown back on its wheels | 13 | 2 | 8 | Sounds like a crash or skid-out wreck, not snapping back onto its wheels | Fierce gritty rising whip-whoosh into a tight punchy slam |
| `engine/hitch` | a trailer is unhitched | 13 | 3 | 7 | Far too small, thin, and wimpy like a pen clip; would disappear in a loud arcade mix | Crunchy multi-stage metallic latch pop and coupling clank-rattle |
| `engine/hop` | a car leaps with a steel spring | 13 | 4 | 8 | Way too slow, muddy, and cartoonishly drawn out; kills fast 90s arcade pacing | Heavy, crunchy steel spring launch with a thick metallic thwack and tight upward coil snap |
| `engine/shift` | a hard gear shift; heard all the time | 13 | 4 | 7 | Too busy, rattly, and thin like loose hardware or a toy bolt; lacks single-hit punch and would grate on constant repeat | Tight, gritty, punchy metallic gate clack-slam |
| `engine/turbo_spool` | a big turbo spools up | 13 | 1 | 8 | Completely wrong for a turbo; sounds like a cutesy sci-fi UFO or toy raygun | Thick, crunchy roaring mechanical spool climbing into a fierce, screaming turbine whine |
| `explosion/debris` | pieces raining down after an explosion | 13 | 6 | 8 | Reads like pouring pebbles rather than violent metal car wreckage; lacks metallic ring and explosive snap | Punchy, crunchy spray of bright metallic and glassy shards scattering and skittering on a hard floor |
| `explosion/large` | the biggest explosion of the game | 13 | 3 | 8 | Sounds like a single weapon shot or small pop rather than a huge explosion | Enormous, ferocious arcade mega-explosion with an instant tearing crack, roaring fireball body, sizzling debris, and deep boom |
| `explosion/medium` | a car-sized explosion, often heard | 15 | 2 | 8 | Tiny, polite, and muffled; sounds like a distant kick or grenade thump | Thick, aggressive crunchy slam with roaring body and crackling debris |
| `explosion/small` | a small explosion: grenade, small prop | 13 | 4 | 8 | Muddy, distant, and completely missing sharp attack crack and crunch; feels sluggish and underwater | Thick, aggressive, hard-slamming grenade blast with a sharp cracking attack, saturated low-mid punch, gritty crunch, and tight debris decay |
| `explosion/sub` | only the deep bass drop that is laid under big explosions | 7 | 4 | 8 | Attack feels slightly hollow and detached, and the overly long boomy tail will muddy fast arcade action | Big, thick, punchy sub-bass drop with warm low-end weight and an authoritative pitch dive |
| `fire/burn` | a car is on fire and still racing | 9 | 2 | 8 | Sounds like a cozy, static fireplace—way too polite, thin, and slow for a racing car on fire | Thick, punchy roaring blaze with crisp aggressive crackles and turbulent flame surges |
| `fire/ignite` | a car catches fire | 13 | 7 | 8 | Initial attack is slightly slow and boomy, and the high-end fire crackle is buried | Explosive, thick, crunchy wide-band flame ignition roar |
| `fire/out` | a fire is put out | 13 | 6 | 8 | Too thin, delicate, and small-scale; lacks chunky low-mid arcade weight | Crisp, aggressive sizzling steam blast with gritty crunch and punchy decay |
| `game/assist` | the player helped with a kill | 9 | 1 | 8 | Way too thin, dainty, and fairy-like; belongs in a casual puzzle game, not a toy-car battle | Big, thick, crunchy two-note rising 90s arcade brass-synth fanfare hit |
| `game/booster_hum` | the hum of a booster pad waiting on the track | 9 | 2 | 8 | Painfully shrill and grating; sounds like a power tool or broken alarm with zero low-end weight or arcade fun | Bright, crunchy, fast-pulsing charged electric booster hum with gritty mids |
| `game/booster_pad` | a booster pad shoots the car forward: a kick in the back | 13 | 1 | 8 | Not a booster pad at all; zero thrust, energy, or launch punch | Hard-hitting crunchy explosive booster blast with thick roaring arcade grit |
| `game/clock_tick` | the clock ticks in the last ten seconds | 13 | 7 | 8 | Unmistakably a metal bedroom clock that cuts cleanly, but too thin and delicate without punchy low-mid weight or crunch | Big, thick, crunchy mechanical clack-tick with heavy punch and gritty retro-arcade attitude |
| `game/countdown` | three, two, one before the start: tension, the last breath before the fight | 13 | 1 | 8 | Completely wrong vibe—childish and cutesy, reads as a cartoon pickup or notification, not a tense countdown | Thick, punchy, crunchy 90s arcade brass-synth countdown hit with bold low-mid weight and snap |
| `game/final_lap` | the last lap begins | 13 | 4 | 7 | Thin, tinkly, and small; sounds polite and stock-library rather than thick, punchy arcade | Heavy, punchy rapid-fire boxing/lap bell with thick low-mid clangs and gritty ring-out |
| `game/finish` | the player crosses the finish line | 13 | 1 | 8 | Way too cutesy, weak, and pathetic; sounds like a clown gag, not a finish line | Punchy rhythmic brass fanfare stab with booming drum impact and crunch |
| `game/gate` | the player passes a checkpoint | 9 | 5 | 6 | Too polite, thin, cutesy, and stock-library; zero grit or low-mid punch, so it will get buried under loud engines and weapons | Fast, upbeat rising 90s arcade synth sweep/chirp |
| `game/go` | GO! the start signal, pure adrenaline | 13 | 2 | 8 | Thin, piercing stock-library sound that reads as a foul or stop whistle, not GO | Thick, explosive, crunchy distorted airhorn blast with meaty midrange bite |
| `game/heat_warning` | the player's gun is about to overheat | 13 | 2 | 7 | Sounds cutesy and annoying like a toy whistle rather than an aggressive weapon warning | Thick, gritty, crunchy 90s-arcade warning buzzer with punchy bite |
| `game/lap` | one more lap done | 9 | 2 | 6 | Not a lap-completion cue at all; reads as a toy wind-up or roulette wheel with zero celebratory punch | Heavy, resonant brass boxing bell clang with a strong clapper impact and thick metallic body |
| `game/lead` | the player takes the lead: proud and aggressive | 13 | 1 | 8 | Completely wrong for taking the lead; shrill, unpleasant, and sounds like an alarm or hazard squeal | Big, proud 90s arcade brass fanfare stab with strong low-mid body and clear triumphant punch |
| `game/lead_lost` | the player has lost the lead | 13 | 3 | 7 | Cutesy, sluggish stock-library cliché that kills the 90s arcade adrenaline and reads like a cartoon fail rather than losing first mid-race | Big, thick, crunchy distorted guitar-horn downward dive with heavy low-mid punch |
| `game/low_health` | alarm: the player's car is nearly wrecked; heard for a long time, must press without annoying | 9 | 3 | 7 | Brutally shrill, thin, and ear-splitting; becomes unbearable after seconds and sounds like a cheap stock car alarm | Steady, punchy, crunchy retro-arcade low-mid synth warning pulses with clean rhythmic breathing room |
| `game/match_end` | the match is over | 13 | 1 | 7 | Completely wrong purpose; sounds like a toy wind-up or spinning wheel, not the end of a match | Thick, gritty, loud sports-arena game-over buzzer horn with natural stadium ring |
| `game/one_minute` | only one minute left | 9 | 2 | 8 | Way too polite, thin, and dainty; sounds like an elevator or gentle UI ding, completely wrong for an aggressive arcade warning | Thick, crunchy four-note 90s arcade brass fanfare |
| `game/overcharge_end` | the double damage runs out | 13 | **7** | 6 | Slightly thin and nasal in the upper mids, lacks a punchy onset transient and thick sub-bass body, and runs a hair long | the old one won |
| `game/overcharge_loop` | the player's weapons are overcharged: double damage | 9 | 2 | 6 | Painfully shrill, thin, and ear-fatiguing; feels like harsh mechanical friction players would hate looping | Thick, throbbing high-voltage plasma and generator hum with gritty swirling hiss |
| `game/pad_hum` | the hum of a pickup waiting on its pad | 9 | 2 | 7 | Not a pad hum at all—far too thin, delicate, and fairy-tale ethereal with zero weight, grit, or 90s arcade muscle | Thick, saturated low-mid pulsing power hum with crunchy harmonic grit |
| `game/pad_ready` | a pickup is back | 9 | **6** | 4 | Thin in the low-mids and polite like a stock desk bell; needs punchy mechanical crunch and 90s arcade grit | the old one won |
| `game/pickup_ammo` | ammunition pickup | 13 | 3 | 8 | Tinny, polite, and lightweight; reads like loose coins/keys rather than loading ammo | Big, tight, crunchy heavy shotgun-pump metallic slam |
| `game/pickup_boost` | nitro pickup | 9 | 4 | 8 | Matches pressurized gas conceptually, but way too thin, treble-only, slow, and stock-foley with zero punch or arcade pickup excitement | Thick, punchy, saturated rising turbo-jet arcade power-up sweep |
| `game/pickup_overcharge` | overcharge pickup: double damage | 9 | 5 | 7 | Attack is too slow and tentative for a fast arcade pickup, body is thin, and it fizzles out without a payoff hit | Thick, punchy, aggressively crunchy rising overdriven rev-charge sweep |
| `game/pickup_repair` | repair pickup: the car is bolted back together | 13 | 1 | 8 | Completely wrong for the brief; thin, weak, and sounds like a quick spray hiss or cutlery clink | Thick, heavy, punchy impact-wrench bolt-up with gnarly metallic crunch |
| `game/pickup_shield` | shield pickup | 13 | 1 | 7 | Completely wrong vibe—cutesy, goofy, and watery instead of a tough arcade shield | Punchy gritty rising metallic-electric sweep blooming into a bright resonant shield shimmer |
| `game/put_back` | the car is put back on the track | 13 | 3 | 7 | Way too cutesy, cartoonish, thin, and stock-library sounding | Heavy, punchy slam with crisp metallic-plastic snap |
| `game/shield_end` | the energy shield breaks down | 13 | 3 | 8 | Way too polite, thin, and cutesy; reads as a gentle air leak rather than an energy shield breaking down | Punchy metallic-glass shield shatter into a thick, crunchy descending electronic power-down |
| `game/shield_hit` | a shot hits the energy shield | 13 | 2 | 8 | Not a shield hit at all; sounds like a gentle UI notification chime with zero impact or aggression | Thick, punchy impact with crunchy midrange and resonant energy-shield ring |
| `game/shield_loop` | the energy shield around the player's car | 9 | 4 | 8 | Thin, cheesy, and stock-library UFO/organ-like; lacks thickness and tactile crunch | Thick, crunchy, shimmering harmonic energy-shield hum with rich saturation and weight |
| `game/spawn` | the player's car is thrown into the arena | 13 | 3 | 8 | Sounds like spilled hardware or keys with zero throw energy, weight, or arcade impact punch | Fast, aggressive whip-whoosh snapping into a crisp, crunchy metallic slam |
| `game/streak` | the player is on a killing streak | 13 | 1 | 7 | Completely wrong for a killing streak; cutesy, delicate, and polite | Thick, roaring distorted guitar chord with aggressive rising bend |
| `game/sudden_death` | sudden death begins: the next kill wins | 13 | 1 | 8 | Completely wrong for sudden death; sounds like shaking a spray-paint can or a leaking air hose | Massive, crisp metallic gong-anvil slam over a punchy sub-bass drop with gritty shimmering decay |
| `game/wrong_way` | wrong way! | 13 | 2 | 7 | Way too sluggish, muddy, and dragged out; sounds like a foghorn or stalled machine, killing fast arcade urgency | Fat biting crunchy dissonant horn-klaxon blast |
| `game/zone_lost` | the player has lost the zone | 13 | 1 | 7 | Completely wrong emotion and purpose—sounds like a polite, cutesy positive pickup or reward chime, the exact opposite of losing a zone | Big, thick, aggressively crunchy descending metallic-synth sweep/drop with snarling mid-high rasp and strong low weight |
| `game/zone_move` | the capture zone has moved | 13 | 1 | 7 | Irritating, static, and conveys no motion or zone relocation at all | Chunky, gritty low-mid revving growl surging into a punchy rising 90s arcade warp-sweep |
| `game/zone_score` | one more point for holding the zone, every second | 13 | 3 | 7 | Weak, dry, and tiny like a cheap switch or light debris clink; zero punch or excitement | Heavy, punchy metallic strike-dings with a bright resonant ring |
| `game/zone_take` | the player has captured the zone | 9 | 1 | 8 | Sounds like an elevator or desk notification ping—thin, polite, stock, and completely wrong for a zone capture | Hyper-energetic, crunchy ascending 1990s arcade synth-brass fanfare with punchy mid-range body |
| `game/zone_warn` | the capture zone is about to move | 13 | 3 | 8 | Wrong sound for the job—reads as a polite desk bell, round bell, or score chime rather than an urgent zone-move warning | Punchy, thick, gritty 90s arcade klaxon with urgent rhythmic bite |
| `hit/armor` | a shot bounces off armour and does nothing: a dead heavy knock | 13 | 1 | 8 | Not a knock at all; sounds like a distant muffled boom or air thump | Thick, heavy, crunchy cast-iron knock with strong low-mid punch and dead decay |
| `hit/ball_light` | a car kicks a rubber ball | 13 | 2 | 8 | Lifeless, polite, and dead with zero rubber bounce or impact energy | Big, booming, thick hollow rubber kickball thump with hefty weight and bounce |
| `hit/book_heavy` | a car slams into a heavy book | 13 | 2 | 8 | Polite, lifeless, and far too small; sounds like lightly tapping a wooden block, not a heavy book slam | Crunchy, gritty, punchy hardcover slam with thick body and tactile impact bite |
| `hit/book_light` | a car taps a book | 13 | 3 | 8 | Lifeless and muted; reads like a hollow cardboard tube or dull wood, not a book | Thick, punchy, crunchy hardcover book smack with fat body and crisp cover-and-page snap |
| `hit/cardboard_heavy` | a car punches into a big cardboard box | 13 | 2 | 8 | Weak, polite, and lifeless with zero punch or crunch; not a heavy car impact at all | Punchy, biting cardboard slam with thick hollow body and tight, crisp corrugated tear/buckle |
| `hit/cardboard_light` | a car taps a cardboard box | 13 | 2 | 8 | Timid, muffled, and completely lacking punch, crunch, or physical arcade impact | Thick, punchy, tactile hollow cardboard box impact combining a crisp papery slap with meaty corrugated-box resonance |
| `hit/fabric_heavy` | a car dives into thick bedding, a fat body blow | 13 | 1 | 8 | Far too small, dull, and lifeless; sounds like a gentle muted tap with zero weight, fabric texture, or energy | Massive, punchy cushioned slam combining a fat sub-heavy body blow with a crisp, tactile fabric smack and air puff |
| `hit/fabric_light` | a car bumps into a pillow; soft but tactile | 13 | 5 | 8 | Way too polite, small, and thin like a quiet stock foley pat; lacks punch and arcade energy | Thick, crunchy woven-cloth puff into a warm, punchy cushioned thump |
| `hit/glass_heavy` | a car crashes into thick glass at full speed | 13 | 4 | 8 | No heavy car-impact thud; sounds thin, fragile, and polite like a dropped bottle or stock window break | Huge, tight heavy slam blended with thick, crisp, realistic shattering glass and rattling shards |
| `hit/glass_light` | a car taps glass | 13 | 2 | 8 | Wrong sound entirely—reads as rattling/crushing broken glass rather than a single light car tap | Punchy, crunchy metal-on-thick-glass clink with a hard tactile attack and rich authentic glass ring |
| `hit/kill` | KILL: the player has destroyed another car; the most rewarding sound of the game | 13 | 1 | 8 | Completely wrong for a car kill; delicate, thin, cutesy UI bell with zero impact or destruction | Big, thick, punchy low-end explosion with heavy bass thump and gritty rumble tail |
| `hit/marker` | the player's own shot has hit; confirms every hit, up to ten a second, must cut through the noise and feel great | 13 | 4 | 8 | Thin, boxy, and cheap like rattling plastic; lacks punch, metallic crunch, and excitement | Thick, punchy, razor-sharp metallic-percussive smack burst with tight decay |
| `hit/marker_heavy` | the player's own heavy shot has hit, bigger than the normal hit tick | 13 | 1 | 8 | Completely wrong scale and attitude—sounds like a quiet UI click or weak light tick, not a heavy hit | Thick, chunky, punchy arcade crunch-smack with meaty low-mid impact and raw gritty bite |
| `hit/metal_heavy` | two die-cast cars crash into each other at full speed; the most important impact of the game | 15 | 2 | 8 | Way too small, thin, and polite—sounds like dropping a wrench, not a full-speed car crash | Tight, explosive, thick metallic slam fused with a nasty crunch and crisp, controlled decay |
| `hit/metal_light` | two die-cast cars bump lightly; heard all the time | 13 | 6 | 8 | A bit dry, small, and polite; needs more low-mid beef and arcade crunch | Crisp, crunchy metallic clack-thump with tight low-mid punch and grit |
| `hit/pencil_light` | a car knocks a pencil | 13 | 6 | 7 | Clearly reads as a pencil bouncing, but too light, dry, and stock-foley with no die-cast car impact | Snappy, energetic woody clack with lively multi-bounce pencil skitter |
| `hit/plastic_heavy` | a car crashes into a big plastic toy at full speed | 13 | 1 | 8 | Completely wrong scale and purpose; sounds like snapping a small plastic lid, not a car crashing at full speed | Punchy, crunchy heavy hollow-plastic smash with a sharp rigid-plastic crack transient and tight, thick low-end thud |
| `hit/plastic_light` | a car taps hard plastic; heard all the time | 13 | 3 | 8 | Wafer-thin and weightless; sounds like a pen or UI click, not a car tap | Tight, chunky, punchy hard-plastic knock-clack |
| `hit/ricochet` | a bullet ricochets past the ear | 13 | 4 | 8 | Sounds cartoonish, polite, and stock-library with no crunchy impact or aggression | Big, crunchy metallic strike bursting into a snarling, tumbling ricochet scream |
| `hit/tin_heavy` | a car crushes an empty can | 9 | 3 | 8 | Way too short and polite; sounds like tapping or flicking a tin rather than crushing a can flat | Heavy, punchy slam into a loud, ripping metallic can crush |
| `hit/tin_light` | a car knocks an empty soda can | 13 | 2 | 7 | Sounds like hitting thick steel or a wrench, not a light hollow aluminum soda can | Punchy, crunchy, snappy hollow aluminum crack-tink with fast decay |
| `hit/wood_heavy` | a car crashes into wooden furniture at full speed | 13 | 1 | 9 | Completely wrong for a crash—sounds like a polite knuckle knock on a wooden door | Explosive, crunchy splintering wood smash with thick resonant furniture body, tight low-end punch, and gnarly debris rattle |
| `hit/wood_light` | a car taps wooden furniture; heard all the time | 13 | 4 | 8 | Muddy and soft with no crisp transient; vanishes in a loud arcade mix | Chunky, punchy hollow-wood furniture knock with crisp tactile attack |
| `hydraulics/claw_catch` | a steel claw snaps shut on a car | 13 | 2 | 8 | Not a steel claw on a car; completely weightless and polite | Punchy, tactile steel jaw snap-slam with crisp metallic bite and solid mechanical lock |
| `hydraulics/claw_fire` | a grappling claw shoots out on a steel cable | 11 | 2 | 8 | Sounds like venting air rather than a claw launching; way too long, airy, and passive | Fierce, crunchy metallic launch crack with punchy low-mid kick and gritty snappy zip |
| `hydraulics/grab` | steel forks grab a car | 11 | 6 | 7 | Too dry, thin, and small-scale; lacks thick low-end arcade punch | Heavy, punchy mechanical crunch-clunk with thick low-mid slam |
| `hydraulics/loop` | a hydraulic arm moves | 9 | 3 | 7 | Reads like a rough grinder, rattle-gun, or sputtering small engine rather than a hydraulic arm moving | Heavy metallic latch clank into a thick, crunchy mechanical-hydraulic actuator grind with real weight |
| `hydraulics/release` | steel forks let go of a car | 13 | 2 | 7 | No steel forks or mechanical transient; slow, polite, and punchless | Heavy resonant steel clank-unclamp into a forceful pressurized hiss |
| `hydraulics/stop` | a hydraulic arm hits its stop | 11 | 2 | 8 | Not what it is for—completely missing the arm hitting its stop, just an empty air release tail | Heavy, gritty hydraulic surge slamming into a thick, crunchy metallic-pneumatic stop |
| `hydraulics/throw` | a forklift hurls a car through the air | 13 | 2 | 8 | Not a throw at all—just pressurized exhaust venting with zero punch, weight, or launch force | Crunchy metallic forklift clank, pressurized hydraulic heave, and big punchy low-end throw whoosh |
| `hydraulics/winch` | a steel winch pulls a car in | 9 | **7** | 6 | Midrange is slightly smeared and flat; lacks crisp steel ratchet snap and engagement punch | the old one won |
| `land/plastic_light` | a car lands on a plastic ramp after a small jump | 13 | 4 | 8 | Harsh, thin, and reads more like a snare slap than a light car landing | Thick, punchy hollow plastic clack with crunchy chassis body |
| `land/soft_light` | a car lands on a carpet after a small jump | 13 | 2 | 7 | Not a clean carpet landing at all—too long, hard-surfaced, hollow, and messy | Crisp, gritty carpet-grip crunch fused into a tight, punchy damped carpet thud |
| `land/squeak` | a suspension spring squeaks | 13 | 3 | 8 | Way too small, thin, and cutesy; sounds like a mouse click or tiny bird peep and vanishes in a loud mix | Punchy, crunchy metallic spring squeak with mechanical bite and clear pitch sweep |
| `prop/ball_break` | a big rubber ball bursts | 13 | 1 | 7 | Way too small, polite, thin, and cutesy; completely fails to read as a big rubber ball bursting | Big, loud, explosive pressurized pop-burst with fierce crack and rushing air |
| `prop/blocks_tumble` | a tower of wooden toy blocks comes crashing down | 13 | 3 | 8 | Wrong material and way too thin—sounds like dice, dominoes, or hard plastic spilling instead of wooden toy blocks | Thick, crunchy, wide-open crash of wooden blocks collapsing into an energetic, crisp bouncing scatter |
| `prop/book_break` | a book is ripped apart | 13 | 5 | 8 | Thin, bright, stock-foley feel; lacks spine crack, low-end punch, and thick multi-page crunch | Immediate, punchy hardcover spine crack exploding into a thick, gritty, crunchy multi-page rip |
| `prop/brick_break` | a wall of plastic building bricks is smashed | 13 | 3 | 8 | No smash or impact; sounds like politely pouring bricks onto a floor | Sharp, punchy hard-plastic shatter exploding into a lively, dense brick scatter |
| `prop/cardboard_break` | a car bursts through a cardboard box | 11 | 2 | 7 | Far too polite, quiet, and muddy; sounds like nudging or dropping an empty box rather than breaking through | Thick, aggressive corrugated cardboard burst-and-rip with sharp crunch and lively torn-flap scatter |
| `prop/domino_break` | a row of dominoes is smashed | 11 | 4 | 7 | Zero smash impact or low-end punch—sounds like politely tipping dominoes over by hand, way too thin, slow, and stock-foley for an arcade wreck | Big, crunchy hard-wood/resin smash with lively clacking rebounds |
| `prop/letter_block_break` | a wooden toy block is smashed to splinters | 13 | 2 | 8 | No smash and no splinters—thin, timid, and completely lacks impact energy | Punchy, thick wood-block smash with a crunchy splintering crack and lively wooden debris scatter |
| `prop/marble_break` | a big glass marble cracks to pieces | 13 | 2 | 8 | Does not sound like a glass marble cracking; lacks glassy sharpness, weight, and impact punch | Big, punchy solid-glass crack with weighty low-mid thump, crisp snap, and heavy chunky shards rattling out |
| `prop/marble_roll` | a big glass marble rolls over the floor | 9 | **7** | 6 | A bit naturalistic and polite, slightly boxy in the low-mids, and missing bright glassy sheen and arcade crunch | the old one won |
| `prop/pencil_break` | a pencil snaps | 11 | 6 | 7 | Authentic and snappy, but still dry, light in the low-mids, and slightly too polite for a big 90s arcade hit | Tight, crunchy, tactile cedar-wood pencil snap with gritty wood-fiber splinter bite and solid midrange crack |
| `prop/pencil_roll` | a pencil rolls over the floor | 9 | **7** | 6 | Slightly raw and dark on the upper transients, needing a bit more arcade crunch and bite to cut through a loud mix | the old one won |
| `roll/air_cushion` | a hovercraft glides over the floor on its air cushion | 9 | 4 | 7 | Far too muddy, polite, and distant; missing crisp air-escape texture, floor-contact bite, and hyper-energetic arcade punch | Thick, throaty, crunchy low-mid hovercraft blower growl fused with dense pressurized air and subtle cushion flutter |
| `roll/cardboard` | rubber tyres roll fast over cardboard | 9 | **7** | 6 | Slightly lumpy cadence with a touch of low-mid boominess and not enough crisp top-end speed friction to cut through a loud mix | the old one won |
| `roll/carpet` | rubber tyres roll fast over a carpet; heard all the time | 9 | 3 | 7 | Sounds like hard rattling plastic on a rigid surface instead of fast rubber tyres damped by carpet | Steady, cushioned fast rubbery roll with warm body and soft fibrous carpet-nap friction |
| `roll/fabric` | rubber tyres roll fast over bedding | 9 | 2 | 7 | Not tyres or bedding at all; muddy, massive, and completely wrong scale | Fast, crunchy, tactile rubber-tread chatter tearing across taut fabric |
| `roll/glass` | rubber tyres roll fast over glass | 9 | 5 | 7 | Too polite, thin, and bowl-like; lacks rubbery crunch and arcade energy | Fast thick rubbery roll with snappy hard-glass surface texture |
| `roll/glue` | tyres stick and tear in fresh glue | 9 | 2 | 8 | Completely dry, thin, and noisy; sounds nothing like tyres or fresh glue | Thick, rhythmic gooey suction pulls and crunchy tacky tears with strong wet viscosity |
| `roll/hard_plastic` | rubber tyres roll fast over hard plastic toys | 9 | **7** | 6 | Slightly dense and gravelly in the low-mids, masking a bit of crisp hollow toy-plastic snap | the old one won |
| `roll/hardwood` | rubber tyres of a small fast car roll over a wooden floor; heard all the time | 9 | 1 | 7 | Completely muddy and sluggish with zero wood or tyre definition; does not read as tyres on hardwood | Continuous, grounded fast rubber wheels rolling across resonant hardwood with steady tactile floorboard texture |
| `roll/metal` | rubber tyres roll fast over sheet metal | 9 | 5 | 7 | Too thin, nasal, polite, and stock-flat—lacks thick arcade punch and weight | Thick, fast, continuous rolling rumble with rich hollow sheet-metal resonance |
| `roll/oil` | tyres roll through spilled oil | 9 | 2 | 7 | Sounds like pouring or boiling liquid with zero tyre contact or rolling motion; cutesy and gimmicky | Fast, continuous rolling tyre churn with thick, gritty liquid body |
| `roll/paper` | rubber tyres roll fast over sheets of paper | 9 | 5 | 7 | Good speed, but too thin and flapping rather than rubber tyres rolling over sheets | Big, snappy, aggressive fast paper slaps and crunches with real punch |
| `roll/rubber` | rubber tyres roll fast over a rubber mat | 9 | **6** | 4 | Too polite, thin in the lows, and slightly hollow/stock-foley without big crunchy 90s arcade punch or tacky rubber grip | the old one won |
| `roll/unstick` | a wheel tears free from glue | 13 | 1 | 8 | Not a glue tear at all; sounds like a toy switch or pen click | Thick, chunky, gritty wet-glue tear with heavy tactile pull and punchy crunchy release |
| `scrape/metal` | die-cast metal scrapes along metal at high speed; sparks | 9 | 4 | 7 | Great arcade crunch and crackle, but reads like skidding on coarse gravel or debris instead of ringing metal-on-metal | Big, thick, ferocious screaming metal-on-metal grind with heavy biting friction |
| `scrape/plastic` | a car scrapes along hard plastic | 9 | 2 | 7 | Muddy and dull; reads as a hollow tub rolling over bumps rather than a sharp plastic scrape | Aggressive, gritty, crunchy hard-plastic scrape with resonant chatter |
| `skid/cardboard` | tyres slide sideways over cardboard | 9 | 2 | 8 | Not tyres or cardboard at all; reads as generic rushing liquid or white-noise spray | Big, thick, punchy, aggressive cardboard skid with tight corrugated grit and heavy fibrous friction |
| `skid/carpet` | tyres slide sideways over carpet in a wild drift; heard very often | 9 | 2 | 7 | Sounds like slow rubber sneakers squeaking on a hard floor, not a fast carpet drift; repetitive pulsing would get grating fast | Crisp, crunchy fibrous grab opening into a big, wide, energetic continuous rushing slide |
| `skid/fabric` | tyres slide sideways over bedding | 9 | 2 | 7 | Completely wrong material; sounds like metal machinery, not fabric or a skid | Fast, crunchy, abrasive woven-fabric slide with sharp kinetic grit |
| `skid/glass` | tyres slide sideways over glass | 9 | 2 | 6 | Thin, cutesy, cartoonish, and grating; lacks tyre weight, drift grit, and aggressive arcade attitude | Immediate, punchy sideways tyre-drift screech with sharp chirp, gritty scrub, and high squeal |
| `skid/glue` | tyres slide through glue | 9 | 2 | 7 | Completely dry and brittle with zero wet viscosity, low-end weight, or tyre-in-glue character | Big, crunchy, bogged-down rubbery tyre screech dragging and warbling downward under heavy resistance |
| `skid/hard_plastic` | tyres slide sideways over hard plastic | 9 | 1 | 7 | Not a skid at all; sounds like a card in bicycle spokes or a slipping plastic gear | Thick, raspy, aggressive tyre screech over a gritty scrape |
| `skid/metal` | tyres slide sideways over sheet metal | 9 | 2 | 7 | Zero sheet metal, thin, harsh, and generic stock-library tarmac screech | Thick, crunchy metallic skid with aggressive screech and vibrating sheet-metal body |
| `skid/oil` | tyres slide through oil | 9 | 2 | 7 | Indistinct and muddy like distant wind or underwater noise; does not read as tyres sliding in oil | Thick, wet, viscous oil displacement with energetic splatter and a sweeping slide |
| `skid/paper` | tyres slide sideways over sheets of paper | 9 | 3 | 7 | Good paper foley, but zero tire screech, sliding momentum, or car energy | Crisp paper-sheet crinkle erupting into a fierce, crunchy tire screech with gritty paper scrape underneath |
| `skid/plastic_track` | tyres drift on a plastic race track: the drift sound of the game, must be a joy and never a piercing squeal | 9 | 1 | 7 | Painfully piercing screech that breaks the core rule; harsh, thin, zero plastic-track body or joy | Hollow plastic track rattle erupting into a chunky, throaty, non-piercing rubber-on-plastic drift scrub |
| `skid/rubber` | tyres slide sideways over a rubber mat | 9 | 1 | 8 | Not a rubber skid at all—sounds like a plastic ratchet or sputtering motor | Thick, crunchy, expressive rubber-on-rubber squeal with gritty body |
| `track/clatter` | the steel tracks of a tank clatter, slow | 9 | 2 | 8 | Wrong sound entirely—far too fast, light, and clicky with no heavy steel tank-track mass | Thick, heavy, crunchy slow steel tank tracks clacking and grinding link by link with strong punch |
| `track/clatter_fast` | the steel tracks of a tank clatter at full speed | 9 | **7** | 3 | Slightly dry and boxy; needs heavier low-end weight, metallic grind, and arcade crunch | the old one won |
| `track/squeal` | a tank track screeches | 13 | 1 | 7 | Not a screech at all; goofy, sluggish, and muddy like a muted foghorn or rubber creak | Fierce, gnarly, pitch-warbling metallic screech with raspy scraping bite |
| `ui/back` | back button | 13 | 2 | 8 | Not a back button; clumsy, slow error-style bonk with an awkward resonant ring | Razor-sharp crunchy mechanical snap into a thick, fast descending arcade drop |
| `ui/close` | a panel of the garage menu closes | 13 | 2 | 8 | Not a garage panel close; flat, lifeless thump with zero latch or metallic bite | Big, crunchy two-stage metallic panel slam with tight low punch |
| `ui/error` | not possible | 13 | 1 | 7 | Not a UI error sound at all; sluggish, weird, and completely off-brief | Big, bold, dissonant brassy-crunchy 90s arcade buzzer |
| `ui/open` | a panel of the garage menu opens | 13 | 6 | 8 | Good opening motion, but thin, wispy, and polite without thick arcade punch | Thick, crunchy metallic slide-scrape locking into a heavy steel clunk |
| `ui/reject` | the part does not fit | 13 | 3 | 7 | Muddy, soft, and cartoon-goofy; lacks punch, metallic tactility, and 90s arcade grit | Chunky, punchy descending two-tone metallic clank-clunk with gritty bite |
| `ui/toast` | a small message appears | 9 | 4 | 7 | Far too polite and generic stock-app sounding; zero 90s arcade grit, punch, or playful aggression | Snappy, bright upward-sweeping retro arcade synth chirp |
| `ui/turntable` | the car turns on its turntable in the garage; quiet | 9 | 2 | 7 | Does not sound like a motorized turntable at all; reads as random muffled knocks with no continuous rotation | Tight, steady mechanical turntable roll with a clean, grounded low-mid motor and bearing purr |
| `weapon/cannon_reload` | the next heavy shell is rammed into the cannon | 13 | 2 | 8 | Reads as a muffled door bump or blunt hit, not a cannon reload; flat, muddy, and lacks metallic crunch | Thick, punchy metallic ram sliding straight into a meaty, crunchy breech slam |
| `weapon/cannon_shot` | the cannon of a tank fires; the fattest shot of the game | 15 | 5 | 8 | Sounds like a stock war-movie library; soft attack and overly long muddy tail clutter fast arcade play | Ultra-fat, thick, crunchy chest-slamming cannon blast with crisp bite and a tight booming tail |
| `weapon/cannon_tail` | the echo of a cannon rolls through the room | 13 | 4 | 7 | Way too muddy, muted, and polite—almost no midrange room reflections or cannon character | Thick, dense pure rolling room echo with a weighty low-mid bloom and tactile wall bounce |
| `weapon/casing` | an empty shell casing bounces on the floor | 13 | 2 | 7 | Sounds like a whole handful of dice or shells dumped out; far too long, cluttered, and not a single casing bounce | Bright ringing brass shell casing with crisp, rapid accelerating multi-bounce settle |
| `weapon/emp_charge` | the EMP charges up | 11 | 4 | 7 | Too sluggish, flat, and droning; lacks accelerating momentum and urgency for a fast arcade game | Crunchy, accelerating pulsed electric coil buzz climbing sharply to a high-voltage peak |
| `weapon/emp_fizzle` | the electronics of a stunned car crackle | 9 | 3 | 7 | Sounds like frying bacon, campfire sparks, or tiny firecrackers instead of electrified car circuitry; thin and weightless | Thick, crunchy, distorted high-voltage buzz with heavy irregular arcing and gritty weight |
| `weapon/emp_pulse` | the EMP goes off: a huge electric shock wave | 13 | 3 | 8 | Punchy impact, but wrong sound entirely—no electric zap or sweeping electromagnetic wave | Crunchy, distorted electric-buzz attack riding a thick, pulsing sub-bass shockwave |
| `weapon/emp_spark` | a small electric spark on a stunned car | 13 | 4 | 8 | Too thin, weak, and polite; lacks punch and body and would disappear in an arcade mix | Sharp, nasty, crunchy high-voltage arc snap-zap |
| `weapon/fire_loop` | the flamethrower burns: a roaring jet of fire, used for seconds on end; must feel hot and dangerous | 9 | 3 | 8 | Far too dull, distant, and muddy; reads like muffled wind or a distant rumble rather than hot, dangerous fire | Thick, crunchy, scorching pressurized jet of fire with heavy turbulent roar |
| `weapon/gatling_down` | the barrels of the gatling spin down | 11 | **7** | 5 | Best unmistakable spin-down silhouette and weight, but slightly dark, woolly, and smooth/synthy—missing crunchy metal barrel clicks and a crisp lock-clunk stop | the old one won |
| `weapon/gatling_shot` | one shot of the gatling, fifteen a second; the most used weapon, must be mean and addictive | 13 | 6 | 8 | A bit boxy and stock-clean; lacks nasty crunch, thick lows, and fierce menace | Massive, thick, crunchy, razor-tight gatling burst combining heavy low-mid slam with a vicious gritty crack |
| `weapon/gatling_spin` | the barrels of the gatling spin while it fires; lies under the shots | 9 | 2 | 7 | Far too slow and sluggish—sounds like a sputtering toy engine or card in bike spokes rather than high-speed spinning gatling barrels | Steady, chunky mechanical rotary whir with gritty low-mid motor hum and crisp cyclic barrel chatter |
| `weapon/gatling_up` | the barrels of the gatling spin up | 13 | 1 | 8 | Comical sputter or grunt, completely wrong for gatling barrels spinning up | Thick, heavy chugging mechanical gear-and-barrel acceleration into a fierce crunchy roar |
| `weapon/glue_shot` | the glue cannon spits a big blob | 13 | 1 | 8 | Way too small and weak; sounds like a tiny droplet or mouth click, not a glue cannon | Punchy resonant tube pop spitting a thick, sticky, juicy glue blob |
| `weapon/glue_splat` | a big blob of glue hits the floor or a car | 13 | 2 | 8 | Not a glue splat—completely dry, flat, and thin with zero viscous liquid mass or gooeyness | Big, fat, punchy, crunchy, heavy wet splat with solid low-mid mass, juicy smack, and thick sticky splatter |
| `weapon/mine_arm` | a landmine arms itself | 11 | 2 | 7 | Way too cutesy, thin, and weightless; zero mechanical punch or explosive menace | Heavy, punchy metallic latch-clunk with a crisp pre-click and thick low-mid thud |
| `weapon/mine_bang` | a landmine goes off under a car | 13 | 1 | 8 | Completely wrong sound—a tiny metal tap with zero explosion, boom, or arcade intensity | Huge fiery crunchy explosion with an immediate violent crack, thick saturated roar, and heavy bass boom |
| `weapon/mine_beep` | a landmine beeps nervously before it goes off | 13 | 3 | 8 | Shrill, thin, and cutesy like a cheap digital pet; completely wrong attitude for an aggressive weapon | Thick, saturated, razor-punchy high-mid 1990s arcade warning beeps |
| `weapon/mine_drop` | a landmine is dropped on the floor | 13 | 1 | 8 | Sounds like dropped coins or screws, way too tiny and scattery for a heavy landmine | Thick, punchy metallic slam with crunchy floor impact |
| `weapon/missile_bang` | a rocket hits | 13 | 3 | 8 | Not a rocket explosion—far too thin, tiny, and dry with virtually no low-end boom or fireball body | Massive, thick, punchy detonation with a fierce cracking transient, weighty sub slam, and gritty roar |
| `weapon/missile_launch` | a rocket leaves the launcher | 13 | 2 | 8 | Not a rocket launch; far too thin, weak, and polite | Snappy ignition pop into a crunchy, crackling, fast-ripping rocket whoosh |
| `weapon/missile_lock` | the player's missile has locked on to a target | 13 | 4 | 7 | Too thin, clinical, and watch-alarm-like; lacks arcade crunch and punch | Punchy, crunchy 90s arcade lock-on beep burst with fuller bite |
| `weapon/missile_loop` | the rocket motor of a flying missile | 9 | 3 | 8 | Sounds more like howling wind or a polite stock air swoosh than a rocket motor; no crackle, crunch, or aggression | Big, aggressive, roaring rocket exhaust with thick midrange crunch, fierce flame crackle, and bright propulsive hiss |
| `weapon/missile_seek` | one blip of the missile seeker while it looks for a target | 13 | 4 | 8 | Way too polite, tame, and stock-library; sounds like a microwave or medical monitor with zero arcade grit | Tight, crunchy, metallic-edged arcade seeker blips with snappy attack |
| `weapon/missile_warning` | warning in the player's car: a missile is after you | 9 | **6** | 4 | Unmistakably reads as a missile alert, but still too thin, shrill, dry, and flat-tempo instead of thick and crunchy | the old one won |
| `weapon/nail_hard` | a nail from the gatling slams into wood | 13 | 4 | 8 | Way too polite, soft, and stock-library; zero slamming force, crunch, metallic bite, or arcade attitude | Big, thick, aggressive wooden slams with a fierce crunchy crack, meaty low-mid thump, and sharp nail-bite transient |
| `weapon/nail_plastic` | a nail from the gatling cracks into hard plastic | 13 | 5 | 8 | Way too thin, piercing, and lightweight with almost no mid-low body or crunchy punch | Big, punchy, thick hard-plastic cracks combining crisp brittle snap with meaty low-mid weight |
| `weapon/nail_soft` | a nail from the gatling thuds into carpet | 13 | 3 | 7 | Reads like patting a hollow box or sofa cushion; sluggish, boxy, and lifeless | Tight, thick, deadened low-mid carpet thuds with a focused crisp front pop |
| `weapon/oil_ignite` | a pool of oil goes up in flames | 13 | 5 | 8 | Too sluggish, boomy, and muddy for fast 90s arcade pacing; reads like a distant furnace blast instead of an oil pool flaring up | Thick, punchy, crunchy flame eruption with gritty sizzling crackle and roaring fire body |
| `weapon/oil_shot` | the oil gun spits | 13 | 4 | 7 | Thin, shrill, and papery like a household spray bottle; lacks punch and weight | Punchy, crunchy pressurized wet spit with solid low-mid thump and short splatter tail |
| `weapon/oil_splat` | oil splashes on the floor | 13 | 5 | 8 | Too thin, light, and watery—reads like water on tile instead of thick motor oil and lacks low-end punch | Big, heavy, crunchy wet splat with meaty low-mid slap and broad viscous splatter across the floor |
| `weapon/overheat` | the gun is overheated and vents | 13 | 4 | 8 | Sluggish onset, thin hollow midrange, and overly drawn out for fast arcade action | Aggressive, razor-sharp mechanical pop-crack into a thick, crunchy, sizzling steam blast with tight decay |
| `weapon/plow_scrape` | the steel plough of a truck scrapes over the floor | 9 | 2 | 8 | Does not sound like steel or a plough scraping at all; reads as dry bumpy rolling or rattling | Heavy, thick, gritty steel-on-floor grinding scrape with resonant metallic groan |
| `weapon/plow_slam` | the hydraulic plough of a truck smashes another car | 13 | 2 | 8 | Sounds like dropping a frying pan or empty tin can; goofy, weightless, and completely wrong for a heavy plough smash | Thick, violent, hyper-crunchy steel slam with punchy low weight, sharp metallic crunch, and fierce arcade bite |
| `weapon/plow_thrust` | the hydraulic plough of a truck shoots forward | 13 | 4 | 8 | Reads like a small, polite pneumatic door clamp rather than a massive truck plough ramming forward | Instant, ferocious pressurized burst slamming into a bright, crunchy steel impact with tight sub punch |
| `weapon/rail_arc` | a short electric arc jumps over | 13 | 3 | 8 | Too long and reads like aerosol spray or static hiss rather than a short electric arc | Punchy high-voltage snap into thick, gritty buzzing arc |
| `weapon/rail_fizzle` | the railgun fails, the charge is lost | 13 | 2 | 7 | Completely wrong cutesy retro cartoon tone; nothing like an aggressive, crunchy railgun failing | Thick, crunchy descending electromagnetic buzz layered with bright electrical sizzle |
| `weapon/rail_hold` | the railgun is charged and held: enormous electric tension | 9 | 4 | 7 | Monotonous, lifeless, and stock-sounding like an electric shaver or cheap synth drone with no real arcing energy | Thick, heavy high-voltage coil hum with gritty buzz and live electric flutter |
| `weapon/rail_impact` | the bolt of a railgun hits a car | 13 | 1 | 8 | Completely wrong for the brief; whispery, thin, and polite like a puff of steam with zero impact | Brutal, thick, hyper-punchy metallic smash with jagged sheet-metal crunch and tight heavy low-end impact |
| `weapon/rail_shot` | the railgun fires: one huge electric crack | 13 | 5 | 8 | Reads more like a generic explosion than a sharp electric crack; smeared attack and muddy low-mid tail | Huge, ferocious electric whip-crack with thick distorted crunch, heavy punch, and crackling arc tail |
| `weapon/saw_bite` | a flying saw blade cuts into a car | 15 | 2 | 8 | Sounds like a sword slice or flicked tin lid, completely lacking spinning teeth, grind, or metallic car crunch | Thick, gnarly circular-saw bite chewing hard into metal with chunky toothy grind and load bog-down |
| `weapon/saw_bounce` | a flying saw blade glances off a wall | 13 | 1 | 7 | Way too short, thin, and lifeless; unrecognizable as a bouncing saw blade | Gritty metallic crunch into aggressive bending ricochet whine |
| `weapon/saw_loop` | a saw blade flies through the room | 9 | **7** | 5 | Too thin and brittle in the upper highs, lacking thick low-mid weight and crunchy air-cutting body | the old one won |
| `weapon/saw_shot` | the launcher fires a spinning saw blade | 11 | 3 | 8 | Way too abrupt; reads like a latch or whip-crack with no spinning blade flying out | Thick, punchy launch thump driving an aggressive, crunchy high-RPM saw rip |
| `weapon/sentry_alert` | a gun turret has spotted a car | 11 | 3 | 7 | Way too cutesy, thin, polite, and cartoonish with zero gun-turret aggression or punch | Snappy, crunchy lo-fi arcade two-hit metallic click and aggressive lock-on blip |
| `weapon/sentry_expire` | a gun turret shuts down | 13 | 2 | 7 | Sounds like an electric shaver or chainsaw shorting out, not a turret shutdown; flat and fatiguing | Crisp mechanical click into a fast, gritty, chunky turbine motor spin-down |
| `weapon/sentry_servo` | a small gun turret searching for targets | 9 | 2 | 7 | Zero directional scanning motion or articulation; thin, ear-fatiguing noise that reads as a vacuum or jet spool, not a turret | Two crisp, punchy pneumatic-mechanical sweeps with a clear scan-pause-scan rhythm |
| `weapon/sentry_shot` | one shot of a small automatic gun turret, six a second | 13 | **8** | 7 | Slightly straight/realistic-gun flavor and a touch of room tail softness instead of hyper-stylized arcade grit | the old one won |
| `weapon/sentry_unfold` | a gun turret unfolds and locks | 13 | 1 | 7 | Sounds like dropped keys or loose hardware spilling apart instead of a gun turret unfolding and locking firmly | Thick, gritty motorized mechanical unfold sweeping into a sharp latch snap |
| `weapon/shell_whistle` | a tank shell whistles past | 9 | 2 | 7 | Sounds like a cutesy cartoon drop or synth flute with zero weight, air, or aggression | Gritty, full-bodied descending artillery whistle over rushing air |
| `weapon/torch_end` | the flamethrower dies | 13 | 2 | 8 | Not a flamethrower at all; sounds like a cartoon laser or plasma weapon shutting off | Immediate, chunky roaring flame choking down fast with crisp fiery grit and solid weight |
| `weapon/torch_sizzle` | paint sizzles under a flamethrower | 13 | 3 | 8 | Too short and thin; reads like a quick spray-can spritz or steam vent rather than paint sizzling under fire | Thick, punchy, full-bodied sizzling sear with dense crackling grit and hot mid-range weight |
| `weapon/torch_start` | the flamethrower ignites | 13 | 3 | 8 | Way too thin, weak, and polite; lacks ignition punch, bass weight, and roaring flame body | Huge, punchy explosive low-end boom fused with crunchy roaring flame |
| `weapon/turret` | the servo of a turret turning | 9 | 3 | 7 | Reads like a sputtering small engine or heavy ratchet, not a turret servo | Crunchy, metallic geared electric servo whirr with clear tooth chatter |
| `wreck/big` | a car is destroyed: the big reward of every kill, explosion plus wreckage | 13 | 3 | 8 | Way too dark, polite, and small—lacks fiery impact, crunch, and wreckage, barely reading as a car explosion | Big thick aggressively crunchy arcade explosion with gritty crackle and heavy crumbling debris |
| `wreck/crush` | a tank crushes a car flat | 13 | **7** | 4 | Only candidate that truly sounds like a die-cast car crushing flat, but it is too thin, light, and dry in the lows to convey a massive tank | the old one won |
| `wreck/glass` | the windscreen of a car shatters | 13 | 3 | 8 | Way too small, thin, and polite—sounds like a drinking glass, not a car windscreen | Heavy, punchy windscreen smash with thick crunchy glass blowout and vivid scattering shards |
| `wreck/hubcap` | a hubcap spins out on the floor | 13 | 6 | 7 | Sounds hollow, woody/plastic, and polite like stock foley instead of punchy, crunchy die-cast metal | Bright metallic clang launching into an accelerating metal wobble-spin and rattle settle |
| `wreck/part_bounce` | a torn off body panel bounces on the floor | 13 | 3 | 8 | Sounds like a thin plastic toy piece or bottle cap—way too small, thin, and cutesy with zero punch | Crisp metallic crash-slap into a fast, accelerating panel bounce and rattle settle |
| `wreck/part_tear` | a bumper or a door is torn off a car in a fight | 15 | 1 | 8 | Sounds like dropping a hollow block on the floor—zero tearing, zero metal, completely wrong for a part tear-off | Fast, violent, chunky metallic rip-and-crunch that shears and breaks loose in one thick arcade burst |
| `wreck/screws` | screws and bolts scatter over the floor | 11 | 7 | 8 | Dense scraping onset gets slightly muddy and drags like emptying a metal bin | Punchy, fast, high-energy cascade of screws and bolts ricocheting sharply on a hard floor |
| `wreck/tire_pop` | a tyre bursts | 13 | 1 | 8 | Sounds like a cork or plastic cap popping; cutesy, thin, and completely wrong for a blowout | Big, punchy, crunchy rubber bang with a thick, aggressive, downward-sweeping pressurized hiss |
