import type { Instance } from "../client.js";
import { check } from "../scenario.js";

const SELECTION_BUTTON = "TextInputClientSelectionUpdatesEnabled";

/** macOS floats its Siri button only over the active app's window, which a drive
 *  instance never is, so this reads the switch that brings the button. */
export async function floatNothingOverASelection(app: Instance): Promise<void> {
	const on = await app.feature(SELECTION_BUTTON);
	check(on === false, {
		ok: "macOS is told of no selection to float its Siri button over",
		failure:
			on === null
				? `this WebKit lists no ${SELECTION_BUTTON}, so look for the button over a selection by hand`
				: `WebKit's ${SELECTION_BUTTON} is ${on}`,
	});
}
