//! The `WindowHost` port and what flows across it.

use qordia_core::InstanceId;
use qordia_types::placed_window_v1::PlacedWindow;

use crate::arrangement::Arrangement;
use crate::edge::Strip;
use crate::geometry::{Corner, Position, Size};
use crate::look::{Frame, WindowLook};
use crate::monitor::{Area, Monitor};
use crate::placement::Placement;
use crate::snapping::Snapping;
use crate::spec::WindowSpec;
use crate::tabbing::{Out, Tabbing};
use crate::text::{DeskText, Question, StoppedText};

/// The `WindowHost` port: creates, places and closes native windows. `qordia-adapter-tauri`
/// implements it, and `fakes::FakeWindowHost` records requests for tests.
///
/// Every method only makes a request. On Windows a webview cannot be built inside an event
/// handler without deadlocking, so the host acts later and reports what happened as a
/// [`HostEvent`], which the runtime passes to [`crate::WindowRegistry::apply`].
pub trait WindowHost: Send + Sync {
    /// Requests a window for `spec`. When this returns `Ok`, the host later reports
    /// [`HostEvent::Opened`] or [`HostEvent::OpenFailed`] for `spec.instance`, or only
    /// [`HostEvent::Closed`] when it closes first.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the host cannot take the request. No event follows.
    fn open(&self, spec: WindowSpec) -> Result<(), HostError>;

    /// Requests that the window of `instance` close. The host reports
    /// [`HostEvent::Closed`] once it is gone.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the host has no such window or cannot take the request.
    fn close(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the windows of `instances` close as one, so that none that shares a frame shows by
    /// itself as the others go. One that has no window yet closes once it has.
    fn close_all(&self, instances: &[InstanceId]) {
        for instance in instances {
            let _no_window = self.close(instance);
        }
    }

    /// Requests that the window of `instance` move its top left corner to `spot`. The host
    /// reports [`HostEvent::Placed`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn move_to(&self, instance: &InstanceId, spot: Spot) -> Result<(), HostError>;

    /// Requests that the content of the window of `instance` become `size`. The host reports
    /// [`HostEvent::Placed`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn resize(&self, instance: &InstanceId, size: Size) -> Result<(), HostError>;

    /// Requests that the window of `instance`, a module's, move and its content change size as `placement`
    /// says, as one change, and that only its parts show from then on, until its size changes any other
    /// way: all of it if there are none. A host that waits holds a still picture of what stays in place until
    /// the page has drawn at its new size ([`Self::settled`]), or for a moment if it never says so.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn place(
        &self,
        instance: &InstanceId,
        placement: &Placement,
    ) -> Result<PlacedWindow, HostError> {
        self.move_to(instance, Spot::Position(placement.at))?;
        self.resize(instance, placement.size)?;
        Ok(PlacedWindow {
            cut: false,
            waits: false,
        })
    }

    /// Notes that the page of `instance` has drawn at the size that [`Self::place`] gave its window.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn settled(&self, _instance: &InstanceId) -> Result<(), HostError> {
        Ok(())
    }

    /// Requests that the window of `instance` come to the front with the keyboard. The host
    /// reports [`HostEvent::Focused`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn focus(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the window of `instance`, an app's, do what `button` of its title bar does. One that
    /// shows its page on the full screen can only be minimised, as its page has it so. The host reports
    /// [`HostEvent::Minimised`] or [`HostEvent::Placed`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn press(&self, instance: &InstanceId, button: TitleButton) -> Result<(), HostError>;

    /// Requests that the window of `instance` show, leaving the keyboard where it is where the
    /// system allows, or hide. Hiding does not close it. An app's stays hidden until this shows it, also as
    /// [`Self::show_apps`] shows the others, as its page leaves a frame and as it is made again. One that was
    /// to open as a tab shows this way too, if it is to have a frame of its own after all.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn show(&self, instance: &InstanceId, shown: bool) -> Result<(), HostError>;

    /// Requests that the window of `instance` load its page again, as when the user reloads it.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn reload(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the window of `spec.instance`, which is open, be made again as `spec`, as its
    /// webview is of no more use. It opens on the page of `spec`, or with `stopped` on one that
    /// says so and links to it. The host reports nothing of the window that goes, and
    /// [`HostEvent::Rebuilt`] once the new one is there, or [`HostEvent::Closed`] if it cannot
    /// make it.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn rebuild(&self, spec: WindowSpec, stopped: Option<StoppedText>) -> Result<(), HostError>;

    /// Requests that the user be asked `question` about the window of `instance`. The host reports
    /// [`HostEvent::Answered`] once they have answered, or have closed the window.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn ask(&self, instance: &InstanceId, question: Question) -> Result<(), HostError>;

    /// Requests that the window of `instance` be titled `title`.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn retitle(&self, instance: &InstanceId, title: &str) -> Result<(), HostError>;

    /// Requests that the window of `instance`, an app's, look as `look` says. It ends as asked last,
    /// and waits on no thread of the caller's.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn dress(&self, instance: &InstanceId, look: WindowLook) -> Result<(), HostError>;

    /// Requests that the window of `instance` keep `strip` and go there, or on `None` give its
    /// strip back. The window ends as asked last. It waits on no thread of the caller's, though
    /// on the window's own thread it may do the work at once. A later [`Self::monitors`] sees the
    /// work area the strip leaves. A host that keeps no strips changes nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn reserve(&self, instance: &InstanceId, strip: Option<Strip>) -> Result<(), HostError>;

    /// Whether windows of apps snap together on this host at all. Only then does the runtime ask it to
    /// [`Self::arrange`] and to [`Self::lay_out`] any.
    fn snaps(&self) -> bool;

    /// Has the user snap windows of apps together as `how` says from now on, or with `None`, as before the
    /// first call, not at all.
    fn snap(&self, _how: Option<Snapping>) {}

    /// Has windows share frames as `how` says from now on, or with `None`, as before the first call, not at
    /// all.
    fn set_tabs(&self, _how: Option<Tabbing>) {}

    /// Notes which windows belong together from now on. Those of a group move as one as the user drags
    /// them, come to the front together, and minimise and come back together. The host moves none for it.
    ///
    /// Those that share a frame are its tabs, and the host reports of each where that frame is. The first
    /// two get the frame where the one is that the groups know it by, and one that is left alone keeps its
    /// place. One that leaves goes to the spot in `out`, if that is about it, and else stays there too. The
    /// host reports [`HostEvent::NotTab`] of one that it cannot put in its frame.
    fn arrange(&self, _arrangement: &Arrangement, _out: Option<(&InstanceId, Out)>) {}

    /// Requests that each of `windows` go where the user is then to see it, all in one step. One that is
    /// minimised or maximised stays so, and where it is. The host reports
    /// [`HostEvent::Placed`] once they have.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the host cannot take the request.
    fn lay_out(&self, _windows: &[(InstanceId, Area)]) -> Result<(), HostError> {
        Ok(())
    }

    /// Reports where each of `windows` is at this moment, after all that it has to report from before, and
    /// returns once the runtime has taken that. It else comes a little later. The caller holds nothing that a
    /// report needs, and is not taking one itself. A host whose reports are never late does nothing.
    fn report_now(&self, _windows: &[InstanceId]) {}

    /// Whether the system keeps the windows whose [`Protection`] blocks it out of captures. Where it
    /// cannot, they open all the same, and the desk records it.
    fn blocks_capture(&self) -> bool;

    /// Whether the host keeps strips along the edges of the screen at all.
    fn keeps_edges(&self) -> bool;

    /// The monitors, with the primary one first. Empty when they are not known.
    fn monitors(&self) -> Vec<Monitor>;

    /// Shows or hides every app window, those that open from now on too, but for any that [`Self::show`] hid.
    fn show_apps(&self, shown: bool);

    /// Shows the sign-in page, with the session as it is now, or closes it.
    fn show_sign_in(&self, shown: bool);

    /// Brings the sign-in page to the front as it is, so a sign-in under way goes on, or opens it.
    fn raise_sign_in(&self);

    /// Shows the splash the desk shows while it starts, or closes it.
    fn show_splash(&self, shown: bool);

    /// Draws the title bar and border of every window of the desk, and of every window it opens
    /// from now on, as `frame`, and its backdrop behind module windows. On some systems its
    /// scheme also tells their pages which colour scheme to prefer.
    fn set_frame(&self, frame: Frame);

    /// Shows the PNG image `png` as the desk's tray icon, or its windows' icon with `None`.
    fn set_tray_icon(&self, png: Option<Vec<u8>>);

    /// Shows `text` in the desk's tray and About page.
    fn set_text(&self, text: DeskText);

    /// The address the desk's pages load the theme's file `file`, such as `assets/chime.wav`,
    /// from. `None` when the host cannot give one.
    fn theme_file_url(&self, file: &str) -> Option<String>;

    /// Ends the desk.
    fn quit(&self);
}

/// Where a window goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Where an app says.
    Position(Position),
    /// Where it was before, exactly.
    Corner(Corner),
}

/// A button of a window's title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleButton {
    /// Minimises the window.
    Minimise,
    /// Has it fill its monitor.
    Maximise,
    /// Has a window that is minimised back as it was before, and one that is maximised back at its own
    /// place.
    Restore,
}

/// Why the host could not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    /// The host has no window for the instance.
    #[error("the host has no window for instance {0}")]
    NoSuchWindow(InstanceId),
    /// The native window system failed.
    #[error("the window host failed: {0}")]
    Failed(String),
}
