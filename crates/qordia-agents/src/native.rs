//! What an agent has a native app do. Its program runs on the user's computer with their rights, so they
//! approve each use, and see what the program is given.

use qordia_core::Limit;
use qordia_manifest::Native;
use serde_json::{Map, Value};

use crate::quoting::quoted;
use crate::refusal::Refusal;

/// The program of a native app that an agent opens or raises an intent at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeUse {
    /// Where the program is, as the manifest names it.
    pub program: String,
    /// Each argument that the agent's context adds, as an approval shows it: whole, after the entry of
    /// the manifest that makes it. `None` with no context, and for a program that gets it over FDC3.
    pub arguments: Option<Vec<(String, String)>>,
}

impl NativeUse {
    /// The use of `native` with `context`, if the agent gives one.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unfilled`] when `native` cannot start with `context`, and [`Refusal::NotShown`] when
    /// an approval could not show whole what that adds.
    pub(crate) fn of(
        native: &Native,
        context: Option<&Map<String, Value>>,
    ) -> Result<Self, Refusal> {
        let context = context.filter(|_| !native.speaks_fdc3());
        let filled = context.map(|context| native.filled(context)).transpose();
        let mut arguments = filled.map_err(Refusal::Unfilled)?;
        let shows = |all: &Vec<(_, String)>| {
            let whole = all
                .iter()
                .all(|(_, argument)| quoted(argument) == *argument);
            whole && Limit::ApprovalFields.check(all.len()).is_ok()
        };
        if !arguments.iter().all(shows) {
            return Err(Refusal::NotShown);
        }
        for (entry, _) in arguments.iter_mut().flatten() {
            *entry = quoted(entry);
        }
        Ok(Self {
            program: native.path.to_string(),
            arguments,
        })
    }
}
