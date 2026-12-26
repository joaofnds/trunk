import { onAppEvent } from "../app-event.js";
import { reportErrorToast } from "../error-report.js";
import type { EventPayloads } from "../event-payloads.js";
import { keyInDialog } from "../keyboard.js";
import { isUpdateFrozen } from "../update-freeze.js";

export function onMenuCommand(
	{
		event,
		name,
	}: { readonly event: keyof EventPayloads; readonly name: string },
	run: () => void,
) {
	onAppEvent(
		event,
		() => {
			if (!isUpdateFrozen() && !keyInDialog()) run();
		},
		(error) =>
			reportErrorToast(error, `Could not register the ${name} command`),
	);
}
