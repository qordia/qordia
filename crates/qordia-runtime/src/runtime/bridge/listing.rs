//! The programs on the bridge as the user is shown them: in a channel picker, and as choices for an intent.

use core::num::NonZeroU64;

use qordia_core::InstanceId;
use qordia_fdc3::Agent;
use qordia_permissions::{Command, check_command};
use qordia_types::choice_requested_v1::ChoiceProgram;
use qordia_types::programs_changed_v1::{ProgramInfo, ProgramsChanged, ProgramsChangedType};

use super::super::Runtime;
use super::super::choices::IntentChoice;
use super::{Client, Clients, Member};
use crate::events::Event;

/// Those of `clients` that the desktop agent has, in the order that they joined, which counts them for
/// the user. It has no agent's program that the user has yet to let in.
fn shown<'a>(agent: &Agent, clients: &'a Clients) -> Vec<(&'a InstanceId, &'a Client)> {
    let clients = clients.iter();
    let here = clients.filter(|(instance, client)| !client.gone && agent.is_connected(instance));
    let mut shown: Vec<_> = here.collect();
    shown.sort_unstable_by_key(|(_, client)| client.joined);
    shown
}

impl Runtime {
    /// `list_programs`: each program that is on the desk as an instance of an app, and the user channel
    /// that it is on.
    pub(in crate::runtime) fn programs(&self) -> Vec<ProgramInfo> {
        let agent = self.agent();
        let clients = self.clients();
        let shown = shown(&agent, &clients).into_iter();
        let apps = shown.filter(|(_, client)| client.member == Member::App);
        let programs = apps.filter_map(|(instance, client)| {
            Some(ProgramInfo {
                instance_id: instance.to_string(),
                app_id: client.app.to_string(),
                title: self.manifest.app(&client.app)?.title.clone(),
                channel: agent.user_channel(instance).map(str::to_owned),
            })
        });
        programs.collect()
    }

    /// The running program of each of `choices`, told apart from its app's others.
    pub(in crate::runtime) fn choice_programs(
        &self,
        choices: &[IntentChoice],
    ) -> Vec<Option<ChoiceProgram>> {
        let agent = self.agent();
        let clients = self.clients();
        let shown = shown(&agent, &clients);
        let program = |choice: &IntentChoice| {
            let instance = choice.instance.as_ref()?;
            let app = &clients.get(instance)?.app;
            let mut its_apps = shown.iter().filter(|(_, client)| client.app == *app);
            let place = its_apps.position(|(other, _)| *other == instance)?;
            Some(ChoiceProgram {
                instance_id: instance.to_string(),
                ordinal: NonZeroU64::new(u64::try_from(place).ok()?.saturating_add(1))?,
            })
        };
        choices.iter().map(program).collect()
    }

    /// Tells the windows of those who may list the programs that they changed.
    pub(in crate::runtime) fn programs_changed(&self) {
        let changed = ProgramsChanged {
            type_: ProgramsChangedType::ProgramsChanged,
        };
        let audience = self.audience(|who| check_command(who, Command::ListPrograms).is_ok());
        if !audience.is_empty() {
            self.announce(&Event::ProgramsChanged(changed), &audience);
        }
    }
}
