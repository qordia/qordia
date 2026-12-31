//! What apps ask of windows that are snapped together, from their code.

use qordia_core::{AppId, InstanceId, lock};
use qordia_manifest::App;
use qordia_permissions::{Principal, check_window};
use qordia_types::windows_v1 as wire;
use qordia_windows::{Corner, Position, Side, Size, Spot, WindowError, move_together};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::asked::Beside;
use crate::error::RuntimeError;
use crate::runtime::calls::read;
use crate::runtime::opening::Start;

/// How a window belongs to another as soon as it is open.
#[derive(Debug)]
pub(in crate::runtime) enum Joins {
    /// It is snapped to it, and opens there.
    Side(Beside),
    /// It opens hidden, as a tab: of the frame of this one, or of that which its layout has.
    Frame(Option<InstanceId>),
}

/// Where a call opens a window.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opens {
    route: Option<String>,
    position: Option<wire::Position>,
    size: Option<wire::Size>,
    snap_to: Option<wire::SnapTo>,
    tab_with: Option<String>,
}

/// Whether `args` say where in its app or on the screen a window opens.
pub(in crate::runtime) fn places_window(args: &Value) -> Result<bool, RuntimeError> {
    let opens: Opens = read(args)?;
    let is_placed = opens.position.is_some() || opens.size.is_some();
    let joins = opens.snap_to.is_some() || opens.tab_with.is_some();
    Ok(opens.route.is_some() || is_placed || joins)
}

impl Runtime {
    /// The app or module of the window `me` snaps that of `instance` to `side` of that of `to`.
    pub(in crate::runtime) fn snap_called(
        &self,
        me: &InstanceId,
        instance: &InstanceId,
        to: InstanceId,
        side: Side,
    ) -> Result<(), RuntimeError> {
        self.look_at(&[instance, &to])?;
        let beside = Beside {
            to,
            side,
            size: None,
            by: Some(me.clone()),
        };
        self.snap(instance, &beside).map(drop)
    }

    /// How a window of `app` starts that `who`, from the window `me`, opens where `args` says.
    pub(in crate::runtime) fn start_of(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        app: &AppId,
        args: &Value,
    ) -> Result<Start, RuntimeError> {
        let opens: Opens = read(args)?;
        if opens.route.is_some() {
            // A page of another app may do something as it loads, for the user signed in there.
            check_window(who, app)?;
        }
        let position = opens.position.map(Position::try_from).transpose()?;
        let start = Start {
            route: opens.route,
            spot: position.map(Spot::Position),
            size: opens.size.map(Size::try_from).transpose()?,
            ..Start::default()
        };
        let is_placed = start.spot.is_some();
        match (opens.snap_to, opens.tab_with) {
            (None, None) => Ok(start),
            (Some(wire::SnapTo { instance_id, side }), None) if !is_placed => {
                let app = self.app(app)?;
                let to = self.still_there(who, &instance_id)?;
                Ok(match to {
                    Some(to) => self.start_beside(me, app, start, to, side.into()),
                    None => start,
                })
            }
            (None, Some(with)) if !is_placed && start.size.is_none() => Ok(Start {
                joins: self
                    .still_there(who, &with)?
                    .map(|with| Joins::Frame(Some(with))),
                ..start
            }),
            _ => {
                let why = "a window opens at a `position`, with `snapTo` or with `tabWith`, which gives it its `size` too";
                Err(RuntimeError::BadCall(why.to_owned()))
            }
        }
    }

    /// The app instance `id` names, whose window `who` must be allowed to control, unless it has closed.
    fn still_there(
        &self,
        who: Principal<'_>,
        id: &str,
    ) -> Result<Option<InstanceId>, RuntimeError> {
        match self.app_window(who, id) {
            Err(error @ RuntimeError::Window(WindowError::UnknownInstance(_))) => {
                tracing::info!(%error, "a window opens on its own");
                Ok(None)
            }
            window => window.map(Some),
        }
    }

    /// `start` of a window of `app` that `me` opens at `edge` of that of `to`. If it cannot be snapped there
    /// now, it opens where any other would.
    fn start_beside(
        &self,
        me: &InstanceId,
        app: &App,
        start: Start,
        to: InstanceId,
        edge: Side,
    ) -> Start {
        let size = start.size.unwrap_or(app.size);
        let beside = Beside {
            to,
            side: edge,
            size: Some(size),
            by: Some(me.clone()),
        };
        let looked = self.look_at(&[&beside.to]);
        let place = looked.and_then(|()| self.place_beside(&beside, size, !app.resizable));
        match place {
            Ok((corner, size)) => Start {
                spot: Some(Spot::Corner(corner)),
                size: Some(size),
                joins: Some(Joins::Side(beside)),
                ..start
            },
            Err(error) => {
                tracing::info!(to = %beside.to, %error, "a window opens on its own");
                start
            }
        }
    }

    /// Has the window of `instance`, which has just opened, belong to the one that it was to open with.
    /// Answers where that puts it.
    pub(in crate::runtime) fn join_opened(&self, instance: &InstanceId) -> Option<(Corner, Size)> {
        let mut owned = lock(&self.owned);
        let joins = owned.get_mut(instance)?.joins.take()?;
        drop(owned);
        let onto = match joins {
            Joins::Side(beside) => return self.snap_or_stay(instance, &beside),
            Joins::Frame(onto) => onto,
        };
        if !self.tab_or_show(instance, onto.as_ref()) {
            return None;
        }
        let frame = self.registry().window(&onto?).ok()?.state;
        Some((frame.corner, frame.size))
    }

    /// `who` moves the window of `instance` to `position`, and those snapped to it along.
    pub(in crate::runtime) fn move_group(
        &self,
        who: Principal<'_>,
        instance: &InstanceId,
        position: Position,
    ) -> Result<(), RuntimeError> {
        self.look_at(&[instance])?;
        let monitors = self.monitors_now();
        let mut grouping = lock(&self.grouping);
        grouping.is_ready()?;
        for other in grouping.told.beside(instance) {
            self.check_control(who, other)?;
        }
        let instance = &grouping.told.known_as(instance).clone();
        let others: Vec<&InstanceId> = grouping.told.others(instance).collect();
        let (state, _) = self.piece(instance)?;
        let areas = others.iter().map(|other| Ok(self.piece(other)?.1.seen));
        let areas = areas.collect::<Result<Vec<_>, RuntimeError>>()?;
        let scaled = grouping.told.scaled_by(instance).clone();
        let scale = self.registry().window(&scaled)?.state.corner.dpi;
        let (places, is_rescaled) = move_together(&state, &areas, scale, position, &monitors);
        let all = [instance].into_iter().chain(others).cloned();
        let put: Vec<_> = all.zip(places).collect();
        self.ports.host.lay_out(&put)?;
        let scaled = if is_rescaled { instance } else { &scaled };
        self.registry().scale_by(scaled);
        self.rearranged(&mut grouping, instance);
        Ok(())
    }

    /// Has the host report where the windows of `instances` and of their groups are at this moment, if they
    /// can be moved now. By itself it does only a little later.
    fn look_at(&self, instances: &[&InstanceId]) -> Result<(), RuntimeError> {
        lock(&self.grouping).is_ready()?;
        let registry = self.registry();
        let arrangement = registry.arrangement();
        let groups = instances
            .iter()
            .flat_map(|instance| arrangement.group_of(instance));
        let all: Vec<InstanceId> = groups.cloned().collect();
        drop(registry);
        self.ports.host.report_now(&all);
        Ok(())
    }
}
