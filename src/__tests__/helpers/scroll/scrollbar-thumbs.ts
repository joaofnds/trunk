import { THUMB_CLASS } from "../../../lib/scroll/scrollbar-thumb.js";

export function thumbFor(el: HTMLElement): HTMLDivElement | null {
	const rect = el.getBoundingClientRect();
	const expectedRight = `${window.innerWidth - rect.right + 3}px`;

	return (
		Array.from(
			document.body.querySelectorAll<HTMLDivElement>(`.${THUMB_CLASS}`),
		).find((thumb) => thumb.style.right === expectedRight) ?? null
	);
}

export function sidewaysThumbFor(el: HTMLElement): HTMLDivElement | null {
	const rect = el.getBoundingClientRect();
	const expectedBottom = `${window.innerHeight - rect.bottom + 3}px`;

	return (
		Array.from(
			document.body.querySelectorAll<HTMLDivElement>(`.${THUMB_CLASS}`),
		).find((thumb) => thumb.style.bottom === expectedBottom) ?? null
	);
}

export function pressThumb(thumb: HTMLElement | null, clientY: number) {
	thumb?.dispatchEvent(
		new MouseEvent("pointerdown", { bubbles: true, clientY }),
	);
}

export function movePointerTo(clientY: number) {
	window.dispatchEvent(
		new MouseEvent("pointermove", { bubbles: true, clientY }),
	);
}

export function releasePointer() {
	window.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }));
}

export function pointerEnter(el: HTMLElement) {
	el.dispatchEvent(new MouseEvent("pointerenter"));
}

export function pointerLeave(el: HTMLElement) {
	el.dispatchEvent(new MouseEvent("pointerleave"));
}
