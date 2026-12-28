import type { Attachment } from "svelte/attachments";

/** How wide the inside of an element is, without its padding. It has no bound until the
 *  browser first reports it, which is before the element is painted. */
export class ContentWidth {
	#px = $state(Number.POSITIVE_INFINITY);

	get px(): number {
		return this.#px;
	}

	readonly follow: Attachment<HTMLElement> = (element) => {
		const observer = new ResizeObserver((entries) => {
			for (const entry of entries) this.#px = entry.contentRect.width;
		});
		observer.observe(element);

		return () => observer.disconnect();
	};
}
