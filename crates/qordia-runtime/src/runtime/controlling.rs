//! Calls that change windows: where they are, how large, and whether they show.

use qordia_core::{InstanceId, Limit};
use qordia_permissions::{Command, Principal, check_window};
use qordia_types::monitor_v1::Rect;
use qordia_types::windows_v1 as wire;
use qordia_windows::{Kind, Part, Placement, Position, Size, Spot, TitleButton};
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
    group: Option<bool>,
    to: Option<String>,
    side: Option<wire::WindowSide>,
    onto: Option<String>,
    index: Option<usize>,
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
        match command {
            Command::CloseWindow => host.close(&target)?,
            Command::ShowWindow => self.show_app(&target, need(asked.shown, "shown")?)?,
            Command::FocusWindow => {
                self.show_for(me, &target)?;
                self.show_tab(&target);
                host.focus(&target)?;
            }
            Command::MoveWindow => {
                self.check_frame(who, &target)?;
                let position = need(asked.position, "position")?.try_into()?;
                if asked.group == Some(true) && !self.belongs_with(&target).0.is_empty() {
                    self.move_group(who, &target, position)?;
                } else {
                    host.move_to(&target, Spot::Position(position))?;
                }
            }
            Command::ResizeWindow => {
                self.check_frame(who, &target)?;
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

    /// The calls of `me`, a window of `who`, that only a window of an app takes, the one `args` names. All but
    /// those that make it a tab, or no longer one, are about its frame.
    pub(super) fn control_app(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: &Value,
    ) -> Result<(), RuntimeError> {
        let asked: Asked = read(args)?;
        let target = self.app_window(who, &need(asked.instance_id, "instanceId")?)?;
        self.registry().check_shows(&target)?;
        if !matches!(command, Command::TabWindow | Command::UntabWindow) {
            self.check_frame(who, &target)?;
        }
        let press = |button| self.ports.host.press(&target, button);
        match command {
            Command::TabWindow => {
                let onto = self.app_window(who, &need(asked.onto, "onto")?)?;
                self.tab(&target, &onto, asked.index)?;
            }
            Command::UntabWindow => {
                let position = asked.position.map(Position::try_from).transpose()?;
                self.untab(&target, position)?;
            }
            Command::SnapWindow => {
                let to = self.app_window(who, &need(asked.to, "to")?)?;
                self.snap_called(me, &target, to, need(asked.side, "side")?.into())?;
            }
            // The drag would take it along, and join it again.
            Command::UnsnapWindow if self.is_window_held() => return Err(RuntimeError::CannotSnap),
            Command::UnsnapWindow => self.leave_asked(&target),
            Command::MinimizeWindow => press(TitleButton::Minimise)?,
            Command::MaximizeWindow => press(TitleButton::Maximise)?,
            _ => press(TitleButton::Restore)?,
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

    /// The app instance `id` names, as [`Self::app_window`] has it, or with no `id` a module's own
    /// window, `me`.
    fn target(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        id: Option<String>,
    ) -> Result<InstanceId, RuntimeError> {
        if let (Principal::Module(_), None) = (who, &id) {
            self.viewer()?;
            return Ok(me.clone());
        }
        self.app_window(who, &need(id, "instanceId")?)
    }

    /// The app instance `id` names, whose window `who` must be allowed to control. Nobody controls the
    /// windows of a locked desk, so no app can bring one back. No page learns an id before the native window
    /// exists, so the host has it even if it is yet to say so.
    pub(super) fn app_window(
        &self,
        who: Principal<'_>,
        id: &str,
    ) -> Result<InstanceId, RuntimeError> {
        self.viewer()?;
        let target = InstanceId::parse(id)?;
        if self.is_native(&target) {
            return Err(RuntimeError::NativeWindow);
        }
        self.check_control(who, &target)?;
        Ok(target)
    }

    /// Whether `who` may control the window of `instance`, an app's.
    pub(super) fn check_control(
        &self,
        who: Principal<'_>,
        instance: &InstanceId,
    ) -> Result<(), RuntimeError> {
        Ok(check_window(who, &self.app_of(instance)?.id)?)
    }
}
