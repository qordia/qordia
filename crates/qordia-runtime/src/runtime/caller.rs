//! Who makes a call.

use qordia_core::InstanceId;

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
