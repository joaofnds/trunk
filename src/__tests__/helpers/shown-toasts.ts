import { toasts } from "../../lib/toast.svelte.js";

export function toastsShown(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}

/** What each toast on screen says, oldest first. */
export function messagesShown(): string[] {
	return toasts.items.map(({ message }) => message);
}

/** What each error toast on screen says, oldest first. */
export function errorsShown(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "error")
		.map(({ message }) => message);
}
