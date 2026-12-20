//! What a span or a metric says of what it is about: one of a closed set of keys, each with a
//! constructor, so telemetry can name apps and instances but never the user, and holds no
//! context, token or document.

use qordia_core::{AppId, InstanceId, Limit};

/// The keys of what a heartbeat says.
pub(crate) const DESK: &str = "qordia.desk";
pub(crate) const INSTALLATION: &str = "qordia.installation";
pub(crate) const VERSION: &str = "qordia.version";
pub(crate) const WEBVIEW: &str = "qordia.webview.version";
pub(crate) const OS: &str = "os.description";
pub(crate) const UPDATE_CHANNEL: &str = "qordia.update.channel";
pub(crate) const UPDATE_RING: &str = "qordia.update.ring";

/// A key and its value. What apps, the manifest or the operating system write is cut to
/// [`Limit::IdLength`] characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    key: &'static str,
    value: String,
}

impl Attribute {
    /// The app it is of.
    #[must_use]
    pub fn app(app: &AppId) -> Self {
        Self::written("qordia.app", app.as_str())
    }

    /// The app instance it is of.
    #[must_use]
    pub fn instance(instance: &InstanceId) -> Self {
        Self::written("qordia.instance", instance.as_str())
    }

    /// The channel a context went on.
    #[must_use]
    pub fn channel(channel: &str) -> Self {
        Self::written("fdc3.channel", channel)
    }

    /// The type of a context.
    #[must_use]
    pub fn context_type(kind: &str) -> Self {
        Self::written("fdc3.context_type", kind)
    }

    /// The intent raised.
    #[must_use]
    pub fn intent(intent: &str) -> Self {
        Self::written("fdc3.intent", intent)
    }

    /// The desk it is of, by the id its manifest gives it.
    #[must_use]
    pub fn desk(desk: &str) -> Self {
        Self::written(DESK, desk)
    }

    /// The installation it is of, by its random id.
    #[must_use]
    pub fn installation(id: &str) -> Self {
        Self::written(INSTALLATION, id)
    }

    /// The version of the runtime.
    #[must_use]
    pub fn version(version: &str) -> Self {
        Self::written(VERSION, version)
    }

    /// The version of the webview the runtime runs pages in, such as WebView2's.
    #[must_use]
    pub fn webview(version: &str) -> Self {
        Self::written(WEBVIEW, version)
    }

    /// The operating system, as it names itself, such as `Windows 11 Pro 26300`.
    #[must_use]
    pub fn os(description: &str) -> Self {
        Self::written(OS, description)
    }

    /// The channel the runtime updates from: `UpdateChannel`.
    #[must_use]
    pub fn update_channel(channel: &str) -> Self {
        Self::written(UPDATE_CHANNEL, channel)
    }

    /// The ring the runtime updates in: `UpdateRing`.
    #[must_use]
    pub fn update_ring(ring: &str) -> Self {
        Self::written(UPDATE_RING, ring)
    }

    /// One of the desk's queues, or its windows.
    #[must_use]
    pub fn queue(queue: &'static str) -> Self {
        Self::written("qordia.queue", queue)
    }

    /// A group of the runtime's processes: its own, or its webviews'.
    #[must_use]
    pub fn processes(group: &'static str) -> Self {
        Self::written("qordia.processes", group)
    }

    fn written(key: &'static str, value: &str) -> Self {
        let value = Limit::IdLength.cut(value);
        Self { key, value }
    }

    /// Its key in OpenTelemetry.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Its value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_apps_write_is_cut() {
        let long = Attribute::channel(&"c".repeat(Limit::IdLength.max() + 1));
        assert_eq!(long.value().chars().count(), Limit::IdLength.max());
    }
}
