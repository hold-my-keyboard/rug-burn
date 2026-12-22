//! Numbers about the connection for the telemetry overlay and for tests.

use super::connect::ServerLink;
use super::predict::Corrected;
use super::things::view_delay;
use crate::session::{NetInfo, NetMode};
use crate::traffic::Traffic;
use bevy::prelude::*;
use lightyear::prelude::*;

/// Totals at the start of the current second.
#[derive(Default)]
struct Mark {
    age: f32,
    correction: f32,
    rollbacks: u32,
    ticks: u32,
    traffic: Traffic,
}

fn measure(
    time: Res<Time<Real>>,
    mut info: ResMut<NetInfo>,
    links: Query<(&Link, &Traffic), With<ServerLink>>,
    metrics: Option<Res<PredictionMetrics>>,
    mut corrected: MessageReader<Corrected>,
    local: Res<LocalTimeline>,
    view: Res<InterpolationTimeline>,
    mut mark: Local<Mark>,
) {
    if info.mode != NetMode::Client {
        return;
    }
    let Ok((link, traffic)) = links.single() else {
        return;
    };
    info.ping_ms = link.stats.rtt.as_secs_f32() * 1000.0;
    info.jitter_ms = link.stats.jitter.as_secs_f32() * 1000.0;
    info.view_delay_ms = view_delay(&local, &view) * 1000.0;
    mark.age += time.delta_secs();
    mark.correction = corrected
        .read()
        .map(|c| c.distance)
        .fold(mark.correction, f32::max);
    if mark.age < 1.0 {
        return;
    }
    let (rollbacks, ticks) = metrics.map_or((0, 0), |m| (m.rollbacks, m.rollback_ticks));
    let per_second = |now: u32, before: u32| now.wrapping_sub(before) as f32 / mark.age;
    let kbit = |now: u64, before: u64| now.saturating_sub(before) as f32 * 8.0 / 1000.0 / mark.age;
    info.rollbacks_per_second = per_second(rollbacks, mark.rollbacks);
    info.replayed_ticks_per_second = per_second(ticks, mark.ticks);
    info.received_kbit = kbit(traffic.received, mark.traffic.received);
    info.sent_kbit = kbit(traffic.sent, mark.traffic.sent);
    info.correction = mark.correction;
    *mark = Mark {
        age: 0.0,
        correction: 0.0,
        rollbacks,
        ticks,
        traffic: *traffic,
    };
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, measure);
}
