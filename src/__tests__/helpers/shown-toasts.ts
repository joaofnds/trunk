import { toasts } from "../../lib/toast.svelte.js";

export function toastsShown(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}
