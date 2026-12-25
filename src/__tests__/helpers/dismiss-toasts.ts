import { dismissToast, toasts } from "../../lib/toast.svelte.js";

export function dismissToasts() {
	for (const { id } of toasts.items) dismissToast(id);
}
