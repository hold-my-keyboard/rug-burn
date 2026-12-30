//! Musical timeline metadata loaded from Faber `.timeline.json` sidecars.
//!
//! Each exported loop may sit beside a `<stem>.timeline.json` file describing its tempo, time
//! signature, bars, named sections, and cue markers. When no sidecar is present, [`Timeline::synthetic`]
//! provides a deterministic 4/4 grid for fallback playback.

use crate::SAMPLE_RATE;
use serde::{Deserialize, Serialize};

fn default_sample_rate() -> u32 {
    SAMPLE_RATE
}

fn default_bpm() -> f64 {
    120.0
}

fn default_numerator() -> u32 {
    4
}

fn default_denominator() -> u32 {
    4
}

fn default_bar() -> u32 {
    1
}

/// Complete musical timeline for a looping song.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Timeline {
    #[serde(default)]
    pub document_id: String,
    #[serde(default)]
    pub document_name: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default)]
    pub total_frames: u64,
    #[serde(default)]
    pub duration_secs: f64,
    #[serde(default)]
    pub start_beat: f64,
    #[serde(default)]
    pub end_beat: f64,
    #[serde(default)]
    pub seamless_loop: bool,
    #[serde(default)]
    pub tempos: Vec<TempoEvent>,
    #[serde(default)]
    pub signatures: Vec<SignatureEvent>,
    #[serde(default)]
    pub bars: Vec<TimelineBar>,
    #[serde(default)]
    pub sections: Vec<TimelineMarker>,
    #[serde(default)]
    pub cues: Vec<TimelineCue>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            document_id: String::new(),
            document_name: String::new(),
            revision: 0,
            sample_rate: SAMPLE_RATE,
            total_frames: 0,
            duration_secs: 0.0,
            start_beat: 0.0,
            end_beat: 0.0,
            seamless_loop: true,
            tempos: Vec::new(),
            signatures: Vec::new(),
            bars: Vec::new(),
            sections: Vec::new(),
            cues: Vec::new(),
        }
    }
}

/// A tempo change event in the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TempoEvent {
    #[serde(default)]
    pub sample_frame: u64,
    #[serde(default)]
    pub secs: f64,
    #[serde(default)]
    pub beat: f64,
    #[serde(default = "default_bpm")]
    pub bpm: f64,
    #[serde(default)]
    pub ramp_from_previous: bool,
}

impl Default for TempoEvent {
    fn default() -> Self {
        Self {
            sample_frame: 0,
            secs: 0.0,
            beat: 0.0,
            bpm: 120.0,
            ramp_from_previous: false,
        }
    }
}

/// A time-signature change event in the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SignatureEvent {
    #[serde(default)]
    pub sample_frame: u64,
    #[serde(default)]
    pub secs: f64,
    #[serde(default)]
    pub beat: f64,
    #[serde(default = "default_numerator")]
    pub numerator: u32,
    #[serde(default = "default_denominator")]
    pub denominator: u32,
}

impl Default for SignatureEvent {
    fn default() -> Self {
        Self {
            sample_frame: 0,
            secs: 0.0,
            beat: 0.0,
            numerator: 4,
            denominator: 4,
        }
    }
}

/// One bar span in the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TimelineBar {
    #[serde(default = "default_bar")]
    pub bar: u32,
    #[serde(default)]
    pub sample_frame: u64,
    #[serde(default)]
    pub end_sample_frame: Option<u64>,
    #[serde(default)]
    pub secs: f64,
    #[serde(default)]
    pub start_beat: f64,
    #[serde(default)]
    pub end_beat: f64,
}

/// A named section marker in the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TimelineMarker {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub beat: f64,
    #[serde(default = "default_bar")]
    pub bar: u32,
    #[serde(default)]
    pub sample_frame: u64,
    #[serde(default)]
    pub end_sample_frame: Option<u64>,
    #[serde(default)]
    pub secs: f64,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// A cue marker in the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TimelineCue {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub beat: f64,
    #[serde(default = "default_bar")]
    pub bar: u32,
    #[serde(default)]
    pub sample_frame: u64,
    #[serde(default)]
    pub end_sample_frame: Option<u64>,
    #[serde(default)]
    pub secs: f64,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Evaluated timeline state at a single playback timestamp.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineSnapshot {
    pub loop_secs: f64,
    pub sample_frame: u64,
    pub bpm: f64,
    pub numerator: u32,
    pub denominator: u32,
    /// Zero-based bar index inside the loop.
    pub bar_index: u32,
    /// One-based bar number.
    pub bar_number: u32,
    pub bar_progress: f32,
    pub beat: f64,
    pub beat_in_bar: f32,
    pub beat_phase: f32,
    pub section_index: usize,
    pub section_name: String,
    pub section_tags: Vec<String>,
    pub section_progress: f32,
    pub active_cue: Option<TimelineCue>,
}

impl Default for TimelineSnapshot {
    fn default() -> Self {
        Self {
            loop_secs: 0.0,
            sample_frame: 0,
            bpm: 120.0,
            numerator: 4,
            denominator: 4,
            bar_index: 0,
            bar_number: 1,
            bar_progress: 0.0,
            beat: 0.0,
            beat_in_bar: 0.0,
            beat_phase: 0.0,
            section_index: 0,
            section_name: String::new(),
            section_tags: Vec::new(),
            section_progress: 0.0,
            active_cue: None,
        }
    }
}

impl Timeline {
    /// Deserializes a `.timeline.json` sidecar string.
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        let mut timeline: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        timeline.tempos.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        timeline
            .signatures
            .sort_by(|a, b| a.secs.total_cmp(&b.secs));
        timeline.bars.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        timeline.sections.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        timeline.cues.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        Ok(timeline)
    }

    /// Generates a deterministic 4/4 timeline when no `.timeline.json` sidecar is available.
    pub fn synthetic(bars: u32, duration_secs: f64) -> Self {
        if bars == 0 || !duration_secs.is_finite() || duration_secs <= 0.0 {
            return Self {
                duration_secs: if duration_secs.is_finite() && duration_secs > 0.0 {
                    duration_secs
                } else {
                    0.0
                },
                ..Self::default()
            };
        }

        let rate = SAMPLE_RATE;
        let total_frames = (duration_secs * f64::from(rate)).round().max(1.0) as u64;
        let bpm = (240.0 * f64::from(bars) / duration_secs).clamp(20.0, 400.0);
        let end_beat = f64::from(bars) * 4.0;
        let bar_secs = duration_secs / f64::from(bars);

        let bar_entries: Vec<TimelineBar> = (0..bars)
            .map(|i| {
                let start_secs = f64::from(i) * bar_secs;
                let sample_frame = ((start_secs / duration_secs) * total_frames as f64)
                    .round()
                    .clamp(0.0, total_frames as f64) as u64;
                let end_sample_frame = if i + 1 == bars {
                    total_frames
                } else {
                    let next_secs = f64::from(i + 1) * bar_secs;
                    ((next_secs / duration_secs) * total_frames as f64)
                        .round()
                        .clamp(sample_frame as f64, total_frames as f64) as u64
                };
                TimelineBar {
                    bar: i + 1,
                    sample_frame,
                    end_sample_frame: Some(end_sample_frame),
                    secs: start_secs,
                    start_beat: f64::from(i) * 4.0,
                    end_beat: f64::from(i + 1) * 4.0,
                }
            })
            .collect();

        const LABELS: [(&str, &str); 4] = [
            ("Intro", "intro"),
            ("Groove", "groove"),
            ("Hook", "hook"),
            ("Turnaround", "turnaround"),
        ];
        let section_count = bars.min(4);
        let mut sections = Vec::with_capacity(section_count as usize);
        let mut cues = Vec::with_capacity(section_count as usize);
        for s in 0..section_count {
            let start_bar_idx = ((s * bars) / section_count) as usize;
            let end_bar_idx = (((s + 1) * bars) / section_count) as usize;
            let start_bar = &bar_entries[start_bar_idx];
            let end_frame = bar_entries
                .get(end_bar_idx.saturating_sub(1))
                .and_then(|b| b.end_sample_frame)
                .unwrap_or(total_frames);
            let (name, tag) = LABELS[s as usize];
            let id = format!("syn-sec-{}", s + 1);
            let tags = vec!["section".to_string(), tag.to_string()];
            sections.push(TimelineMarker {
                id: id.clone(),
                name: name.to_string(),
                beat: start_bar.start_beat,
                bar: start_bar.bar,
                sample_frame: start_bar.sample_frame,
                end_sample_frame: Some(end_frame),
                secs: start_bar.secs,
                tags: tags.clone(),
            });
            cues.push(TimelineCue {
                kind: "marker".to_string(),
                id,
                name: name.to_string(),
                beat: start_bar.start_beat,
                bar: start_bar.bar,
                sample_frame: start_bar.sample_frame,
                end_sample_frame: Some(end_frame),
                secs: start_bar.secs,
                tags,
            });
        }

        Self {
            document_id: "synthetic".to_string(),
            document_name: "synthetic".to_string(),
            revision: 1,
            sample_rate: rate,
            total_frames,
            duration_secs,
            start_beat: 0.0,
            end_beat,
            seamless_loop: true,
            tempos: vec![TempoEvent {
                sample_frame: 0,
                secs: 0.0,
                beat: 0.0,
                bpm,
                ramp_from_previous: false,
            }],
            signatures: vec![SignatureEvent {
                sample_frame: 0,
                secs: 0.0,
                beat: 0.0,
                numerator: 4,
                denominator: 4,
            }],
            bars: bar_entries,
            sections,
            cues,
        }
    }

    /// Wraps `t` into `[0.0, duration_secs)`. Caller must ensure `duration_secs > 0.0` and finite.
    fn wrap_secs(&self, t: f64) -> f64 {
        let wrapped = t.rem_euclid(self.duration_secs);
        if wrapped >= self.duration_secs || wrapped < 0.0 || !wrapped.is_finite() {
            0.0
        } else {
            wrapped
        }
    }

    /// Evaluates the musical state at `elapsed_secs`, wrapping seamlessly at `duration_secs`.
    pub fn snapshot_at(&self, elapsed_secs: f64) -> TimelineSnapshot {
        let default_bpm = self
            .tempos
            .first()
            .map(|t| t.bpm)
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(120.0);
        let default_sig = self.signatures.first();
        let default_num = default_sig.map(|s| s.numerator.max(1)).unwrap_or(4);
        let default_den = default_sig.map(|s| s.denominator.max(1)).unwrap_or(4);

        if !self.duration_secs.is_finite() || self.duration_secs <= 0.0 || !elapsed_secs.is_finite()
        {
            return TimelineSnapshot {
                bpm: default_bpm,
                numerator: default_num,
                denominator: default_den,
                ..TimelineSnapshot::default()
            };
        }

        let loop_secs = self.wrap_secs(elapsed_secs);

        let sample_frame = if self.total_frames > 0 {
            let raw = ((loop_secs / self.duration_secs) * self.total_frames as f64).floor();
            (raw.max(0.0) as u64).min(self.total_frames - 1)
        } else if self.sample_rate > 0 {
            (loop_secs * f64::from(self.sample_rate)).floor().max(0.0) as u64
        } else {
            0
        };

        let bpm = self
            .tempos
            .iter()
            .rposition(|t| t.secs <= loop_secs)
            .map(|idx| {
                let curr = &self.tempos[idx];
                if let Some(next) = self.tempos.get(idx + 1)
                    && next.ramp_from_previous
                    && next.secs > curr.secs
                {
                    let frac = ((loop_secs - curr.secs) / (next.secs - curr.secs)).clamp(0.0, 1.0);
                    curr.bpm + (next.bpm - curr.bpm) * frac
                } else {
                    curr.bpm
                }
            })
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(default_bpm);

        let sig = self
            .signatures
            .iter()
            .rposition(|s| s.secs <= loop_secs)
            .map(|idx| &self.signatures[idx])
            .or(default_sig);
        let numerator = sig.map_or(4, |s| s.numerator.max(1));
        let denominator = sig.map_or(4, |s| s.denominator.max(1));
        let beats_per_bar = f64::from(numerator) * (4.0 / f64::from(denominator));

        let (bar_index, bar_number, bar_progress, beat, beat_in_bar) = if !self.bars.is_empty() {
            let idx = self
                .bars
                .iter()
                .rposition(|b| b.secs <= loop_secs)
                .unwrap_or(0);
            let bar = &self.bars[idx];
            let start_secs = bar.secs;
            let end_secs = self
                .bars
                .get(idx + 1)
                .map_or(self.duration_secs, |next| next.secs);
            let span_secs = (end_secs - start_secs).max(1e-9);
            let progress = ((loop_secs - start_secs) / span_secs).clamp(0.0, 1.0);
            let beat_span = bar.end_beat - bar.start_beat;
            let (beat, in_bar) = if beat_span.is_finite() && beat_span > 0.0 {
                let offset = progress * beat_span;
                (bar.start_beat + offset, offset as f32)
            } else {
                let offset = progress * beats_per_bar;
                (bar.start_beat + offset, offset as f32)
            };
            (idx as u32, bar.bar.max(1), progress as f32, beat, in_bar)
        } else {
            let beat_offset = loop_secs * (bpm / 60.0);
            let beat = self.start_beat + beat_offset;
            let bar_f = beat_offset / beats_per_bar.max(1.0);
            let bar_idx = bar_f.floor().max(0.0) as u32;
            let progress = bar_f.fract().clamp(0.0, 1.0);
            let in_bar = (progress * beats_per_bar) as f32;
            (bar_idx, bar_idx + 1, progress as f32, beat, in_bar)
        };

        let beat_phase = beat.rem_euclid(1.0) as f32;
        let beat_phase = if beat_phase >= 1.0 || !beat_phase.is_finite() {
            0.0
        } else {
            beat_phase
        };

        let (section_index, section_name, section_tags, section_progress) =
            if !self.sections.is_empty() {
                let has_section_tag = self
                    .sections
                    .iter()
                    .any(|s| s.tags.iter().any(|t| t == "section"));
                let mut count = 0usize;
                let mut first_sec: Option<&TimelineMarker> = None;
                let mut chosen_idx: usize = 0;
                let mut chosen_sec: Option<&TimelineMarker> = None;
                let mut next_sec: Option<&TimelineMarker> = None;
                let mut last_sec: Option<&TimelineMarker> = None;
                for sec in self
                    .sections
                    .iter()
                    .filter(|s| !has_section_tag || s.tags.iter().any(|t| t == "section"))
                {
                    if first_sec.is_none() {
                        first_sec = Some(sec);
                    }
                    if sec.secs <= loop_secs {
                        chosen_idx = count;
                        chosen_sec = Some(sec);
                        next_sec = None;
                    } else if chosen_sec.is_some() && next_sec.is_none() {
                        next_sec = Some(sec);
                    }
                    last_sec = Some(sec);
                    count += 1;
                }
                if chosen_sec.is_none() {
                    chosen_idx = count.saturating_sub(1);
                    chosen_sec = last_sec;
                }
                if let (Some(first), Some(sec)) = (first_sec, chosen_sec) {
                    let progress = if let Some(next) = next_sec {
                        let dur = (next.secs - sec.secs).max(1e-9);
                        ((loop_secs - sec.secs) / dur).clamp(0.0, 1.0) as f32
                    } else {
                        let first_secs = first.secs.max(0.0);
                        let dur = ((self.duration_secs - sec.secs).max(0.0) + first_secs).max(1e-9);
                        let in_sec = if loop_secs >= sec.secs {
                            loop_secs - sec.secs
                        } else {
                            (self.duration_secs - sec.secs).max(0.0) + loop_secs
                        };
                        (in_sec / dur).clamp(0.0, 1.0) as f32
                    };
                    (chosen_idx, sec.name.clone(), sec.tags.clone(), progress)
                } else {
                    (0, String::new(), Vec::new(), 0.0)
                }
            } else {
                (0, String::new(), Vec::new(), 0.0)
            };

        let active_cue = if self.cues.is_empty() {
            None
        } else {
            let idx = self
                .cues
                .iter()
                .rposition(|c| c.secs <= loop_secs)
                .unwrap_or(self.cues.len() - 1);
            Some(self.cues[idx].clone())
        };

        TimelineSnapshot {
            loop_secs,
            sample_frame,
            bpm,
            numerator,
            denominator,
            bar_index,
            bar_number,
            bar_progress,
            beat,
            beat_in_bar,
            beat_phase,
            section_index,
            section_name,
            section_tags,
            section_progress,
            active_cue,
        }
    }

    /// Returns all cues crossed in the half-open loop interval `(prev_elapsed_secs, curr_elapsed_secs]`.
    ///
    /// Handles both monotonic advances (`prev <= curr`) and wraparound (`curr < prev`, or unwrapped
    /// advances crossing `duration_secs`), without duplicating or dropping cues at `0.0` or loop end.
    pub fn cues_crossed(
        &self,
        prev_elapsed_secs: f64,
        curr_elapsed_secs: f64,
    ) -> Vec<&TimelineCue> {
        if !self.duration_secs.is_finite()
            || self.duration_secs <= 0.0
            || self.cues.is_empty()
            || !prev_elapsed_secs.is_finite()
            || !curr_elapsed_secs.is_finite()
        {
            return Vec::new();
        }

        let prev = self.wrap_secs(prev_elapsed_secs);
        let curr = self.wrap_secs(curr_elapsed_secs);

        // If caller passed unwrapped timestamps spanning at least one full loop, return all cues
        // in loop order starting just after `prev` and wrapping through `prev`.
        if curr_elapsed_secs > prev_elapsed_secs
            && curr_elapsed_secs - prev_elapsed_secs >= self.duration_secs
        {
            let mut out = Vec::with_capacity(self.cues.len());
            out.extend(self.cues.iter().filter(|c| self.wrap_secs(c.secs) > prev));
            out.extend(self.cues.iter().filter(|c| self.wrap_secs(c.secs) <= prev));
            return out;
        }

        if prev == curr {
            return Vec::new();
        }

        if prev < curr {
            self.cues
                .iter()
                .filter(|c| {
                    let t = self.wrap_secs(c.secs);
                    t > prev && t <= curr
                })
                .collect()
        } else {
            let mut out = Vec::new();
            out.extend(self.cues.iter().filter(|c| self.wrap_secs(c.secs) > prev));
            out.extend(self.cues.iter().filter(|c| self.wrap_secs(c.secs) <= curr));
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_JSON: &str = r#"{
        "document_id": "doc-buggy",
        "document_name": "Garage Buggy",
        "revision": 7,
        "sample_rate": 48000,
        "total_frames": 192000,
        "duration_secs": 4.0,
        "start_beat": 0.0,
        "end_beat": 8.0,
        "seamless_loop": true,
        "tempos": [{ "sample_frame": 0, "secs": 0.0, "beat": 0.0, "bpm": 120.0, "ramp_from_previous": false }],
        "signatures": [{ "sample_frame": 0, "secs": 0.0, "beat": 0.0, "numerator": 4, "denominator": 4 }],
        "bars": [
            { "bar": 1, "sample_frame": 0, "end_sample_frame": 96000, "secs": 0.0, "start_beat": 0.0, "end_beat": 4.0 },
            { "bar": 2, "sample_frame": 96000, "end_sample_frame": 192000, "secs": 2.0, "start_beat": 4.0, "end_beat": 8.0 }
        ],
        "sections": [
            { "id": "sec-1", "name": "Intro", "beat": 0.0, "bar": 1, "sample_frame": 0, "end_sample_frame": 96000, "secs": 0.0, "tags": ["section", "intro"] },
            { "id": "sec-2", "name": "Hook", "beat": 4.0, "bar": 2, "sample_frame": 96000, "end_sample_frame": 192000, "secs": 2.0, "tags": ["section", "hook"] }
        ],
        "cues": [
            { "kind": "marker", "id": "cue-0", "name": "Downbeat", "beat": 0.0, "bar": 1, "sample_frame": 0, "end_sample_frame": null, "secs": 0.0, "tags": ["cue", "hero"] },
            { "kind": "marker", "id": "cue-1", "name": "Drop", "beat": 4.0, "bar": 2, "sample_frame": 96000, "secs": 2.0, "tags": ["cue", "low_angle"] },
            { "kind": "marker", "id": "cue-2", "name": "Tag", "beat": 7.0, "bar": 2, "sample_frame": 168000, "secs": 3.5, "tags": ["cue", "detail"] }
        ]
    }"#;

    #[test]
    fn parses_faber_json_and_minimal_defaults() {
        let tl = Timeline::from_json_str(SAMPLE_JSON).unwrap();
        assert_eq!(tl.document_id, "doc-buggy");
        assert_eq!(tl.total_frames, 192_000);
        assert_eq!(tl.bars.len(), 2);
        assert_eq!(tl.sections.len(), 2);
        assert_eq!(tl.cues.len(), 3);
        assert_eq!(tl.cues[0].end_sample_frame, None);
        assert_eq!(tl.cues[1].end_sample_frame, None);

        // Minimal JSON with omitted arrays and optional fields must deserialize cleanly.
        let minimal = Timeline::from_json_str(r#"{"duration_secs": 8.0}"#).unwrap();
        assert_eq!(minimal.sample_rate, SAMPLE_RATE);
        assert!(minimal.tempos.is_empty());
        assert!(minimal.sections.is_empty());
        assert!(minimal.cues.is_empty());
    }

    #[test]
    fn snapshot_at_handles_mid_loop_and_wraparound() {
        let tl = Timeline::from_json_str(SAMPLE_JSON).unwrap();

        let s0 = tl.snapshot_at(0.0);
        assert_eq!(s0.bar_index, 0);
        assert_eq!(s0.bar_number, 1);
        assert_eq!(s0.section_name, "Intro");
        assert!((s0.beat_phase - 0.0).abs() < 1e-6);
        assert_eq!(s0.active_cue.as_ref().map(|c| c.id.as_str()), Some("cue-0"));

        let s_mid = tl.snapshot_at(2.25);
        assert_eq!(s_mid.bar_index, 1);
        assert_eq!(s_mid.bar_number, 2);
        assert!((s_mid.bar_progress - 0.125).abs() < 1e-5);
        assert!((s_mid.beat - 4.5).abs() < 1e-6);
        assert!((s_mid.beat_phase - 0.5).abs() < 1e-5);
        assert_eq!(s_mid.section_index, 1);
        assert_eq!(s_mid.section_name, "Hook");
        assert!((s_mid.section_progress - 0.125).abs() < 1e-5);
        assert_eq!(
            s_mid.active_cue.as_ref().map(|c| c.id.as_str()),
            Some("cue-1")
        );

        // Wraparound across multiple loops (e.g. 10.25 s == 2.25 s in a 4.0 s loop).
        let s_wrap = tl.snapshot_at(10.25);
        assert!((s_wrap.loop_secs - s_mid.loop_secs).abs() < 1e-9);
        assert_eq!(s_wrap.bar_index, s_mid.bar_index);
        assert_eq!(s_wrap.sample_frame, s_mid.sample_frame);
        assert_eq!(s_wrap.section_name, s_mid.section_name);

        // Exact loop end wraps cleanly to 0.0 and frame 0.
        let s_end = tl.snapshot_at(4.0);
        assert!((s_end.loop_secs - 0.0).abs() < 1e-9);
        assert_eq!(s_end.sample_frame, 0);
        assert_eq!(s_end.bar_index, 0);
    }

    #[test]
    fn cues_crossed_handles_monotonic_and_wraparound_without_duplication() {
        let tl = Timeline::from_json_str(SAMPLE_JSON).unwrap();

        // Monotonic step hitting cue-1 at 2.0 (half-open (prev, curr]).
        let hit: Vec<_> = tl
            .cues_crossed(1.5, 2.0)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(hit, vec!["cue-1"]);

        // Next frame starting at 2.0 must NOT re-trigger cue-1.
        let next: Vec<_> = tl
            .cues_crossed(2.0, 2.1)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert!(next.is_empty());

        // Pre-wrapped step crossing cue-2 (3.5) and cue-0 (0.0).
        let wrap: Vec<_> = tl
            .cues_crossed(3.4, 0.2)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(wrap, vec!["cue-2", "cue-0"]);

        // Frame right after 0.0 must NOT re-trigger cue-0.
        let after_zero: Vec<_> = tl
            .cues_crossed(0.0, 0.1)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert!(after_zero.is_empty());

        // Pre-wrapped landing exactly on 0.0 triggers cue-0 once.
        let exact_zero: Vec<_> = tl
            .cues_crossed(3.6, 0.0)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(exact_zero, vec!["cue-0"]);

        // Unwrapped cross-boundary step (3.4 -> 4.2).
        let unwrapped: Vec<_> = tl
            .cues_crossed(3.4, 4.2)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(unwrapped, vec!["cue-2", "cue-0"]);
    }

    #[test]
    fn synthetic_builds_deterministic_four_section_timeline() {
        let tl = Timeline::synthetic(8, 16.0);
        assert_eq!(tl.bars.len(), 8);
        assert_eq!(tl.sections.len(), 4);
        assert_eq!(tl.cues.len(), 4);
        assert!((tl.tempos[0].bpm - 120.0).abs() < 1e-6);
        let snap = tl.snapshot_at(8.5);
        assert_eq!(snap.bar_index, 4);
        assert_eq!(snap.bar_number, 5);
        assert_eq!(snap.section_name, "Hook");
        assert!((snap.beat_phase - 0.0).abs() < 1e-5);
    }

    #[test]
    fn empty_and_zero_duration_guards_never_panic_or_produce_nan() {
        let empty = Timeline::default();
        let snap = empty.snapshot_at(3.5);
        assert!(snap.loop_secs.is_finite());
        assert!(snap.bar_progress.is_finite());
        assert!(snap.beat_phase.is_finite());
        assert!(snap.section_progress.is_finite());
        assert!(empty.cues_crossed(0.0, 1.0).is_empty());

        let zero = Timeline::synthetic(0, 0.0);
        let snap_zero = zero.snapshot_at(f64::NAN);
        assert_eq!(snap_zero.loop_secs, 0.0);
        assert!(zero.cues_crossed(0.0, 0.5).is_empty());

        let no_arrays = Timeline {
            duration_secs: 8.0,
            sample_rate: 48_000,
            total_frames: 384_000,
            ..Timeline::default()
        };
        let s = no_arrays.snapshot_at(1.25);
        assert_eq!(s.bpm, 120.0);
        assert_eq!(s.bar_index, 0);
        assert_eq!(s.section_name, "");
        assert_eq!(s.active_cue, None);
    }

    #[test]
    fn cue_markers_in_sections_do_not_shadow_section_markers() {
        let json = r#"{
            "sample_rate": 48000,
            "total_frames": 384000,
            "duration_secs": 8.0,
            "sections": [
                { "id": "m1", "name": "Intro", "secs": 0.0, "tags": ["section", "intro"] },
                { "id": "m2", "name": "Hero Cue", "secs": 0.0, "tags": ["cue", "hero"] },
                { "id": "m3", "name": "Mid Cue", "secs": 2.0, "tags": ["cue", "low_angle"] },
                { "id": "m4", "name": "Hook", "secs": 4.0, "tags": ["section", "hook"] },
                { "id": "m5", "name": "Drop Cue", "secs": 4.0, "tags": ["cue", "drop"] }
            ],
            "cues": [
                { "id": "m2", "name": "Hero Cue", "secs": 0.0, "tags": ["cue", "hero"] },
                { "id": "m3", "name": "Mid Cue", "secs": 2.0, "tags": ["cue", "low_angle"] },
                { "id": "m5", "name": "Drop Cue", "secs": 4.0, "tags": ["cue", "drop"] }
            ]
        }"#;
        let tl = Timeline::from_json_str(json).unwrap();

        // Co-located cue at 0.0 must not shadow Intro.
        let s0 = tl.snapshot_at(0.0);
        assert_eq!(s0.section_index, 0);
        assert_eq!(s0.section_name, "Intro");
        assert_eq!(s0.section_tags, vec!["section", "intro"]);
        assert!((s0.section_progress - 0.0).abs() < 1e-6);

        // Mid-section cue at 2.0 must not shadow Intro; progress is measured to Hook (4.0).
        let s2 = tl.snapshot_at(2.0);
        assert_eq!(s2.section_index, 0);
        assert_eq!(s2.section_name, "Intro");
        assert!((s2.section_progress - 0.5).abs() < 1e-5);
        assert_eq!(
            s2.active_cue.as_ref().map(|c| c.name.as_str()),
            Some("Mid Cue")
        );

        // Co-located cue at 4.0 must not shadow Hook; section_index is 1 among "section" markers.
        let s6 = tl.snapshot_at(6.0);
        assert_eq!(s6.section_index, 1);
        assert_eq!(s6.section_name, "Hook");
        assert_eq!(s6.section_tags, vec!["section", "hook"]);
        assert!((s6.section_progress - 0.5).abs() < 1e-5);

        // Fallback when no entries carry "section" tag: all entries in `sections` are used.
        let untagged = Timeline::from_json_str(
            r#"{
                "duration_secs": 8.0,
                "sections": [
                    { "id": "u1", "name": "Part A", "secs": 0.0, "tags": ["intro"] },
                    { "id": "u2", "name": "Part B", "secs": 4.0, "tags": ["hook"] }
                ]
            }"#,
        )
        .unwrap();
        let su = untagged.snapshot_at(5.0);
        assert_eq!(su.section_index, 1);
        assert_eq!(su.section_name, "Part B");
        assert!((su.section_progress - 0.25).abs() < 1e-5);
    }
}
