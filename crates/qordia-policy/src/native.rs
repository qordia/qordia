//! Native apps: whether desks start any, and which programs. The caller looks at the computer and the
//! program, and tells what it found: nothing here reads a file.

use qordia_manifest::check_program;

use crate::decide::Policies;
use crate::error::{Level, PolicyError, refuse};
use crate::reader::Reader;

const ENABLED: &str = "NativeAppsEnabled";
const ALLOWED: &str = "AllowedNativeApps";
const ASK: &str = "ask IT to allow it";

/// What one level sets of native apps.
#[derive(Clone, Debug)]
pub(crate) struct NativeApps {
    enabled: bool,
    /// `AllowedNativeApps`.
    allowed: Option<Vec<Program>>,
}

impl NativeApps {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        let fix = r"give a program's path, such as C:\Tools\risk.exe, a folder that ends in \, or publisher: and the name in its certificate";
        Self {
            enabled: reader.flag(ENABLED, false),
            allowed: reader.list(ALLOWED, Program::parse, fix),
        }
    }
}

/// An entry of `AllowedNativeApps`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Program {
    /// The file at this path.
    File(String),
    /// Every file in this folder, which ends in `\`, and below it.
    Folder(String),
    /// Every file that the holder of a certificate with this common name signed.
    Publisher(String),
}

impl Program {
    fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if let Some(name) = raw.strip_prefix("publisher:").map(str::trim) {
            if name.is_empty() {
                return Err(format!("`{raw}` names no publisher"));
            }
            return Ok(Self::Publisher(name.to_owned()));
        }
        let is_folder = raw.ends_with('\\');
        let file = if is_folder {
            format!("{raw}any.exe")
        } else {
            raw.to_owned()
        };
        check_program(&file).map_err(|error| format!("`{raw}` allows nothing: {error}"))?;
        Ok(if is_folder {
            Self::Folder(raw.to_owned())
        } else {
            Self::File(file)
        })
    }

    /// Whether it allows the program at `path` by where it is. Only the letters A to Z are the same in
    /// capitals and not: Windows tells some others apart that Unicode does not.
    fn holds(&self, path: &str) -> bool {
        match self {
            Self::File(file) => file.eq_ignore_ascii_case(path),
            Self::Folder(folder) => path
                .get(..folder.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(folder)),
            Self::Publisher(_) => false,
        }
    }

    /// Whether it allows what `publisher` signed.
    fn is_by(&self, publisher: Option<&str>) -> bool {
        matches!(self, Self::Publisher(name) if Some(name.as_str()) == publisher)
    }
}

/// What policy lets the native apps of one desk start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRules {
    /// Why they start nothing at all, if so.
    refused: Option<PolicyError>,
    /// The list of each level that has one.
    lists: Vec<(Level, Vec<Program>)>,
}

impl NativeRules {
    /// Whether they may start any program.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] by `NativeAppsEnabled`, or by a setting that a desk from the network
    /// needs.
    pub fn check_desk(&self) -> Result<(), PolicyError> {
        self.refused.clone().map_or(Ok(()), Err)
    }

    /// Whether they may start the program at `path`, its real path. `signer` tells the common name in the
    /// certificate of its signature, if that is valid. As that takes a while, it is asked only where it
    /// decides.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] as [`Self::check_desk`], or by `AllowedNativeApps`.
    pub fn check(
        &self,
        path: &str,
        signer: impl FnOnce() -> Option<String>,
    ) -> Result<(), PolicyError> {
        self.check_desk()?;
        let by_path = |list: &[Program]| list.iter().any(|it| it.holds(path));
        let left = self.lists.iter().filter(|(_, list)| !by_path(list));
        let left: Vec<_> = left.collect();
        let asks = left.iter().any(|(_, list)| names_publisher(list));
        let publisher = asks.then(signer).flatten();
        let by_publisher = |list: &[Program]| list.iter().any(|it| it.is_by(publisher.as_deref()));
        let Some((level, list)) = left.into_iter().find(|(_, list)| !by_publisher(list)) else {
            return Ok(());
        };
        let by_whom = match &publisher {
            _ if !names_publisher(list) => String::new(),
            Some(name) => format!(", signed by {name}"),
            None => ", which has no valid signature it could go by".to_owned(),
        };
        let problem = format!("it does not allow {path}{by_whom}");
        Err(refuse(*level, ALLOWED, problem, ASK))
    }
}

fn names_publisher(list: &[Program]) -> bool {
    list.iter().any(|it| matches!(it, Program::Publisher(_)))
}

impl Policies {
    /// What the native apps of the desk may start, which is `local` if its manifest is a file on this
    /// computer. Any other desk starts only what the computer's policy lists, and only if that policy
    /// also says which desks open, as this one then did: its manifest gives the arguments too.
    #[must_use]
    pub fn native_apps(&self, local: bool) -> NativeRules {
        let disabled = self.levels.iter().find(|s| !s.native_apps.enabled);
        let refused = disabled.map(|settings| {
            let problem = "it lets desks start no native apps".to_owned();
            refuse(settings.level, ENABLED, problem, ASK)
        });
        let lists = self.levels.iter().filter_map(|settings| {
            let list = settings.native_apps.allowed.clone()?;
            Some((settings.level, list))
        });
        NativeRules {
            refused: refused.or_else(|| self.distrust(local)),
            lists: lists.collect(),
        }
    }

    /// Why a desk that is not `local` starts nothing, if so.
    fn distrust(&self, local: bool) -> Option<PolicyError> {
        if local {
            return None;
        }
        let machine = self.levels.iter().find(|s| s.level == Level::Machine);
        let (key, problem) = if machine.is_none_or(|s| s.native_apps.allowed.is_none()) {
            (
                ALLOWED,
                "it is not set, and a desk from the network starts only the programs it lists",
            )
        } else if machine.is_some_and(|s| s.manifest_urls.is_none() && !s.require_signed) {
            (
                "AllowedManifestUrls",
                "it is not set, and a desk from the network starts programs only where policy says which desks open",
            )
        } else {
            return None;
        };
        Some(refuse(
            Level::Machine,
            key,
            problem.to_owned(),
            "ask IT to set it",
        ))
    }
}
