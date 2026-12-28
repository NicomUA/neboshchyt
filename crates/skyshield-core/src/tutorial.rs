#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialStep {
  Objective,
  Radar,
  Help,
  Attempts,
  Countdown,
  Range,
  Options,
  Destroy,
  SecondTarget,
  Independent,
  Completed,
}

impl TutorialStep {
  pub fn is_practical(self) -> bool {
    matches!(self, Self::Destroy | Self::Independent)
  }

  pub fn next_info(self) -> Option<Self> {
    match self {
      Self::Objective => Some(Self::Radar),
      Self::Radar => Some(Self::Help),
      Self::Help => Some(Self::Attempts),
      Self::Attempts => Some(Self::Countdown),
      Self::Countdown => Some(Self::Range),
      Self::Range => Some(Self::Options),
      Self::Options => Some(Self::Destroy),
      Self::SecondTarget => Some(Self::Independent),
      Self::Destroy | Self::Independent | Self::Completed => None,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn info_steps_advance_in_order_to_the_practical_step() {
    let mut step = TutorialStep::Objective;
    let mut seen = vec![step];
    while let Some(next) = step.next_info() {
      step = next;
      seen.push(step);
    }
    assert_eq!(
      seen,
      vec![
        TutorialStep::Objective,
        TutorialStep::Radar,
        TutorialStep::Help,
        TutorialStep::Attempts,
        TutorialStep::Countdown,
        TutorialStep::Range,
        TutorialStep::Options,
        TutorialStep::Destroy,
      ]
    );
    assert!(TutorialStep::Destroy.is_practical());
    assert!(!TutorialStep::Options.is_practical());
  }
}
