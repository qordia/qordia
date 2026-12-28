/** The copilot's page. */
import { getAgent } from '@finos/fdc3';
import { agent, app, gateway, state } from '@qordia/platform';
import { failures } from '@qordia/ui-kit';

import { startCopilot } from './copilot';

getAgent()
  .then((fdc3) => startCopilot({ fdc3, agent, app, gateway, state }))
  .catch(failures('the copilot')('start'));
