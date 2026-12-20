// Exterior detail in the chosen look B. Same prompt as hull.mjs; the composition text applies to ext-hero,
// the sheets override the view.
import { detail, prompt as base } from './hull.mjs';
export const concepts = detail;
export function prompt(c) {
  const p = base(c);
  return c.view ? `${p}\nVIEW (this overrides THE SAME COMPOSITION above, keep only its rules marked ALWAYS and SCALE): ${c.view}` : p;
}
