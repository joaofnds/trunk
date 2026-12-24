/**
 * The native dialogs, each counted as pending work until the user answers, so
 * a restart waits for the answer and for the call it leads to. The plugin loads
 * on the first dialog rather than with the window.
 */

import { flattened } from "./display-text.js";
import { trackPending } from "./invoke.js";

type Dialog = typeof import("@tauri-apps/plugin-dialog");

const plugin = (): Promise<Dialog> => import("@tauri-apps/plugin-dialog");

/** A question's confirming button names the action it takes, and the other one is
 *  Cancel, so the answer never depends on reading the question as a yes or no. */
interface Question {
	readonly title: string;
	readonly kind: "info" | "warning";
	readonly okLabel: string;
}

/** Asks the question, breaking it only between the lines given, so a file or ref
 *  name in it cannot add a line of its own. */
export const ask = (
	message: string | readonly string[],
	question: Question,
): Promise<boolean> =>
	trackPending(
		plugin().then((dialog) =>
			dialog.ask([message].flat().map(flattened).join("\n"), {
				...question,
				cancelLabel: "Cancel",
			}),
		),
	);

export const open: Dialog["open"] = (options) =>
	trackPending(plugin().then((dialog) => dialog.open(options)));
