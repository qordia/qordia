//! Calls from pages: one decoder and one set of rules, whichever adapter carries the call.

use qordia_agents::Act;
use qordia_auth::{AppScopes, check_scopes};
use qordia_core::{AppId, InstanceId};
use qordia_manifest::App;
use qordia_permissions::{Command, Denied, Principal, check_command, check_sign_in, check_window};
use qordia_types::fdc3::AppIntent;
use qordia_types::reserved_edge_v1::ReservedEdge;
use qordia_types::windows_v1 as wire;
use qordia_windows::{Kind, Position, Size, Spot, WindowError};
use qordia_workspace::Key;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::Runtime;
use super::answers::{Answer, Reply};
use super::publishing::TeamChange;
use super::windows::Start;
use crate::error::{RuntimeError, to_platform_error};

/// The page that makes a call. The adapter knows which window it is in; nothing in the call says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Caller {
    /// The page of an app instance.
    App(InstanceId),
    /// The page of a module.
    Module(InstanceId),
    /// The runtime's own sign-in page, which only signs the user in or out.
    SignIn,
    /// A program on the desk's local bridge, as an instance of its app of `type` `other`.
    Bridge(InstanceId),
}

impl Caller {
    /// The instance that calls: none for the sign-in page.
    pub(super) const fn instance(&self) -> Option<&InstanceId> {
        match self {
            Self::App(me) | Self::Module(me) | Self::Bridge(me) => Some(me),
            Self::SignIn => None,
        }
    }
}

/// The arguments of every call, except what apps keep. Each command needs some of them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Args {
    app_id: Option<String>,
    instance_id: Option<String>,
    channel_id: Option<String>,
    position: Option<wire::Position>,
    size: Option<wire::Size>,
    message: Option<String>,
    scopes: Option<Vec<String>>,
    name: Option<Key>,
    role: Option<String>,
    shown: Option<bool>,
    focus: Option<bool>,
    reserved: Option<ReservedEdge>,
    app_intents: Option<Vec<AppIntent>>,
    context: Option<Map<String, Value>>,
    listening: Option<bool>,
    command: Option<String>,
    id: Option<u64>,
    interceptor: Option<String>,
    block: Option<String>,
}

/// Reads what a call has in `args`.
pub(super) fn read<'a, T: Deserialize<'a>>(args: &'a Value) -> Result<T, RuntimeError> {
    T::deserialize(args).map_err(|error| RuntimeError::BadCall(error.to_string()))
}

/// What is left of a call once it has run.
enum Next {
    Answer(Answer),
    /// Answer with this instance's window, once it is open.
    Describe(InstanceId),
    /// Answer with an access token, once the provider gives one.
    Token(AppScopes),
    /// Answer once the user has signed in.
    SignIn,
    /// Answer once the user is signed out.
    SignOut,
    /// Answer once the desk is saved as this workspace.
    Save(Key),
    /// Answer once the state service has made this change.
    Publish(TeamChange),
    /// Answer once the user has picked from these options for a raise by this instance, with
    /// this context.
    Choose(InstanceId, Vec<AppIntent>, Map<String, Value>),
}

impl Runtime {
    /// Runs `command` with `args` for `caller`, and gives `reply` the answer: at once, or when
    /// the window it describes has opened.
    pub fn call(&self, caller: &Caller, command: Command, args: &Value, reply: Reply) {
        let reply = self.traced_reply(caller, command, reply);
        let Some(reply) = self.judged(caller, command, args, reply) else {
            return;
        };
        let next = self.run(caller, command, args);
        self.follow(caller.instance(), command, next, reply);
    }

    /// Runs `command` with `args` for the agent `app`, whichever program its instance `me` is, and
    /// marks the app window that this changes.
    pub(super) fn run_for_agent(
        &self,
        me: &InstanceId,
        app: &App,
        command: Command,
        args: &Value,
        reply: Reply,
    ) {
        let next = self.run_by(me, app.into(), command, args);
        if next.is_ok()
            && let Some(Act::Arrange { window, .. }) = Act::of_command(command, args)
            && let Ok(window) = InstanceId::parse(&window)
        {
            self.mark_window(&window, &app.id);
        }
        self.follow(Some(me), command, next, reply);
    }

    /// Gives `reply` what comes of `command` of `caller`, which has run: at once, or once `next` is
    /// done.
    fn follow(
        &self,
        caller: Option<&InstanceId>,
        command: Command,
        next: Result<Next, RuntimeError>,
        reply: Reply,
    ) {
        match next {
            Ok(Next::Answer(answer)) => reply(Ok(answer)),
            Ok(Next::Describe(instance)) => self.describe(instance, reply),
            Ok(Next::Token(scopes)) => {
                self.get_token(scopes, reply);
            }
            Ok(Next::SignIn) => self.sign_in(reply),
            Ok(Next::SignOut) => self.sign_out_for(reply),
            Ok(Next::Save(name)) => self.save_workspace(name, reply),
            Ok(Next::Publish(change)) => self.change_team(change, reply),
            Ok(Next::Choose(me, options, context)) => self.choose(&me, &options, context, reply),
            Err(error) => {
                self.audit_refusal(caller, command, &error);
                reply(Err(to_platform_error(&error)));
            }
        }
    }

    fn run(&self, caller: &Caller, command: Command, args: &Value) -> Result<Next, RuntimeError> {
        let (me, who) = match caller {
            Caller::App(me) => (me, self.app_of(me)?.into()),
            Caller::Module(me) => {
                let loaded = self.module_of(me);
                let loaded = loaded.ok_or_else(|| WindowError::UnknownInstance(me.clone()))?;
                (me, Principal::Module(loaded))
            }
            Caller::Bridge(me) => (me, self.bridge_caller(me, command)?),
            Caller::SignIn => return self.run_session(command),
        };
        self.run_by(me, who, command, args)
    }

    /// Runs `command` for `me`, an instance of `who`.
    fn run_by(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: &Value,
    ) -> Result<Next, RuntimeError> {
        check_command(who, command)?;
        self.check_role(who, command)?;
        let all = args;
        let args: Args = read(all)?;
        match command {
            Command::ListApps => {
                // Those it can launch: not one that runs outside the desk.
                let apps = self.apps().filter(|app| app.source.has_windows());
                let apps = apps.map(qordia_fdc3::app_metadata);
                Ok(Next::Answer(Answer::Apps(apps.collect())))
            }
            Command::LaunchApp => {
                let app = AppId::parse(&need(args.app_id, "appId")?)?;
                let position = args.position.map(Position::try_from).transpose()?;
                let start = Start {
                    spot: position.map(Spot::Position),
                    size: args.size.map(Size::try_from).transpose()?,
                    by: self.agent_of(me),
                    ..Start::default()
                };
                Ok(Next::Describe(self.launch(&app, start)?))
            }
            Command::GetSession | Command::SignIn | Command::CancelSignIn | Command::SignOut => {
                self.run_session(command)
            }
            Command::ListSettings
            | Command::SetAnySetting
            | Command::ListShortcuts
            | Command::SetShortcut => self.run_desk_settings(command, all).map(Next::Answer),
            Command::KeepCopy => {
                self.keep_copy(me, who, all)?;
                Ok(Next::Answer(Answer::Passed))
            }
            Command::KeptCopy => Ok(Next::Answer(Answer::Copy(self.kept_copy(me, who)?))),
            Command::InspectDesk => {
                let desk = Box::new(self.inspect_desk()?);
                Ok(Next::Answer(Answer::Desk(desk)))
            }
            Command::Fdc3ChooseIntent => {
                let options = need(args.app_intents, "appIntents")?;
                let context = args.context.unwrap_or_default();
                Ok(Next::Choose(me.clone(), options, context))
            }
            Command::SaveWorkspace => Ok(Next::Save(need(args.name, "name")?)),
            Command::WatchEvents => self.bridge_watch(me).map(Next::Answer),
            Command::PublishWorkspace | Command::UnpublishWorkspace => {
                let change = self.team_change(command, args.name, args.role)?;
                Ok(Next::Publish(change))
            }
            command => self.run_as(me, who, command, args, all),
        }
    }

    /// The calls about the user's session, and for the runtime's own strings, the only ones the
    /// runtime's sign-in page may make. A module's page, in the `sign-in` slot or not, makes the
    /// session calls its permissions allow.
    fn run_session(&self, command: Command) -> Result<Next, RuntimeError> {
        check_sign_in(command)?;
        match command {
            Command::GetSession => Ok(Next::Answer(Answer::Session(self.session_if_any()))),
            Command::GetStrings => Ok(Next::Answer(Answer::Strings(Box::new(self.own_strings())))),
            Command::SignIn => Ok(Next::SignIn),
            Command::CancelSignIn => {
                self.cancel_sign_in();
                Ok(Next::Answer(Answer::Passed))
            }
            Command::SignOut => Ok(Next::SignOut),
            command => Err(Denied::NotForSignIn(command).into()),
        }
    }

    /// The calls that only the page of an app or a module makes.
    fn run_as(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: Args,
        all: &Value,
    ) -> Result<Next, RuntimeError> {
        match (command, who) {
            (Command::GetToken, Principal::App(app)) => {
                let scopes = need(args.scopes, "scopes")?;
                Ok(Next::Token(check_scopes(app, &scopes)?))
            }
            (Command::GetUser, Principal::App(app)) => {
                Ok(Next::Answer(Answer::User(self.broker()?.user(app)?)))
            }
            (Command::GetManifest, Principal::App(app)) => {
                Ok(Next::Answer(Answer::Manifest(Box::new(app.record.clone()))))
            }
            (Command::CurrentWindow, Principal::App(_)) => Ok(Next::Describe(me.clone())),
            (Command::CurrentModule, _) => {
                Ok(Next::Answer(Answer::Module(self.current_module(me, who))))
            }
            (Command::GetStrings, _) => Ok(Next::Answer(self.strings_for(who))),
            // A module's window hides rather than closes, so its module goes on.
            (Command::CloseWindow, Principal::Module(_)) if args.instance_id.is_none() => {
                self.show_window(me, false, false)?;
                Ok(Next::Answer(Answer::Passed))
            }
            (Command::ShowWindow, Principal::Module(_)) => {
                let (shown, focus) = (need(args.shown, "shown")?, args.focus.unwrap_or(false));
                self.show_window(me, shown, focus)?;
                Ok(Next::Answer(Answer::Passed))
            }
            (Command::ListenChoices | Command::AnswerChoice, Principal::Module(_)) => {
                self.run_choices(me, command, all)?;
                Ok(Next::Answer(Answer::Passed))
            }
            (
                Command::CreateNotification | Command::ListenNotifications | Command::ShowOnSystem,
                _,
            ) => self
                .run_notifications(me, who, command, all)
                .map(Next::Answer),
            (
                Command::ListCommands
                | Command::ListenCommand
                | Command::RunCommand
                | Command::ListDockItems,
                _,
            ) => self
                .run_commands(me, who, command, args.command, args.listening)
                .map(Next::Answer),
            (Command::GetSetting | Command::SetSetting, Principal::Module(loaded)) => {
                self.run_settings(loaded, command, all).map(Next::Answer)
            }
            (Command::ListenInterceptor, Principal::Module(loaded)) => {
                let (id, listening) = (need(args.interceptor, "interceptor")?, args.listening);
                self.listen_interceptor(me, loaded, id, need(listening, "listening")?)?;
                Ok(Next::Answer(Answer::Passed))
            }
            (Command::AnswerInterceptor, Principal::Module(_)) => {
                self.answer_interceptor(me, need(args.id, "id")?, args.block);
                Ok(Next::Answer(Answer::Passed))
            }
            _ => self.run_for(me, who, command, args, all).map(Next::Answer),
        }
    }

    /// The calls of `me`, a window of `who`, about app windows, FDC3, workspaces and what apps
    /// keep.
    fn run_for(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        command: Command,
        args: Args,
        all: &Value,
    ) -> Result<Answer, RuntimeError> {
        let host = &self.ports.host;
        match command {
            Command::ListWindows => return Ok(Answer::Windows(self.windows_for(who)?)),
            Command::ListMonitors => return Ok(Answer::Monitors(self.monitors_seen_by(me))),
            Command::GetTheme => return Ok(Answer::Theme(Box::new(self.get_theme()?))),
            Command::SetThemeMode => self.set_theme_mode(all)?,
            Command::ReserveEdge => {
                return Ok(Answer::Whether(self.reserve_edge(me, args.reserved)?));
            }
            Command::Fdc3Post => self.fdc3_post(me, &need(args.message, "message")?)?,
            Command::CloseWindow if args.instance_id.is_none() => host.close(me)?,
            Command::CloseWindow => host.close(&self.target(me, who, args.instance_id)?)?,
            Command::FocusWindow => host.focus(&self.target(me, who, args.instance_id)?)?,
            Command::JoinChannel => {
                let target = InstanceId::parse(&need(args.instance_id, "instanceId")?)?;
                self.join_channel(&target, args.channel_id.as_deref())?;
            }
            Command::MoveWindow => {
                let position = need(args.position, "position")?.try_into()?;
                host.move_to(
                    &self.target(me, who, args.instance_id)?,
                    Spot::Position(position),
                )?;
            }
            Command::ResizeWindow => {
                let target = self.target(me, who, args.instance_id)?;
                let kind = match self.module_of(&target) {
                    Some(_) => Kind::Module,
                    None => Kind::App,
                };
                let size = need(args.size, "size")?;
                host.resize(&target, Size::of(kind, size.width, size.height)?)?;
            }
            other => {
                return match who {
                    Principal::App(app) => self.run_kept(me, app, other, args.name, all),
                    Principal::Module(_) => self.run_workspaces(me, other, args.name),
                };
            }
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

pub(super) fn need<T>(value: Option<T>, field: &str) -> Result<T, RuntimeError> {
    value.ok_or_else(|| RuntimeError::BadCall(format!("missing field `{field}`")))
}
