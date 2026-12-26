import { onTestFinished } from "vitest";
import { installCodeSelection } from "../../lib/diff/code-selection.js";

/** Presses the text `node` holds, as a drag that selects it starts, with the
 *  app's rule for what a selection can reach in place until the test ends. */
export function pressText(node: Node): void {
	onTestFinished(installCodeSelection(document));
	press(node.parentElement);
}

export function press(target: Element | null, init: MouseEventInit = {}): void {
	target?.dispatchEvent(
		new MouseEvent("pointerdown", { bubbles: true, button: 0, ...init }),
	);
}
