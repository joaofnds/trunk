import type { Attachment } from "svelte/attachments";
import { onTestFinished } from "vitest";

/** Attaches to `element` for the length of the test, as Svelte does while the
 *  element is drawn. */
export function attached(
	attachment: Attachment<HTMLElement>,
	element: HTMLElement,
): void {
	const detach = attachment(element);
	onTestFinished(() => detach?.());
}
