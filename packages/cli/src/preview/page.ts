/** The script of each frame of `qordia theme preview`, which the CLI builds for the browser. */
import { type ModeVariables, preview } from './frame';

void preview(location.search, async () => {
  const response = await fetch('/theme.json');
  return (await response.json()) as ModeVariables;
});
