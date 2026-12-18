#!/usr/bin/env node
// `npx create-qordia [folder]`, which is `qordia create`.
import { main } from '@qordia/cli/program';

await main(['create', ...process.argv.slice(2)]);
