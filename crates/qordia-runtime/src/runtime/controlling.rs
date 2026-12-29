//! Calls that change windows: where they are, how large, and whether they show.

use qordia_core::{InstanceId, Limit};
use qordia_permissions::{Command, Principal, check_window};
use qordia_types::monitor_v1::Rect;
use qordia_types::windows_v1 as wire;
use qordia_windows::{Kind, Part, Placement, Size, Spot, TitleButton};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::answers::Answer;
use super::calls::{need, read};
use crate::error::RuntimeError;

/// What a call asks of a window.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    instance_id: Option<String>,
    position: Option<wire::Position>,
    size: Option<wire::Size>,
    shown: Option<bool>,
    focus: Option<bool>,
    parts: Option<Vec<Rect>>,
}

impl Runtime {
    /// The calls of `me`, a window or program of `who`, that control the window `args` names.
    pub(super) fn control(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: &Value,
    ) -> Result<(), RuntimeError> {
        let host = &self.ports.host;
        let asked: Asked = read(args)?;
        let target = self.target(me, who, asked.instance_id)?;
        let press = |button| {
            // A module's window has no title bar, and nothing that would bring it back.
            if self.module_of(&target).is_some() {
                let why = "a module shows and hides its window instead";
                return Err(RuntimeError::BadCall(why.to_owned()));
            }
            Ok(host.press(&target, button)?)
        };
        match command {
            Command::CloseWindow => host.close(&target)?,
            Command::FocusWindow => host.focus(&target)?,
            Command::MinimizeWindow => press(TitleButton::Minimise)?,
            Command::MaximizeWindow => press(TitleButton::Maximise)?,
            Command::RestoreWindow => press(TitleButton::Restore)?,
            Command::MoveWindow => {
                let position = need(asked.position, "position")?.try_into()?;
                host.move_to(&target, Spot::Position(position))?;
            }
            Command::ResizeWindow => {
                let kind = match self.module_of(&target) {
                    Some(_) => Kind::Module,
                    None => Kind::App,
                };
                let size = need(asked.size, "size")?;
                host.resize(&target, Size::of(kind, size.width, size.height)?)?;
            }
            other => {
                let why = format!("`{}` does not control a window", other.name());
                return Err(RuntimeError::BadCall(why));
            }
        }
        Ok(())
    }

    /// The calls that only the module of the window `me` makes: to show or hide it, to move and resize it
    /// at once, and, where the host waits for that, to say that its page has drawn since.
    pub(super) fn control_own(
        &self,
        me: &InstanceId,
        command: Command,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        let host = &self.ports.host;
        let asked: Asked = read(args)?;
        match command {
            Command::ShowWindow => {
                let shown = need(asked.shown, "shown")?;
                self.show_window(me, shown, asked.focus.unwrap_or(false))?;
            }
            Command::PlaceWindow => {
                self.viewer()?;
                let size = need(asked.size, "size")?;
                let parts = need(asked.parts, "parts")?;
                Limit::WindowParts.check(parts.len())?;
                let placement = Placement {
                    at: need(asked.position, "position")?.try_into()?,
                    size: Size::of(Kind::Module, size.width, size.height)?,
                    parts: parts
                        .into_iter()
                        .map(Part::try_from)
                        .collect::<Result<_, _>>()?,
                };
                return Ok(Answer::Placed(host.place(me, &placement)?));
            }
            _ => host.settled(me)?,
        }
        Ok(Answer::Passed)
    }

    /// The app instance `id` names, whose window `who` must be allowed to control, or with no
    /// `id` a module's own window, `me`. Nobody controls the windows of a locked desk, so no app
    /// can bring one back. No page learns an id before the native window exists, so the host has
    /// it even if it is yet to say so.
    fn target(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        id: Option<String>,
    ) -> Result<InstanceId, RuntimeError> {
        self.viewer()?;
        if let (Principal::Module(_), None) = (who, &id) {
            return Ok(me.clone());
        }
        let id = need(id, "instanceId")?;
        let target = InstanceId::parse(&id)?;
        check_window(who, &self.app_of(&target)?.id)?;
        Ok(target)
    }
}
