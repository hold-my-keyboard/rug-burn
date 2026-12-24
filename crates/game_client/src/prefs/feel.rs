//! Hands the sliders that change the cars to the simulation, see [`Feel`].

use super::DrivePrefs;
use bevy::prelude::*;
use core_sim::prelude::*;
use net_sync::NetStatus;

/// In a network game everybody drives by the same rules. That goes for the host too: the server
/// lives in this very app and would hand out other cars than the guests reckon with.
fn alone(net: &NetStatus) -> bool {
    matches!(net, NetStatus::Offline | NetStatus::Failed(_))
}

/// Every car is fitted anew when this changes, so it is only touched when it really does.
fn fit_the_cars(prefs: Res<DrivePrefs>, net: Res<NetStatus>, mut feel: ResMut<Feel>) {
    feel.set_if_neq(if alone(&net) {
        prefs.feel()
    } else {
        Feel::default()
    });
}

pub(super) fn plugin(app: &mut App) {
    // Before the simulation takes its steps in this frame.
    app.add_systems(PreUpdate, fit_the_cars);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sliders_reach_the_cars_except_online() {
        let mut app = App::new();
        app.init_resource::<DrivePrefs>()
            .init_resource::<Feel>()
            .init_resource::<NetStatus>()
            .add_plugins(plugin);
        let calm = DrivePrefs {
            speed: 0.8,
            grip: 1.2,
            steering: 0.9,
            weight: 1.3,
            bounce: 0.4,
            lane_help: 0.0,
            ..default()
        };
        app.insert_resource(calm);
        app.update();
        let felt = |app: &App| *app.world().resource::<Feel>();
        assert_eq!(felt(&app), calm.feel());
        assert_eq!((felt(&app).speed, felt(&app).bounce), (0.8, 0.4));

        app.insert_resource(NetStatus::Connecting {
            address: "10.0.0.5".into(),
        });
        app.update();
        assert_eq!(felt(&app), Feel::default());
        app.insert_resource(NetStatus::Offline);
        app.update();
        assert_eq!(felt(&app), calm.feel());
    }
}
