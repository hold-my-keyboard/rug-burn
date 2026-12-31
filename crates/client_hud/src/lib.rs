//! Speed, health, weapons, radar, kill feed: everything drawn over the race.
//!
//! The HUD reads replicated components and [`FxCue`](core_sim::prelude::FxCue)s only, so it is the
//! same offline and online. Nothing in here is a Bevy UI node: all of it is written into one display
//! list per frame (see [`ink`]), which is why there is no layout to rebuild and no state to keep in
//! sync. Every widget is one system in its own file; they run one after another in the order in
//! which they lie on top of each other.

mod announcer;
mod crosshair;
mod dial;
mod eye;
mod feed;
mod goals;
mod hints;
mod hits;
mod ink;
mod match_bar;
mod radar;
mod respawn;
mod roster;
mod scoreboard;
mod silhouette;
mod stage;
mod status;
mod tags;
mod telemetry;
mod threats;
mod weapons;

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use client_base::state::MatchView;
use client_camera::{MoveCamera, View};
use ink::Ink;

fn wipe(mut ink: ResMut<Ink>) {
    ink.wipe();
}

pub fn plugin(app: &mut App) {
    // What this frame looks like, then what happened in it, then the drawing from the bottom up.
    let read = (
        eye::open,
        roster::read_seats,
        silhouette::prepare,
        hits::feel,
        feed::listen,
        announcer::listen,
    )
        .chain();
    let world = (
        tags::draw,
        goals::draw,
        threats::draw,
        hits::draw,
        crosshair::draw,
    )
        .chain();
    let instruments = (
        radar::draw,
        silhouette::draw,
        weapons::draw,
        dial::draw,
        status::draw,
    )
        .chain();
    let news = (
        match_bar::draw,
        feed::draw,
        respawn::draw,
        hints::draw,
        announcer::draw,
        scoreboard::draw,
    )
        .chain();
    app.add_plugins((ink::plugin, telemetry::plugin))
        .init_resource::<stage::Stage>()
        .init_resource::<eye::Eye>()
        .init_resource::<roster::Roster>()
        .init_resource::<silhouette::Figures>()
        .init_resource::<hits::Hits>()
        .init_resource::<feed::Feed>()
        .init_resource::<announcer::Announcer>()
        .init_resource::<scoreboard::Board>()
        .add_systems(
            PostUpdate,
            (
                wipe,
                // Also without a match, for the performance overlay.
                stage::set_stage,
                radar::survey,
                read.run_if(in_state(MatchView::Driving)),
                (world, instruments, news)
                    .chain()
                    .run_if(in_state(MatchView::Driving))
                    // Somebody takes a picture.
                    .run_if(not(resource_equals(View::Free))),
                telemetry::draw,
            )
                .chain()
                .after(TransformSystems::Propagate)
                .after(MoveCamera),
        );
}
