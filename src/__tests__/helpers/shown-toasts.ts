import { toasts } from "../../lib/toast.svelte.js";

export function toastsShown(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}

export function messagesShown(): string[] {
	return toasts.items.map(({ message }) => message);
}

export function errorsShown(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "error")
		.map(({ message }) => message);
}

export function successesShown(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "success")
		.map(({ message }) => message);
}
