import type { Attachment } from "svelte/attachments";
import { onTestFinished } from "vitest";

export function attached(
	attachment: Attachment<HTMLElement>,
	element: HTMLElement,
): void {
	const detach = attachment(element);
	onTestFinished(() => detach?.());
}
