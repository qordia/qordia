//! What apps ask of windows that are snapped together, from their code.

use qordia_core::{AppId, InstanceId, lock};
use qordia_manifest::App;
use qordia_permissions::Principal;
use qordia_types::windows_v1 as wire;
use qordia_windows::{Position, Side, Size, Spot, WindowError, move_together};

use super::Runtime;
use super::asked::Beside;
use crate::error::RuntimeError;
use crate::runtime::windows::Start;

impl Runtime {
    /// The app or module of the window `me` snaps that of `instance` to `side` of that of `to`.
    pub(in crate::runtime) fn snap_called(
        &self,
        me: &InstanceId,
        instance: &InstanceId,
        to: InstanceId,
        side: Side,
    ) -> Result<(), RuntimeError> {
        if to == *instance {
            let why = "a window cannot be snapped to itself";
            return Err(RuntimeError::BadCall(why.to_owned()));
        }
        self.look_at(&[instance, &to])?;
        let beside = Beside {
            to,
            side,
            size: None,
            by: Some(me.clone()),
        };
        self.snap(instance, &beside).map(drop)
    }

    /// How a window of `app` starts that `who`, from the window `me`, opens with content of `size`, at
    /// `position` or beside another as `snap_to` says.
    pub(in crate::runtime) fn start_of(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        app: &AppId,
        size: Option<wire::Size>,
        position: Option<wire::Position>,
        snap_to: Option<wire::SnapTo>,
    ) -> Result<Start, RuntimeError> {
        let position = position.map(Position::try_from).transpose()?;
        let start = Start {
            spot: position.map(Spot::Position),
            size: size.map(Size::try_from).transpose()?,
            ..Start::default()
        };
        let Some(wire::SnapTo { instance_id, side }) = snap_to else {
            return Ok(start);
        };
        if start.spot.is_some() {
            let why = "a window opens at a `position` or with `snapTo`, not both";
            return Err(RuntimeError::BadCall(why.to_owned()));
        }
        let app = self.app(app)?;
        let to = match self.app_window(who, &instance_id) {
            Err(error @ RuntimeError::Window(WindowError::UnknownInstance(_))) => {
                tracing::info!(%error, "a window opens on its own");
                return Ok(start);
            }
            to => to?,
        };
        Ok(self.start_beside(me, app, start, to, side.into()))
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
                beside: Some(beside),
                ..start
            },
            Err(error) => {
                tracing::info!(to = %beside.to, %error, "a window opens on its own");
                start
            }
        }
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
        let others: Vec<&InstanceId> = grouping.told.others(instance).collect();
        for other in &others {
            self.check_control(who, other)?;
        }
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
        let each = |instance| core::iter::once(instance).chain(arrangement.others(instance));
        let instances = instances.iter().copied();
        let all: Vec<InstanceId> = instances.flat_map(each).cloned().collect();
        drop(registry);
        self.ports.host.report_now(&all);
        Ok(())
    }
}
