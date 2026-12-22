import { listen } from "@tauri-apps/api/event";
import { onMount } from "svelte";
import { reportErrorToast } from "./error-report.js";
import { keyInDialog } from "./keyboard.js";
import { isUpdateFrozen } from "./updates-lifecycle.js";

/**
 * Runs `run` each time the window hears `event`, unless an update holds the
 * window or a dialog has the keys. `name` is the command as the user knows it.
 *
 * Call during component initialisation: the command ends with the component.
 */
export function onMenuCommand(event: string, name: string, run: () => void) {
	onMount(() => {
		let mounted = true;
		const registration = listen(event, () => {
			if (mounted && !isUpdateFrozen() && !keyInDialog()) run();
		}).catch((error: unknown) => {
			reportErrorToast(error, `Could not register the ${name} command`);
		});

		return () => {
			mounted = false;
			void registration.then((unlisten) => unlisten?.());
		};
	});
}
