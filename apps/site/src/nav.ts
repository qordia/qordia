/** What the docs' sidebar lists, in order. */
interface Group {
  title: string;
  pages: { title: string; href: string }[];
}

const page = (title: string, href: string): { title: string; href: string } => ({ title, href });

export const SIDEBAR: Group[] = [
  {
    title: 'Start here',
    pages: [
      page('What Qordia is', '/docs/'),
      page('Build and run a desk', '/docs/start'),
      page('Micro-frontends', '/docs/micro-frontends'),
      page('Move your apps to Qordia', '/docs/moving-to-qordia'),
      page('The qordia CLI', '/docs/cli'),
      page('Build with an AI coding tool', '/docs/ai-coding-tools'),
      page('Which file to download', '/docs/downloads'),
    ],
  },
  {
    title: 'Build apps',
    pages: [
      page('The desk manifest', '/docs/manifest'),
      page('FDC3 3.0', '/docs/fdc3'),
      page('The platform SDK', '/docs/platform'),
      page('Snapped windows and tabs', '/docs/windows'),
      page('Save layouts and state', '/docs/save-state'),
      page('Node.js programs', '/docs/node'),
      page('Native apps', '/docs/native-apps'),
      page('Programs outside the desk', '/docs/bridge'),
      page('Agents', '/docs/agents'),
      page('The copilot', '/docs/copilot'),
      page('Write an agent', '/docs/write-an-agent'),
      page('Models and MCP servers', '/docs/gateway'),
      page('Claude and other MCP clients', '/docs/mcp'),
      page('Test without the runtime', '/docs/fdc3#testing-apps-without-the-runtime'),
    ],
  },
  {
    title: 'Extend the desk',
    pages: [
      page('Write a module', '/docs/modules'),
      page('Make a theme', '/docs/theming'),
      page('Accessibility', '/docs/accessibility'),
    ],
  },
  {
    title: 'Run it at work',
    pages: [
      page('Install Qordia', '/docs/deploy'),
      page('Supported platforms', '/docs/platforms'),
      page('Deploy with your tools', '/docs/deploy-tools'),
      page('Machine policy', '/docs/policy'),
      page('The network', '/docs/network'),
      page('Sign-in and tokens', '/docs/security/auth'),
      page('How releases are signed', '/docs/security/releases'),
      page('Data protection', '/docs/data-protection'),
      page('Run your own server', '/docs/run-a-server'),
      page('Storage in your database', '/docs/storage-server'),
      page('The Rust state service', '/docs/state-service'),
      page('Storage in production', '/docs/storage-operations'),
      page('Database credentials', '/docs/security/storage'),
      page('The admin service', '/docs/admin-service'),
      page('Audit and telemetry', '/docs/telemetry'),
      page('When things fail', '/docs/resilience'),
      page('Virtual desktops', '/docs/vdi'),
    ],
  },
  {
    title: 'Look things up',
    pages: [
      page('SDK reference', '/reference/'),
      page('Schemas', '/docs/schemas'),
      page('FDC3 conformance', '/docs/conformance'),
      page('Accessibility conformance', '/docs/accessibility-conformance'),
    ],
  },
  {
    title: 'Contribute',
    pages: [
      page('How to contribute', '/docs/contributing'),
      page('Engineering standards', '/docs/engineering-standards'),
      page('Decision records', '/docs/adr/'),
    ],
  },
];
