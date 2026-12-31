//! The build on the turntable: may be over budget while parts are being swapped, remembers what was
//! there before.

use super::parts::{Part, Slot};
use super::shelf::NAME_LENGTH;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::loadout::PaintJob;
use core_sim::prelude::*;

/// Steps that can be taken back.
const HISTORY: usize = 100;

/// Whether a part can go onto the draft.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// It is on already.
    Fitted,
    Fits,
    /// It can be bolted on, but something else has to go before the car may leave.
    OverBudget(String),
    /// It cannot be bolted on. Says why.
    Misfit(&'static str),
}

/// A build to go back to, or forward to.
#[derive(Clone, Debug)]
struct Step {
    build: Loadout,
    /// The step leads to another car. Only then does `file` count: where that car is saved.
    other_car: bool,
    file: Option<String>,
}

/// The build being worked on.
#[derive(Resource, Clone, Debug)]
pub struct Draft {
    build: Loadout,
    /// File on the shelf this build was loaded from or saved to.
    pub file: Option<String>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Changes with the same tag are one step for undo: one drag of a slider.
    open_step: Option<&'static str>,
    /// What each shell had when it was last on the turntable, so looking at another one loses
    /// nothing.
    parked: HashMap<Shell, Loadout>,
}

impl Draft {
    pub fn new(build: Loadout) -> Self {
        Self {
            build,
            file: None,
            undo: Vec::new(),
            redo: Vec::new(),
            open_step: None,
            parked: HashMap::default(),
        }
    }

    pub fn build(&self) -> &Loadout {
        &self.build
    }

    /// The build with another part, without fitting it.
    pub fn with(&self, part: Part) -> Loadout {
        let mut build = self.build.clone();
        match part {
            Part::Shell(shell) if shell != build.shell => return self.on_shell(shell),
            Part::Shell(_) => {}
            Part::Drivetrain(d) => build.drivetrain = d,
            Part::Primary(p) => build.primary = p,
            Part::Secondary(s) => build.secondary = s,
            Part::Core(c) => build.core = c,
        }
        build
    }

    /// Another shell arrives with the parts it had last time, or its stock parts. A name and a
    /// paint job the player made come along.
    fn on_shell(&self, shell: Shell) -> Loadout {
        let mut build = self
            .parked
            .get(&shell)
            .cloned()
            .unwrap_or_else(|| Loadout::stock(shell));
        let factory = Loadout::stock(self.build.shell);
        if self.build.name != factory.name {
            build.name.clone_from(&self.build.name);
        }
        if self.build.paint != factory.paint {
            build.paint = self.build.paint;
        }
        build
    }

    pub fn verdict(&self, part: Part) -> Verdict {
        if let Some(reason) = part.misfit(self.build.shell) {
            return Verdict::Misfit(reason);
        }
        if Part::of(&self.build, part.slot()) == part {
            return Verdict::Fitted;
        }
        match over_budget(&self.with(part)) {
            Some(reason) => Verdict::OverBudget(reason),
            None => Verdict::Fits,
        }
    }

    /// Bolts a part on. An error is the reason why it stays off.
    pub fn fit(&mut self, part: Part) -> Result<(), &'static str> {
        if let Some(reason) = part.misfit(self.build.shell) {
            return Err(reason);
        }
        let next = self.with(part);
        if part.slot() == Slot::Shell {
            self.parked.insert(self.build.shell, self.build.clone());
        }
        self.change(None, |build| *build = next);
        Ok(())
    }

    pub fn paint(&mut self, tag: &'static str, edit: impl FnOnce(&mut PaintJob)) {
        self.change(Some(tag), |build| edit(&mut build.paint));
    }

    pub fn rename(&mut self, name: &str) {
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(NAME_LENGTH)
            .collect();
        let name = name.trim();
        if !name.is_empty() {
            self.change(None, |build| build.name = name.to_owned());
        }
    }

    /// Puts a whole build on the turntable.
    pub fn load(&mut self, build: Loadout, file: Option<String>) {
        self.parked.insert(self.build.shell, self.build.clone());
        let left = std::mem::replace(&mut self.file, file);
        if self.change(None, |current| *current = build)
            && let Some(step) = self.undo.last_mut()
        {
            step.other_car = true;
            step.file = left;
        }
    }

    /// Ends the current slider drag: the next change is a step of its own.
    pub fn end_step(&mut self) {
        self.open_step = None;
    }

    /// Whether the edit made a difference.
    fn change(&mut self, tag: Option<&'static str>, edit: impl FnOnce(&mut Loadout)) -> bool {
        let before = self.build.clone();
        edit(&mut self.build);
        if self.build == before {
            return false;
        }
        if tag.is_none() || self.open_step != tag {
            self.undo.push(Step {
                build: before,
                other_car: false,
                file: None,
            });
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
        self.open_step = tag;
        self.redo.clear();
        true
    }

    pub fn undo(&mut self) -> bool {
        self.open_step = None;
        let Some(before) = self.undo.pop() else {
            return false;
        };
        let after = self.go_to(before);
        self.redo.push(after);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.open_step = None;
        let Some(after) = self.redo.pop() else {
            return false;
        };
        let before = self.go_to(after);
        self.undo.push(before);
        true
    }

    /// Swaps what is on the turntable with a step. Another car brings its own file along, or saving
    /// would write one car over the other.
    fn go_to(&mut self, mut step: Step) -> Step {
        std::mem::swap(&mut self.build, &mut step.build);
        if step.other_car {
            std::mem::swap(&mut self.file, &mut step.file);
        }
        step
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// `3 too heavy, 1.5 too hot`, or nothing if the build stays within all three limits.
pub fn over_budget(build: &Loadout) -> Option<String> {
    let (used, limit) = (build.used(), build.limit());
    let too_much: Vec<String> = [
        (used.weight - limit.weight, "too heavy"),
        (used.power - limit.power, "power short"),
        (used.heat - limit.heat, "too hot"),
    ]
    .into_iter()
    .filter(|(over, _)| *over > 1e-3)
    .map(|(over, what)| format!("{} {what}", number(over)))
    .collect();
    (!too_much.is_empty()).then(|| too_much.join(", "))
}

/// Budget numbers come in halves: `4`, `4.5`.
pub fn number(value: f32) -> String {
    let tenths = (value * 10.0).round() as i32;
    if tenths % 10 == 0 {
        format!("{}", tenths / 10)
    } else {
        format!("{:.1}", tenths as f32 / 10.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(shell: Shell) -> Draft {
        Draft::new(Loadout::stock(shell))
    }

    #[test]
    fn verdicts_name_the_problem() {
        let mut draft = draft(Shell::Dustmite);
        let treads = Part::Drivetrain(Drivetrain::Treads);
        assert_eq!(
            draft.verdict(treads),
            Verdict::OverBudget("5.5 too heavy".into())
        );
        assert_eq!(
            draft.verdict(Part::Primary(PrimaryWeapon::NailGatling)),
            Verdict::Fitted
        );
        let trailer = Part::Secondary(SecondaryWeapon::SentryTrailer);
        assert!(matches!(draft.verdict(trailer), Verdict::Misfit(_)));
        let before = draft.build().clone();
        assert!(draft.fit(trailer).is_err());
        assert_eq!(draft.build(), &before);
        // Over budget may be bolted on: the player swaps something else next.
        assert!(draft.fit(treads).is_ok());
        assert!(!draft.build().is_legal());
    }

    #[test]
    fn a_verdict_is_right_for_every_part_on_every_shell() {
        for shell in Shell::ALL {
            let draft = draft(shell);
            for part in Slot::ALL.into_iter().flat_map(Slot::parts) {
                let legal = draft.with(part).is_legal();
                match draft.verdict(part) {
                    Verdict::Fitted | Verdict::Fits => assert!(legal, "{shell:?} {part:?}"),
                    Verdict::OverBudget(_) | Verdict::Misfit(_) => {
                        assert!(!legal, "{shell:?} {part:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn looking_at_another_shell_loses_nothing() {
        let mut draft = draft(Shell::Brickhouse);
        draft
            .fit(Part::Primary(PrimaryWeapon::NailGatling))
            .unwrap();
        draft.paint("base", |p| p.base = [1, 2, 3]);
        draft.rename("Mine");
        let mine = draft.build().clone();
        draft.fit(Part::Shell(Shell::Skiff)).unwrap();
        assert!(draft.build().is_legal());
        assert_eq!(draft.build().paint.base, [1, 2, 3]);
        assert_eq!(draft.build().name, "Mine");
        draft.fit(Part::Shell(Shell::Brickhouse)).unwrap();
        assert_eq!(draft.build(), &mine);
    }

    #[test]
    fn a_slider_drag_is_one_step_back() {
        let mut draft = draft(Shell::Thimble);
        let start = draft.build().clone();
        for value in 0..50 {
            draft.paint("flake", |p| p.flake = value);
        }
        draft.end_step();
        draft.paint("flake", |p| p.flake = 200);
        draft.paint("roughness", |p| p.roughness = 9);
        assert!(draft.undo());
        assert_eq!(draft.build().paint.flake, 200);
        assert!(draft.undo());
        assert_eq!(draft.build().paint.flake, 49);
        assert!(draft.undo());
        assert_eq!(draft.build(), &start);
        assert!(!draft.undo());
        assert!(draft.redo() && draft.redo() && draft.redo() && !draft.redo());
        assert_eq!(draft.build().paint.roughness, 9);
    }

    #[test]
    fn a_step_back_to_another_car_takes_its_file_along() {
        let mut draft = draft(Shell::Thimble);
        draft.load(Loadout::stock(Shell::Skiff), Some("skiff".into()));
        draft.paint("base", |p| p.base = [1, 2, 3]);
        assert!(draft.undo());
        assert_eq!(draft.file.as_deref(), Some("skiff"));
        // The Thimble was never saved: saving it now must not write over the Skiff.
        assert!(draft.undo());
        assert_eq!(draft.build().shell, Shell::Thimble);
        assert_eq!(draft.file, None);
        draft.file = Some("thimble".into());
        assert!(draft.redo());
        assert_eq!(draft.build().shell, Shell::Skiff);
        assert_eq!(draft.file.as_deref(), Some("skiff"));
        assert!(draft.undo());
        assert_eq!(draft.file.as_deref(), Some("thimble"));
    }

    #[test]
    fn numbers_read_like_a_label() {
        assert_eq!(number(4.0), "4");
        assert_eq!(number(3.4999), "3.5");
        assert_eq!(number(0.5), "0.5");
    }
}
