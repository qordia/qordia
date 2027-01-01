//! Hard caps on sizes and counts (Power of 10, rule 3). Every limit lives here, once.

mod caps;
mod name;

use strum::VariantArray;

/// A hard cap. Code that accepts external input checks the matching limit and returns
/// [`CoreError::LimitExceeded`](crate::error::CoreError::LimitExceeded) instead of growing without
/// bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, VariantArray)]
pub enum Limit {
    /// Largest serialized FDC3 context payload, in bytes (1 MiB).
    ContextPayloadBytes,
    /// Most context listeners registered on one channel.
    ListenersPerChannel,
    /// Most windows open at once for one app.
    WindowsPerApp,
    /// Most windows of one group that are snapped together.
    WindowsPerGroup,
    /// Most windows that share a frame as its tabs.
    TabsPerFrame,
    /// Most parts of its window that a module has show.
    WindowParts,
    /// Most modules one desk loads.
    Modules,
    /// Longest module id, in bytes: short enough for its key, prefixed with `module-`, to fit a
    /// 63-byte DNS label.
    ModuleIdLength,
    /// Most entries in each list one module contributes, such as its commands or its settings.
    ContributionsPerModule,
    /// Longest name of a module's setting, in bytes: short enough to name the user's value.
    SettingNameLength,
    /// Most interceptors that see one message, across the desk's modules.
    InterceptorsPerChain,
    /// Largest capacity of any bounded queue.
    QueueDepth,
    /// Longest typed id, in bytes.
    IdLength,
    /// Longest app key, in bytes: short enough for a prefixed 63-byte DNS label.
    AppKeyLength,
    /// Largest platform or module manifest, in bytes (1 MiB).
    ManifestBytes,
    /// Most apps in one manifest.
    Apps,
    /// Most categories of apps one manifest describes.
    Categories,
    /// Most workspaces in one manifest.
    Workspaces,
    /// Most app windows open at once, across all apps.
    Windows,
    /// Longest request path into a static app bundle, in bytes.
    BundlePathBytes,
    /// Longest route that a window of an app opens at, in bytes.
    RouteBytes,
    /// Longest title that a window takes from its page, in characters. The rest is cut off.
    PageTitleChars,
    /// Most problems one report on a platform or module manifest lists.
    ManifestIssues,
    /// Most redirects one fetch follows.
    Redirects,
    /// Longest desk id (`platform.id`, plus the origin of a manifest from the network).
    DeskIdLength,
    /// Largest file a static app bundle serves, in bytes (32 MiB).
    BundleFileBytes,
    /// Largest desk icon, in bytes (1 MiB).
    IconBytes,
    /// Largest icon of a dock item or a category, in bytes.
    DockIconBytes,
    /// Longest error message that crosses a boundary, in characters.
    ErrorMessageChars,
    /// Largest FDC3 message from an app, in bytes: a full context plus room for the envelope.
    MessageBytes,
    /// Most listeners (context, intent and event) one app instance registers.
    ListenersPerInstance,
    /// Most icons, and most screenshots, one app lists.
    ImagesPerApp,
    /// Most app channels on the desk. App channels last as long as the desk.
    AppChannels,
    /// Most private channels open at once, across the desk.
    PrivateChannels,
    /// Most context types one channel keeps (its latest context of each).
    ContextTypesPerChannel,
    /// Most bytes of context one channel keeps (its latest context of each type), so one
    /// full-size context always fits.
    ChannelContextBytes,
    /// Most intents one app handles.
    IntentsPerApp,
    /// Most context types one app accepts for one intent it handles.
    ContextTypesPerIntent,
    /// Most context types one listener lists.
    ContextTypesPerListener,
    /// Most answers the agent owes at once while an app starts or begins to listen, such as
    /// for `open`.
    PendingDeliveries,
    /// Most intent results the agent waits on at once, for apps that raised intents.
    PendingResults,
    /// Most calls that wait at once for the same window to open.
    CallsPerOpeningWindow,
    /// Most messages from one app instance that wait behind its broadcast while the desk's
    /// interceptors look at it.
    MessagesBehindBroadcast,
    /// Most workspaces being saved at once, most that wait to be published, and most pages that wait
    /// for the user to be signed out.
    PendingSaves,
    /// Most scopes one app, or the desk, lists.
    Scopes,
    /// Largest answer from a sign-in provider, in bytes (256 KiB).
    ProviderBytes,
    /// Most roles a desk grants.
    Roles,
    /// Most values of the provider's claim that grant one role.
    ValuesPerRole,
    /// Most access tokens kept for reuse, each for its own set of scopes.
    CachedTokens,
    /// Most calls that wait at once for an access token.
    PendingTokens,
    /// Longest key of a saved document, in bytes.
    DocumentKeyBytes,
    /// Largest saved document, in bytes (4 MiB), such as a workspace.
    DocumentBytes,
    /// Largest value an app keeps, under a state key or for one window, in bytes (64 KiB).
    StateBytes,
    /// Most levels of arrays and objects in such a value.
    StateDepth,
    /// Most state keys an app has of its own for one user.
    KeysPerApp,
    /// Most levels of arrays and objects in what a document holds, such as the values of apps in a
    /// workspace. JSON parsers stop at 127.
    DocumentDepth,
    /// Most documents of one kind a user keeps.
    DocumentsPerPlace,
    /// Most documents in one answer of a document store.
    DocumentsPerPage,
    /// Most documents of one kind that wait to reach the state service.
    UnsyncedDocuments,
    /// Most streams of changes that one user has open on a state service.
    LiveStreamsPerUser,
    /// Largest notification an app or module creates, its context included, in bytes (64 KiB).
    NotificationBytes,
    /// Largest copy the desk keeps for its windows, in bytes (4 MiB).
    CopyBytes,
    /// Most buttons one notification asks for.
    NotificationButtons,
    /// Most notifications that wait for the notification center's page to listen.
    PendingNotifications,
    /// Most notifications the operating system shows in ten seconds.
    SystemNotifications,
    /// Most bytes of contexts in one snapshot of a desk started with `--dev` (1 MiB). Contexts
    /// past it are left out.
    InspectedContextBytes,
    /// Most entries of what happened lately that a desk started with `--dev` keeps.
    Activity,
    /// Most entries in one list of policy, such as `AllowedManifestUrls`.
    PolicyEntries,
    /// Largest entry in a list of policy, in bytes.
    PolicyEntryBytes,
    /// Largest signature of a desk's manifest (`qordia.json.jws`), in bytes: room for a header
    /// whose place is as long as an entry of policy, even escaped.
    SignatureBytes,
    /// Largest file of policy, JSON or a property list, in bytes (1 MiB).
    PolicyBytes,
    /// Largest module pinned by its integrity, in bytes: its `.tgz`, and what that unpacks to,
    /// the headers of its files included (32 MiB).
    ModuleBytes,
    /// Most files and folders in a module's `.tgz`.
    ModuleFiles,
    /// Largest statement of a release of the runtime, which lists its files, in bytes (4 MiB).
    RuntimeStatementBytes,
    /// Most files of the runtime for one platform, and most files and folders in its package's
    /// `.tgz`.
    RuntimeFiles,
    /// Largest runtime for one platform, in bytes: its files together, its package's `.tgz`, and
    /// what that unpacks to (512 MiB).
    RuntimeBytes,
    /// Most versions of the runtime a release withdraws, and a computer keeps.
    RuntimeVersions,
    /// Largest file that names the newest version of the runtime on a channel, in bytes.
    RuntimeChannelBytes,
    /// Most entries read of one folder of the runtimes a computer keeps, or of the facts recorded
    /// of them. A folder that holds more is not read.
    RuntimeStoreEntries,
    /// Most certificates from the user's store weighed when a server asks for a client
    /// certificate.
    ClientCertificates,
    /// Most connections through the desk's tunnel at once: well above what its clients keep open.
    Tunnels,
    /// Largest head of a request to the tunnel, or of a proxy's answer, in bytes.
    ProxyHeadBytes,
    /// Largest body of a proxy's refusal, which the tunnel reads past, in bytes.
    ProxyRefusalBytes,
    /// Most proxies tried in turn for one connection.
    ProxiesPerAnswer,
    /// Most requests sent to one proxy to open one tunnel: one, two to sign in with Negotiate,
    /// and two with NTLM when the proxy refuses that.
    ProxyRequests,
    /// Most entries of Windows' proxy bypass list weighed.
    ProxyBypassEntries,
    /// Most servers whose proxies the desk keeps, as Windows named them.
    CachedRoutes,
    /// Most connections waiting at once for Windows to name a server's proxies. Past them, a
    /// connection takes the fixed proxies.
    ProxyLookups,
    /// Most audit records of one type about one app or module in a minute. Past them, one record
    /// at the end of the minute counts the rest.
    AuditRepeats,
    /// Most apps and modules whose audit records are being counted at once. Past them, records
    /// about others are not held back.
    AuditSubjects,
    /// Largest audit file. Past it, a run's records go on in a new file.
    AuditFileBytes,
    /// Largest the audit folder grows. Past it, the oldest files go.
    AuditFolderBytes,
    /// Most files the audit folder holds. Past them, the oldest go.
    AuditFiles,
    /// Largest log file. Past it, a run's log goes on in a new file.
    LogFileBytes,
    /// Largest the logs folder grows. Past it, the oldest files go.
    LogFolderBytes,
    /// Most files the logs folder holds. Past them, the oldest go.
    LogFiles,
    /// Most bytes of log files, and of audit files, that diagnostics take: the last of the
    /// latest runs.
    DiagnosticsBytes,
    /// Most places beside the audit file that audit records go to. Past them, policy's others
    /// are left out.
    AuditDestinations,
    /// Most audit records, or spans, sent to a place in one request or write.
    SendBatch,
    /// Largest OTLP request of metrics the admin service takes, in bytes (16 MiB): a collector's
    /// batch of those of many desks.
    MetricsBytes,
    /// Most times a batch of audit records, or spans, is sent again. Past them, it is dropped.
    SendRetries,
    /// Most crash dumps the runtime keeps. Past them, the oldest go.
    CrashDumps,
    /// Largest the runtime's crash dumps grow, in bytes. Past it, the oldest go.
    CrashFolderBytes,
    /// Largest crash dump sent, in bytes (64 MiB). A larger one is kept, and never sent.
    CrashDumpBytes,
    /// Most JSON files read for a theme: its manifest, resolver and token files.
    ThemeFiles,
    /// Most bytes of JSON read for a theme, in all (4 MiB).
    ThemeBytes,
    /// Most tokens in a theme, its layers merged and its groups extended.
    ThemeTokens,
    /// Deepest a token sits in nested groups.
    TokenDepth,
    /// Longest chain of aliases followed to a token's value.
    AliasChain,
    /// Most sets and modifiers a theme's resolver merges, and sources of one set or context.
    ResolverEntries,
    /// Most font files a theme gives.
    ThemeFonts,
    /// Largest image, font or sound of a theme (1 MiB).
    ThemeAssetBytes,
    /// Widest or tallest icon the desk decodes for its windows or its tray, in pixels.
    IconSide,
    /// Most entries in each list of a team's defaults, such as its settings.
    TeamEntries,
    /// Most string packages a desk loads.
    StringPackages,
    /// Most locales a string package or a theme gives strings for.
    StringLocales,
    /// Most strings of one locale in a string package or a theme.
    StringEntries,
    /// Most bytes of strings read for a string package or a theme, in all (4 MiB).
    StringBytes,
    /// Longest name of a string, in bytes, such as `apps` in `qordia.dock.apps`, and longest value
    /// a string labels, such as `left` in `qordia.dock.position=left`.
    StringNameLength,
    /// Longest name a desk gives a role or a session, in bytes: short enough for a role's place in
    /// a state service to be no longer than a user's.
    GivenNameLength,
    /// Most tries in ten minutes to start again what failed, such as a page.
    Retries,
    /// Most programs on the desk's local bridge at once, those still joining included.
    BridgeClients,
    /// Most instances the desktop agent holds at once, connected or launched: room for every app
    /// window, module page and bridge client.
    Instances,
    /// Longest name of a tool that agents use, in bytes: the most that the APIs of model providers take.
    ToolNameLength,
    /// Longest description of an intent for the agents that use it, in characters.
    ToolDescriptionChars,
    /// Most models and MCP servers outside the desk that one manifest lists.
    AgentEndpoints,
    /// Most tools of one MCP server that a manifest lists.
    EndpointTools,
    /// Longest name of a tool of an MCP server, in bytes: the most that MCP has.
    EndpointToolNameLength,
    /// Longest key of a model or an MCP server that the user keeps, in bytes: Windows keeps 2,560.
    EndpointKeyLength,
    /// Longest name of a model that a manifest or a record has, in bytes.
    ModelNameLength,
    /// Most calls of tools one agent makes in a minute, refused ones included.
    AgentCallsPerMinute,
    /// Most requests that one agent makes of models and MCP servers in a minute, refused ones included.
    GatewayRequestsPerMinute,
    /// Largest body of a request to a model. Some carry pictures and documents.
    ModelRequestBytes,
    /// Largest body of a request to an MCP server.
    McpRequestBytes,
    /// Largest part of a request's body or of a reply that one call carries through the gateway.
    GatewayPartBytes,
    /// Largest reply that one request through the gateway brings.
    GatewayReplyBytes,
    /// Most bytes of requests that wait on a desk to be sent through the gateway.
    GatewayHeldBytes,
    /// Most requests that one agent has under way through the gateway, and most bodies it has begun.
    GatewayStreamsPerAgent,
    /// Most requests that a desk has under way through the gateway.
    GatewayStreams,
    /// Most intents one agent has raised that wait for their result.
    AgentIntentsWaiting,
    /// Most messages and calls that an agent's program sends before the user lets it in.
    SentAtDoor,
    /// Most approvals of what agents do that wait for the user at once.
    PendingApprovals,
    /// Most things the user allows agents until they sign out.
    StandingGrants,
    /// Most fields of a context that an approval shows.
    ApprovalFields,
    /// Longest text of an agent's that an approval shows, in characters.
    ApprovalTextChars,
    /// Most of an agent's latest actions that the tray shows.
    AgentActionsShown,
    /// Most native apps that one desk runs at a time.
    NativeApps,
    /// Most arguments that a native app starts with.
    NativeArguments,
    /// Longest line of a native app's arguments, in bytes.
    NativeArgumentsBytes,
    /// Longest path of a native app's program, in bytes.
    NativePathBytes,
    /// Most types of context that a native app starts with as arguments.
    NativeContexts,
    /// Longest value of a context in a native app's arguments, in bytes.
    NativeValueBytes,
}

impl Limit {
    /// Every limit, so tests can hit each one.
    pub const ALL: &[Self] = Self::VARIANTS;
}
