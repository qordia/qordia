//! Each limit's cap, on a size or on a count, and checks against it.

use super::Limit;
use crate::error::CoreError;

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
            | Self::ThemeAssetBytes
            | Self::McpRequestBytes => 1024 * 1024,
            Self::RuntimeBytes => 512 * 1024 * 1024,
            Self::CrashFolderBytes => 256 * 1024 * 1024,
            Self::AuditFolderBytes
            | Self::LogFolderBytes
            | Self::CrashDumpBytes
            | Self::GatewayReplyBytes
            | Self::GatewayHeldBytes => 64 * 1024 * 1024,
            Self::BundleFileBytes | Self::ModuleBytes | Self::ModelRequestBytes => 32 * 1024 * 1024,
            Self::DiagnosticsBytes | Self::MetricsBytes => 16 * 1024 * 1024,
            Self::AuditFileBytes | Self::LogFileBytes => 8 * 1024 * 1024,
            Self::DocumentBytes
            | Self::ThemeBytes
            | Self::StringBytes
            | Self::CopyBytes
            | Self::RuntimeStatementBytes => 4 * 1024 * 1024,
            Self::StateBytes | Self::NotificationBytes | Self::DockIconBytes => 64 * 1024,
            Self::MessageBytes => 1024 * 1024 + 64 * 1024,
            Self::GatewayPartBytes => 512 * 1024,
            Self::ProviderBytes => 256 * 1024,
            Self::SignatureBytes | Self::ProxyHeadBytes => 16 * 1024,
            Self::PolicyEntryBytes | Self::RuntimeChannelBytes | Self::NativeArgumentsBytes => 4096,
            Self::EndpointKeyLength | Self::RouteBytes => 2048,
            Self::BundlePathBytes
            | Self::ErrorMessageChars
            | Self::IconSide
            | Self::NativePathBytes
            | Self::NativeValueBytes
            | Self::ToolDescriptionChars => 1024,
            Self::IdLength | Self::DocumentKeyBytes => 256,
            Self::EndpointToolNameLength | Self::ModelNameLength | Self::PageTitleChars => 128,
            Self::ApprovalTextChars => 120,
            Self::DeskIdLength => 100,
            Self::SettingNameLength
            | Self::StringNameLength
            | Self::GivenNameLength
            | Self::ToolNameLength => 64,
            Self::AppKeyLength => 59,
            Self::ModuleIdLength => 56,
            _ => 0,
        }
    }

    /// The cap of a limit on a count, or 0 for one on a size. Each limit is in one table, and a
    /// test checks that each has a cap.
    pub(super) const fn count(self) -> usize {
        match self {
            Self::ThemeTokens | Self::TeamEntries | Self::StringEntries | Self::RuntimeFiles => {
                4096
            }
            Self::QueueDepth
            | Self::DocumentsPerPlace
            | Self::ProxyBypassEntries
            | Self::RuntimeStoreEntries => 1024,
            Self::PolicyEntries | Self::ModuleFiles | Self::AuditFiles | Self::LogFiles => 1000,
            Self::Instances => 256 + 16 + 64,
            Self::ListenersPerChannel
            | Self::ListenersPerInstance
            | Self::Apps
            | Self::Windows
            | Self::PendingResults
            | Self::DocumentsPerPage
            | Self::UnsyncedDocuments
            | Self::Tunnels
            | Self::CachedRoutes
            | Self::RuntimeVersions
            | Self::AuditSubjects
            | Self::EndpointTools
            | Self::StandingGrants => 256,
            Self::DocumentDepth | Self::StringLocales | Self::GatewayRequestsPerMinute => 120,
            Self::StateDepth | Self::ClientCertificates | Self::SendBatch => 100,
            Self::Categories
            | Self::Workspaces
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
            | Self::ResolverEntries
            | Self::SentAtDoor
            | Self::BridgeClients
            | Self::NativeArguments
            | Self::NativeContexts => 64,
            Self::AgentCallsPerMinute => 60,
            _ => self.small_count(),
        }
    }

    /// The cap of a limit on a count of 32 or fewer, or 0 for any other limit.
    const fn small_count(self) -> usize {
        match self {
            Self::WindowsPerApp
            | Self::WindowsPerGroup
            | Self::TabsPerFrame
            | Self::ContextTypesPerIntent
            | Self::ContextTypesPerListener
            | Self::ContributionsPerModule
            | Self::Roles
            | Self::CrashDumps
            | Self::ThemeFiles
            | Self::AgentEndpoints
            | Self::GatewayStreams
            | Self::NativeApps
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
            | Self::ThemeFonts
            | Self::AgentIntentsWaiting
            | Self::GatewayStreamsPerAgent
            | Self::PendingApprovals => 8,
            Self::ApprovalFields => 6,
            Self::AuditRepeats => 10,
            Self::Redirects
            | Self::SystemNotifications
            | Self::ProxyRequests
            | Self::SendRetries => 5,
            Self::NotificationButtons | Self::WindowParts => 4,
            Self::Retries | Self::AgentActionsShown => 3,
            _ => 0,
        }
    }
}

impl Limit {
    /// The largest allowed value.
    #[must_use]
    pub const fn max(self) -> usize {
        match self.size() {
            0 => self.count(),
            size => size,
        }
    }

    /// `text` cut to the cap, in characters.
    #[must_use]
    pub fn cut(self, text: &str) -> String {
        text.chars().take(self.max()).collect()
    }

    /// Checks `actual` against the cap. Reaching the cap exactly is allowed.
    ///
    /// # Errors
    ///
    /// [`CoreError::LimitExceeded`] when `actual` is above [`Limit::max`].
    pub const fn check(self, actual: usize) -> Result<(), CoreError> {
        let max = self.max();
        if actual > max {
            return Err(CoreError::LimitExceeded {
                limit: self,
                max,
                actual,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_has_room_for_every_window_module_and_bridge_client() {
        let all = Limit::Windows.max() + Limit::Modules.max() + Limit::BridgeClients.max();
        assert_eq!(Limit::Instances.max(), all);
    }

    #[test]
    fn each_limit_is_in_one_table() {
        for &limit in Limit::ALL {
            assert!((limit.size() == 0) != (limit.count() == 0), "{limit}");
        }
    }
}
