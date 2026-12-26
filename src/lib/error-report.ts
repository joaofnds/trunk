import { showToast } from "./toast.svelte.js";

export function errorMessage(e: unknown, fallback: string): string {
	const message = e instanceof Error ? e.message : e;
	return typeof message === "string" && message.trim() ? message : fallback;
}

export function reportErrorToast(e: unknown, fallback: string): void {
	showToast(errorMessage(e, fallback), "error");
}
