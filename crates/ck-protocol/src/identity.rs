use serde::{Deserialize, Serialize};

/// What the stick asks the contestant to type before the desktop appears. Exactly one of the two
/// is ever asked, never both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum IdentityRequired {
    /// Nothing is asked.
    #[default]
    None,
    /// The contestant's name; the answer is a `name` event, a [`PersonName`](crate::PersonName).
    Name,
    /// The team name; the answer is a `team` event, a [`TeamName`](crate::TeamName).
    Team,
}

impl IdentityRequired {
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}
