// Copies the repository's templates into the CLI's package, which `qordia create` and `qordia add`
// write from, leaving out what building or installing them leaves behind.
import { cpSync, rmSync } from 'node:fs';

const LEFT_OUT = /[\\/](?:node_modules|target|bin|obj|dist)$/;

rmSync('templates', { recursive: true, force: true });
cpSync('../../templates', 'templates', { recursive: true, filter: (path) => !LEFT_OUT.test(path) });
