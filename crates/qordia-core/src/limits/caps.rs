//! Each limit's cap: on a size, or on a count.

use super::Limit;

impl Limit {
    /// The cap of a limit on a size, in bytes, characters or pixels, or 0 for one on a count.
    pub(super) const fn size(self) -> usize {
        match self {
            Self::ContextPayloadBytes
            | Self::ChannelContextBytes
            | Self::InspectedContextBytes
            | Self::ManifestBytes
            | Self::IconBytes
            | Self::PolicyBytes
            | Self::ProxyRefusalBytes
            | Self::ThemeAssetBytes => 1024 * 1024,
            Self::CrashFolderBytes => 256 * 1024 * 1024,
            Self::AuditFolderBytes | Self::LogFolderBytes | Self::CrashDumpBytes => {
                64 * 1024 * 1024
            }
            Self::BundleFileBytes | Self::ModuleBytes => 32 * 1024 * 1024,
            Self::DiagnosticsBytes | Self::MetricsBytes => 16 * 1024 * 1024,
            Self::AuditFileBytes | Self::LogFileBytes => 8 * 1024 * 1024,
            Self::DocumentBytes | Self::ThemeBytes | Self::StringBytes | Self::CopyBytes => {
                4 * 1024 * 1024
            }
            Self::StateBytes | Self::NotificationBytes | Self::DockIconBytes => 64 * 1024,
            Self::MessageBytes => 1024 * 1024 + 64 * 1024,
            Self::ProviderBytes => 256 * 1024,
            Self::SignatureBytes | Self::ProxyHeadBytes => 16 * 1024,
            Self::PolicyEntryBytes => 4096,
            Self::BundlePathBytes | Self::ErrorMessageChars | Self::IconSide => 1024,
            Self::IdLength | Self::DocumentKeyBytes => 256,
            Self::DeskIdLength => 100,
            Self::SettingNameLength | Self::StringNameLength | Self::GivenNameLength => 64,
            Self::AppKeyLength => 59,
            Self::ModuleIdLength => 56,
            _ => 0,
        }
    }

    /// The cap of a limit on a count, or 0 for one on a size. Each limit is in one table, and a
    /// test checks that each has a cap.
    pub(super) const fn count(self) -> usize {
        match self {
            Self::ThemeTokens | Self::TeamEntries | Self::StringEntries => 4096,
            Self::QueueDepth | Self::DocumentsPerPlace | Self::ProxyBypassEntries => 1024,
            Self::PolicyEntries | Self::ModuleFiles | Self::AuditFiles | Self::LogFiles => 1000,
            Self::ListenersPerChannel
            | Self::ListenersPerInstance
            | Self::Apps
            | Self::Windows
            | Self::PendingResults
            | Self::DocumentsPerPage
            | Self::UnsyncedDocuments
            | Self::Tunnels
            | Self::CachedRoutes
            | Self::AuditSubjects => 256,
            Self::DocumentDepth | Self::StringLocales => 120,
            Self::StateDepth | Self::ClientCertificates | Self::SendBatch => 100,
            Self::Workspaces
            | Self::AppChannels
            | Self::PrivateChannels
            | Self::Activity
            | Self::ContextTypesPerChannel
            | Self::IntentsPerApp
            | Self::PendingDeliveries
            | Self::Scopes
            | Self::ValuesPerRole
            | Self::KeysPerApp
            | Self::CachedTokens
            | Self::PendingTokens
            | Self::ResolverEntries => 64,
            Self::WindowsPerApp
            | Self::ContextTypesPerIntent
            | Self::ContextTypesPerListener
            | Self::ContributionsPerModule
            | Self::Roles
            | Self::CrashDumps
            | Self::ThemeFiles
            | Self::AliasChain => 32,
            Self::ManifestIssues | Self::StringPackages => 20,
            Self::ImagesPerApp
            | Self::Modules
            | Self::CallsPerOpeningWindow
            | Self::MessagesBehindBroadcast
            | Self::PendingSaves
            | Self::LiveStreamsPerUser
            | Self::PendingNotifications
            | Self::ProxyLookups
            | Self::TokenDepth => 16,
            Self::InterceptorsPerChain
            | Self::ProxiesPerAnswer
            | Self::AuditDestinations
            | Self::ThemeFonts => 8,
            Self::AuditRepeats => 10,
            Self::Redirects
            | Self::SystemNotifications
            | Self::ProxyRequests
            | Self::SendRetries => 5,
            Self::NotificationButtons => 4,
            Self::Retries => 3,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_is_in_one_table() {
        for limit in Limit::ALL {
            assert!((limit.size() == 0) != (limit.count() == 0), "{limit}");
        }
    }
}
