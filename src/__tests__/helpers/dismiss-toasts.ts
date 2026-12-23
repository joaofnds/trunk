import { dismissToast, toasts } from "../../lib/toast.svelte.js";

/** Takes every toast off the screen, as a click on each does. */
export function dismissToasts() {
	for (const { id } of toasts.items) dismissToast(id);
}
