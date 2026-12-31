use super::*;
use crate::dsp::{peak, rms};
use crate::live::{Controls, EngineControls, EngineId, Patch, Records};
use std::sync::Arc;

const RATE: f32 = 48_000.0;

fn sample(data: Vec<f32>) -> Arc<Sample> {
    Arc::new(Sample::pack(&data, false, RATE))
}

fn tone(freq: f32, n: usize) -> Arc<Sample> {
    sample(
        (0..n)
            .map(|i| (std::f32::consts::TAU * freq * i as f32 / RATE).sin())
            .collect(),
    )
}

/// In a group that nobody turns down.
fn cmd(id: u32, sample: &Arc<Sample>, looped: bool, params: VoiceParams) -> PlayCmd {
    PlayCmd {
        id: VoiceId(id),
        source: Source::Sample(sample.clone()),
        group: Group::Ui,
        params,
        looped,
        start: Start::Beginning,
        flat: false,
        fade_in: 0.0,
        delay: 0.0,
        priority: 5,
        blast: Blast::No,
    }
}

fn play(mixer: &mut Mixer, id: u32, sample: &Arc<Sample>, looped: bool, params: VoiceParams) {
    mixer.apply(Command::Play(cmd(id, sample, looped, params)));
}

fn render(mixer: &mut Mixer, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut out = vec![[0.0f32; 2]; frames];
    for chunk in out.chunks_mut(512) {
        mixer.render(chunk);
    }
    (
        out.iter().map(|f| f[0]).collect(),
        out.iter().map(|f| f[1]).collect(),
    )
}

fn cycles(x: &[f32]) -> usize {
    x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

#[test]
fn a_one_shot_plays_once_and_frees_its_voice() {
    let mut mixer = Mixer::new(RATE, None);
    play(
        &mut mixer,
        1,
        &tone(440.0, 4800),
        false,
        VoiceParams::default(),
    );
    assert_eq!(mixer.active_voices(), 1);
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[300..4000]) > 0.2);
    assert!(rms(&l[7500..]) < 1e-3);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn a_loop_keeps_going_until_stopped_and_fades_out() {
    let mut mixer = Mixer::new(RATE, None);
    play(
        &mut mixer,
        1,
        &tone(480.0, 4800),
        true,
        VoiceParams::default(),
    );
    let (l, _) = render(&mut mixer, 48_000);
    assert!(rms(&l[40_000..]) > 0.2);
    mixer.apply(Command::Stop {
        id: VoiceId(1),
        fade: 0.05,
    });
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[5000..]) < 1e-3);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn double_rate_is_an_octave_up_and_half_as_long() {
    let mut mixer = Mixer::new(RATE, None);
    let fast = VoiceParams {
        rate: 2.0,
        ..Default::default()
    };
    play(&mut mixer, 1, &tone(300.0, 9600), false, fast);
    let (l, _) = render(&mut mixer, 9600);
    // 300 Hz doubled is 600 Hz: 0.1 s of it is about 60 cycles, then silence.
    let first_half = cycles(&l[..4700]);
    assert!((55..=65).contains(&first_half), "{first_half} cycles");
    assert!(rms(&l[5600..]) < 2e-3);
}

#[test]
fn a_sound_on_the_left_reaches_the_right_ear_later_quieter_and_duller() {
    let mut mixer = Mixer::new(RATE, None);
    let mut click = vec![0.0; 960];
    click[100] = 1.0;
    let left = VoiceParams {
        pan: -1.0,
        ..Default::default()
    };
    play(&mut mixer, 1, &sample(click), false, left);
    let (l, r) = render(&mut mixer, 1200);
    let top = |x: &[f32]| {
        (0..x.len())
            .max_by(|a, b| x[*a].abs().total_cmp(&x[*b].abs()))
            .unwrap()
    };
    let late = top(&r) as i32 - top(&l) as i32;
    assert!((10..=20).contains(&late), "{late} samples");
    assert!(peak(&r) < 0.3 * peak(&l));
    assert!(rms(&r) > 0.01 * rms(&l));
}

#[test]
fn the_low_pass_removes_treble_but_not_bass() {
    let mut mixer = Mixer::new(RATE, None);
    let dark = VoiceParams {
        cutoff: 800.0,
        ..Default::default()
    };
    play(&mut mixer, 1, &tone(8000.0, 4800), true, dark);
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[4000..]) < 0.02, "treble got through");
    play(&mut mixer, 2, &tone(150.0, 4800), true, dark);
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[4000..]) > 0.4 * HEADROOM);
}

#[test]
fn groups_scale_their_voices_and_only_theirs() {
    let mut mixer = Mixer::new(RATE, None);
    play(
        &mut mixer,
        1,
        &tone(200.0, 4800),
        true,
        VoiceParams::default(),
    );
    let volume = |group, gain| Command::Group {
        group,
        gain,
        ramp: 0.0,
    };
    mixer.apply(volume(Group::Ui, 0.0));
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[6000..]) < 1e-3);
    mixer.apply(volume(Group::Ui, 1.0));
    mixer.apply(volume(Group::Music, 0.0));
    let (l, _) = render(&mut mixer, 4800);
    assert!(rms(&l[1000..]) > 0.3);
}

#[test]
fn music_layers_start_in_step_with_the_one_that_plays() {
    let mut mixer = Mixer::new(RATE, None);
    let ticks = |at: usize| {
        let mut data = vec![0.0; 4800];
        data[at] = 0.4;
        sample(data)
    };
    play(&mut mixer, 1, &ticks(1000), true, VoiceParams::default());
    render(&mut mixer, 7000);
    let mut second = cmd(2, &ticks(1000), true, VoiceParams::default());
    second.start = Start::With(VoiceId(1));
    mixer.apply(Command::Play(second));
    let (l, _) = render(&mut mixer, 9600);
    // Both ticks fall on the same sample: twice as high as one.
    assert!(peak(&l) > 0.65 * HEADROOM, "{}", peak(&l));
}

#[test]
fn a_full_pool_cuts_the_quietest_but_never_the_players_car() {
    let mut mixer = Mixer::new(RATE, None);
    let hum = tone(200.0, 4800);
    let gain = |gain| VoiceParams {
        gain,
        ..Default::default()
    };
    let mut own = cmd(1000, &hum, true, gain(0.001));
    own.group = Group::Own;
    own.priority = 0;
    mixer.apply(Command::Play(own));
    for id in 1..MAX_VOICES as u32 {
        play(&mut mixer, id, &hum, true, gain(0.1));
    }
    assert_eq!(mixer.active_voices(), MAX_VOICES);
    let mut important = cmd(2000, &hum, true, gain(1.0));
    important.priority = 9;
    mixer.apply(Command::Play(important));
    assert_eq!(mixer.active_voices(), MAX_VOICES);
    assert_eq!(mixer.stolen(), 1);
    let playing = |id| mixer.voices.iter().any(|v| v.id == VoiceId(id) && v.active);
    assert!(playing(1000) && playing(2000));
}

#[test]
fn a_full_pool_cuts_what_is_fading_out_before_anything_else() {
    let mut mixer = Mixer::new(RATE, None);
    let hum = tone(200.0, 4800);
    let mut engine = cmd(1, &hum, true, VoiceParams::default());
    engine.priority = 14;
    mixer.apply(Command::Play(engine));
    for id in 2..=MAX_VOICES as u32 {
        play(&mut mixer, id, &hum, true, VoiceParams::default());
    }
    mixer.apply(Command::Stop {
        id: VoiceId(1),
        fade: 0.2,
    });
    // It is less important than all the others and still gets the place of the one that is leaving.
    let mut last = cmd(1000, &hum, false, VoiceParams::default());
    last.priority = 1;
    mixer.apply(Command::Play(last));
    let playing = |id| mixer.voices.iter().any(|v| v.id == VoiceId(id) && v.active);
    assert!(playing(1000) && !playing(1));
    assert_eq!(mixer.active_voices(), MAX_VOICES);
}

/// Starts a blast and says at which loudness it plays, in dB over what was asked for.
fn blast(mixer: &mut Mixer, id: u32, kind: Blast, sample: &Arc<Sample>, gain: f32) -> f32 {
    let mut bang = cmd(
        id,
        sample,
        false,
        VoiceParams {
            gain,
            ..Default::default()
        },
    );
    bang.blast = kind;
    mixer.apply(Command::Play(bang));
    let voice = mixer.voices.iter().find(|v| v.id == VoiceId(id));
    voice.map_or(f32::NAN, |v| crate::dsp::to_db(v.loudness() / gain))
}

#[test]
fn three_blasts_are_loud_and_the_next_ones_softer() {
    let mut mixer = Mixer::new(RATE, None);
    let boom = tone(80.0, 96_000);
    let first: Vec<f32> = (1..=8)
        .map(|id| blast(&mut mixer, id, Blast::Bang, &boom, 0.4))
        .collect();
    assert!(first[..3].iter().all(|x| x.abs() < 0.01), "{first:?}");
    assert!(
        first[3..].iter().all(|x| (-8.01..=-3.99).contains(x)),
        "{first:?}"
    );
    assert!(first.windows(2).all(|w| w[1] <= w[0]), "{first:?}");
    assert_eq!(mixer.softened(), 5);
    // They still rumble, but the bang is over: the next one is as big as the first.
    render(&mut mixer, 48_000);
    assert_eq!(mixer.active_voices(), 8);
    assert!(blast(&mut mixer, 9, Blast::Bang, &boom, 0.4).abs() < 0.01);
}

#[test]
fn the_bass_of_a_blast_goes_with_its_bang() {
    let mut mixer = Mixer::new(RATE, None);
    let boom = tone(80.0, 96_000);
    for k in 0..6 {
        let bang = blast(&mut mixer, 2 * k + 1, Blast::Bang, &boom, 0.4);
        let bass = blast(&mut mixer, 2 * k + 2, Blast::Bass, &boom, 0.13);
        assert!((bang - bass).abs() < 0.01, "{k}: {bang} and {bass}");
        // It is no blast of its own: the third explosion is still at full loudness.
        assert_eq!(bang.abs() < 0.01, k < 3, "{k}: {bang}");
    }
}

#[test]
fn blasts_at_the_other_end_of_the_room_do_not_count() {
    let mut mixer = Mixer::new(RATE, None);
    let boom = tone(80.0, 96_000);
    for id in 1..=6 {
        blast(&mut mixer, id, Blast::Bang, &boom, 0.05);
    }
    assert!(blast(&mut mixer, 7, Blast::Bang, &boom, 0.4).abs() < 0.01);
}

#[test]
fn a_pile_of_loud_voices_stays_under_the_ceiling() {
    let mut mixer = Mixer::new(RATE, None);
    let hum = tone(220.0, 4800);
    for id in 1..40 {
        play(&mut mixer, id, &hum, true, VoiceParams::default());
    }
    let (l, r) = render(&mut mixer, 24_000);
    assert!(peak(&l) <= CEILING + 1e-6 && peak(&r) <= CEILING + 1e-6);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
}

#[test]
fn the_reverb_send_leaves_a_tail_after_the_sound_has_ended() {
    let mut mixer = Mixer::new(RATE, None);
    mixer.apply(Command::Reverb(ReverbParams {
        wet: 1.0,
        decay: 1.5,
        damping: 0.3,
        size: 0.9,
        pre_delay: 0.01,
    }));
    render(&mut mixer, 48_000);
    let mut click = vec![0.0; 2400];
    click[0] = 1.0;
    let send = VoiceParams {
        send: 1.0,
        ..Default::default()
    };
    play(&mut mixer, 1, &sample(click), false, send);
    let (l, _) = render(&mut mixer, 48_000);
    // The click is over after 2400 samples; anything later is the room.
    assert!(rms(&l[12_000..36_000]) > 1e-4);
}

#[test]
fn ended_voices_come_home_with_their_instrument() {
    let (handle, feed) = channel();
    let mut mixer = Mixer::new(RATE, Some(feed));
    let controls = Controls::Engine(EngineControls::default());
    let engine = Patch::Engine(EngineId::MuscleV8).build(&controls, &Records::of_tones(), 1);
    let mut live = cmd(7, &tone(440.0, 960), false, VoiceParams::default());
    live.source = Source::Live(engine);
    assert!(handle.send(Command::Play(live)));
    render(&mut mixer, 4800);
    assert_eq!(handle.stats.voices(), 1);
    handle.send(Command::Stop {
        id: VoiceId(7),
        fade: 0.01,
    });
    render(&mut mixer, 4800);
    let mut ended = Vec::new();
    handle.drain_ended(|id| ended.push(id));
    assert_eq!(ended, vec![VoiceId(7)]);
    assert_eq!(handle.stats.voices(), 0);
}

#[test]
fn a_delayed_start_waits() {
    let mut mixer = Mixer::new(RATE, None);
    let mut late = cmd(1, &tone(440.0, 4800), false, VoiceParams::default());
    late.delay = 0.1;
    mixer.apply(Command::Play(late));
    let (l, _) = render(&mut mixer, 9600);
    assert!(rms(&l[..4600]) < 1e-5);
    assert!(rms(&l[5200..9000]) > 0.1);
}

#[test]
fn a_sound_that_is_stopped_before_it_starts_is_never_heard() {
    let mut mixer = Mixer::new(RATE, None);
    let mut late = cmd(1, &tone(440.0, 4800), false, VoiceParams::default());
    late.delay = 0.1;
    mixer.apply(Command::Play(late));
    render(&mut mixer, 960);
    mixer.apply(Command::Stop {
        id: VoiceId(1),
        fade: 0.2,
    });
    let (l, r) = render(&mut mixer, 14_400);
    assert!(peak(&l) < 1e-6 && peak(&r) < 1e-6);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn live_instruments_keep_their_pitch_at_any_card_rate_and_bend_with_doppler() {
    use crate::live::{TextureControls, TextureId};
    // Every recording of the tests is a tone of 185 Hz.
    let strongest = |card: f32, rate: f32| {
        let mut mixer = Mixer::new(card, None);
        let controls = Controls::Texture(TextureControls {
            intensity: 1.0,
            pitch: 1.0,
        });
        let motor =
            Patch::Texture(TextureId::TurretMotor).build(&controls, &Records::of_tones(), 1);
        let mut live = cmd(1, &tone(1.0, 8), false, VoiceParams::default());
        live.source = Source::Live(motor);
        live.params.rate = rate;
        mixer.apply(Command::Play(live));
        let (l, _) = render(&mut mixer, card as usize);
        let power = |hz: f32| {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, x) in l.iter().enumerate() {
                let p = std::f32::consts::TAU * hz * i as f32 / card;
                re += x * p.cos();
                im += x * p.sin();
            }
            re * re + im * im
        };
        (150..260)
            .max_by(|a, b| power(*a as f32).total_cmp(&power(*b as f32)))
            .unwrap()
    };
    assert!((183..=187).contains(&strongest(48_000.0, 1.0)));
    assert!((183..=187).contains(&strongest(44_100.0, 1.0)));
    let approaching = strongest(48_000.0, 1.25);
    assert!((228..=234).contains(&approaching), "{approaching}");
}
