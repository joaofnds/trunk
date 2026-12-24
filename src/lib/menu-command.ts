import { onAppEvent } from "./app-event.js";
import { reportErrorToast } from "./error-report.js";
import { keyInDialog } from "./keyboard.js";
import { isUpdateFrozen } from "./update-freeze.js";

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
