//! The rules of the next match, for changing: used by the match setup and by the host of a
//! network game. Writes [`Profile::rules`], so the same rules are there next time.

use super::rows::{Refill, choice, nearest, number, row, switch};
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::{Activate, ScrollArea, ValueChange, observe};
use client_base::prefs::Profile;
use client_ui::{self as ui, *};
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;

const MINUTES: [u32; 10] = [2, 3, 4, 5, 6, 8, 10, 15, 20, 30];
const WRECKS: [u32; 9] = [0, 5, 10, 15, 20, 30, 40, 50, 100];
const ZONE_SECONDS: [u32; 7] = [0, 60, 90, 120, 180, 240, 300];
const MOST_LAPS: f32 = 10.0;
const SEED_DIGITS: usize = 8;

/// The picture of a mode.
pub fn mode_icon(mode: GameMode) -> Icon {
    match mode {
        GameMode::Deathmatch => Icon::Wreck,
        GameMode::TeamDemolition => Icon::Teams,
        GameMode::KingOfTheDresser => Icon::Crown,
        GameMode::RaceToKill => Icon::Flag,
    }
}

/// The rules in a few words: "12 cars, 6 min, 20 wrecks".
pub fn summary(rules: &MatchConfig) -> String {
    let mut parts = vec![format!("{} cars", rules.combatants)];
    if rules.mode == GameMode::RaceToKill {
        parts.push(format!(
            "{} lap{}",
            rules.laps,
            if rules.laps == 1 { "" } else { "s" }
        ));
    } else {
        parts.push(length(rules.minutes));
        if rules.score_limit > 0 {
            let what = rules.mode.score_label().to_lowercase();
            parts.push(format!("{} {what}", rules.score_limit));
        }
    }
    parts.push(format!("{} bots", rules.skill.label()));
    parts.join(", ")
}

/// "6 min", "2.5 min" or "30 s".
fn length(minutes: f32) -> String {
    if minutes < 1.0 {
        format!("{:.0} s", minutes * 60.0)
    } else {
        format!("{} min", (minutes * 10.0).round() / 10.0)
    }
}

/// The lengths to choose from, in minutes. One that only the command line can ask for has its place
/// among them, or the row would show another one than the match gets.
fn lengths(now: f32) -> Vec<f32> {
    let mut all: Vec<f32> = MINUTES.iter().map(|m| *m as f32).collect();
    let place = all.partition_point(|m| *m < now);
    if all.get(place) != Some(&now) {
        all.insert(place, now);
    }
    all
}

#[derive(Component)]
struct ModeRow;

#[derive(Component)]
struct ModeCard(GameMode);

/// The sentence under the modes.
#[derive(Component)]
struct ModeRules;

#[derive(Component)]
struct RuleRows;

/// Builds the rows again: the mode or something else they depend on has changed.
#[derive(Event)]
struct Rebuild;

/// The four modes and the rows below them. Takes the height that is left.
pub fn panel(rules: &MatchConfig) -> impl Bundle + use<> {
    let mode = rules.mode;
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(space::M),
            flex_grow: 1.0,
            min_height: px(0),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                ModeRow,
                Node {
                    column_gap: px(space::M),
                    ..default()
                },
                Pickable::IGNORE,
            ),
            (
                ModeRules,
                ui::text(
                    mode.rules(),
                    Face::Regular,
                    size::CAPTION + 2.0,
                    color::INK_SOFT
                ),
                Node {
                    min_height: px(30),
                    ..default()
                },
            ),
            divider(),
            (
                RuleRows,
                ScrollArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(space::M),
                    flex_grow: 1.0,
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::new(px(8), px(20), px(4), px(12)),
                    ..default()
                },
            ),
            more_below(),
        ],
    )
}

fn mode_card(mode: GameMode) -> impl Bundle {
    (
        ModeCard(mode),
        card_button_with(|node| {
            node.flex_grow = 1.0;
            node.flex_basis = px(0);
            node.min_height = px(136);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        }),
        observe(pick_mode),
        children![
            icon(mode_icon(mode), 62.0, color::INK),
            (
                ui::text(mode.label(), Face::Bold, size::CAPTION + 2.0, color::INK),
                TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                Pickable::IGNORE,
            ),
        ],
    )
}

fn pick_mode(
    ev: On<Activate>,
    cards: Query<(Entity, &ModeCard)>,
    mut profile: ResMut<Profile>,
    mut line: Query<&mut Text, With<ModeRules>>,
    mut commands: Commands,
) {
    let Ok((_, ModeCard(mode))) = cards.get(ev.entity) else {
        return;
    };
    if profile.rules.mode != *mode {
        // Every mode has its own good length and limit; who plays and where stays.
        let before = profile.rules.clone();
        profile.rules = MatchConfig {
            combatants: before.combatants,
            skill: before.skill,
            seed: before.seed,
            friendly_fire: before.friendly_fire,
            ..MatchConfig::for_mode(*mode)
        };
    }
    for (card, ModeCard(other)) in &cards {
        if other == mode {
            commands.entity(card).insert(Selected);
        } else {
            commands.entity(card).remove::<Selected>();
        }
    }
    for mut text in &mut line {
        text.0 = mode.rules().to_owned();
    }
    commands.trigger(Rebuild);
}

fn fill_new(added: Query<Entity, Added<ModeRow>>, profile: Res<Profile>, mut commands: Commands) {
    for modes in &added {
        for mode in GameMode::ALL {
            let mut card = commands.spawn((ChildOf(modes), mode_card(mode)));
            if mode == profile.rules.mode {
                card.insert(Selected);
            }
        }
        commands.trigger(Rebuild);
    }
}

fn rebuild(
    _: On<Rebuild>,
    lists: Query<Entity, With<RuleRows>>,
    profile: Res<Profile>,
    mut refill: Refill,
    mut commands: Commands,
) {
    for list in &lists {
        refill.empty(list, &mut commands);
        commands
            .entity(list)
            .with_children(|rows| build(rows, &profile.rules));
    }
}

fn limits(mode: GameMode) -> &'static [u32] {
    if mode == GameMode::KingOfTheDresser {
        &ZONE_SECONDS
    } else {
        &WRECKS
    }
}

fn build(rows: &mut ChildSpawnerCommands, rules: &MatchConfig) {
    rows.spawn(number(
        "Cars",
        "You, your friends, and bots for the rest.",
        SliderSpec::new(2.0, MAX_SLOTS as f32, f32::from(rules.combatants))
            .step(1.0)
            .width(340.0),
        |ev: On<ValueChange<f32>>, mut profile: ResMut<Profile>| {
            profile.rules.combatants = ev.value.round() as u8;
        },
    ));
    rows.spawn(choice(
        "Bots",
        "How well they drive and aim.",
        BotSkill::ALL.iter().map(|s| s.label().to_owned()).collect(),
        BotSkill::ALL
            .iter()
            .position(|s| *s == rules.skill)
            .unwrap_or(1),
        |ev: On<StepperChanged>, mut profile: ResMut<Profile>| {
            if let Some(skill) = BotSkill::ALL.get(ev.index) {
                profile.rules.skill = *skill;
            }
        },
    ));
    if rules.mode == GameMode::RaceToKill {
        rows.spawn(number(
            "Laps",
            "Rounds through the whole room.",
            SliderSpec::new(1.0, MOST_LAPS, f32::from(rules.laps))
                .step(1.0)
                .width(340.0),
            |ev: On<ValueChange<f32>>, mut profile: ResMut<Profile>| {
                profile.rules.laps = ev.value.round() as u8;
            },
        ));
    }
    let lengths = lengths(rules.minutes);
    rows.spawn(choice(
        "Length",
        if rules.mode == GameMode::RaceToKill {
            "The race ends at the latest after this."
        } else {
            "The match ends at the latest after this."
        },
        lengths.iter().map(|m| length(*m)).collect(),
        lengths
            .iter()
            .position(|m| *m == rules.minutes)
            .unwrap_or(0),
        move |ev: On<StepperChanged>, mut profile: ResMut<Profile>| {
            if let Some(minutes) = lengths.get(ev.index) {
                profile.rules.minutes = *minutes;
            }
        },
    ));
    if rules.mode != GameMode::RaceToKill {
        let what = rules.mode.score_label().to_lowercase();
        rows.spawn(choice(
            "Play to",
            "Whoever has this many first wins.",
            limits(rules.mode)
                .iter()
                .map(|l| {
                    if *l == 0 {
                        "No limit".to_owned()
                    } else {
                        format!("{l} {what}")
                    }
                })
                .collect(),
            nearest(limits(rules.mode), rules.score_limit),
            |ev: On<StepperChanged>, mut profile: ResMut<Profile>| {
                if let Some(limit) = limits(profile.rules.mode).get(ev.index) {
                    profile.rules.score_limit = *limit;
                }
            },
        ));
    }
    if rules.mode.teams_are_optional() {
        rows.spawn(switch(
            "In teams",
            "Two teams share the points for the zone.",
            rules.teams,
            |ev: On<ValueChange<bool>>, mut profile: ResMut<Profile>, mut commands: Commands| {
                // Teams play to another limit than single cars.
                profile.rules = profile.rules.clone().with_teams(ev.value);
                commands.trigger(Rebuild);
            },
        ));
    }
    if rules.has_teams() {
        rows.spawn(switch(
            "Friendly fire",
            "Team mates can hurt each other. Wrecking one costs a point.",
            rules.friendly_fire,
            |ev: On<ValueChange<bool>>, mut profile: ResMut<Profile>| {
                profile.rules.friendly_fire = ev.value;
            },
        ));
    }
    rows.spawn(row(
        "Shuffle",
        "The same number gives the same match: bots, places and pickups.",
        (
            Node {
                align_items: AlignItems::Center,
                column_gap: px(space::M),
                ..default()
            },
            children![
                (
                    SeedField,
                    text_field(
                        FieldSpec::new(rules.seed.to_string())
                            .wide(170.0)
                            .most(SEED_DIGITS)
                            .allowed(|c| c.is_ascii_digit())
                            .clean(|text| text.parse::<u64>().unwrap_or(0).to_string())
                    ),
                    observe(|ev: On<FieldEdited>, mut profile: ResMut<Profile>| {
                        if ev.how.is_finished() {
                            profile.rules.seed = ev.text.parse().unwrap_or(0);
                        }
                    }),
                ),
                (
                    button(ButtonSpec::new("Roll").small().icon(Icon::Dice)),
                    observe(roll_the_dice),
                ),
            ],
        ),
    ));
}

#[derive(Component)]
struct SeedField;

fn roll_the_dice(
    _: On<Activate>,
    time: Res<Time<Real>>,
    mut profile: ResMut<Profile>,
    mut fields: Query<&mut TextField, With<SeedField>>,
) {
    // The moment of the click is random enough. Four digits are easy to pass on.
    let nanos = time.elapsed().as_nanos() as u64;
    let mixed = (nanos ^ profile.rules.seed).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    profile.rules.seed = 1000 + (mixed >> 32) % 9000;
    for mut field in &mut fields {
        field.text = profile.rules.seed.to_string();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(rebuild).add_systems(Update, fill_new);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_reads_as_it_is() {
        assert_eq!(length(6.0), "6 min");
        assert_eq!(length(2.5), "2.5 min");
        assert_eq!(length(0.5), "30 s");
    }

    #[test]
    fn the_length_of_the_command_line_can_be_seen_and_kept() {
        assert_eq!(lengths(6.0).len(), MINUTES.len());
        for own in [0.5, 7.0, 45.0] {
            let all = lengths(own);
            assert!(all.contains(&own));
            assert!(all.is_sorted(), "{all:?}");
            assert_eq!(all.len(), MINUTES.len() + 1);
        }
    }
}
