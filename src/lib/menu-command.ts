import { onAppEvent } from "./app-event.js";
import { reportErrorToast } from "./error-report.js";
import { keyInDialog } from "./keyboard.js";
import { isUpdateFrozen } from "./updates/updates-lifecycle.js";

/**
 * Runs `run` each time the window hears `event`, unless an update holds the
 * window or a dialog has the keys. `name` is the command as the user knows it.
 *
 * Call during component initialisation: the command ends with the component.
 */
export function onMenuCommand(event: string, name: string, run: () => void) {
	onAppEvent(
		event,
		() => {
			if (!isUpdateFrozen() && !keyInDialog()) run();
		},
		(error) =>
			reportErrorToast(error, `Could not register the ${name} command`),
	);
}
