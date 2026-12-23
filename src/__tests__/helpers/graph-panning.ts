import { TABLE_INSET_X } from "../../lib/graph/graph-constants.js";
import { THUMB_CLASS } from "../../lib/scroll/scrollbar-thumb.js";

export function listViewport(container: HTMLElement): HTMLElement {
	return container.querySelector(".virtual-list-viewport") as HTMLElement;
}

/** Gives the list a sideways range, since jsdom lays nothing out and reports none. */
export function scrollTableSideways(container: HTMLElement): void {
	const viewport = listViewport(container);
	Object.defineProperty(viewport, "scrollWidth", { value: 900 });
	Object.defineProperty(viewport, "clientWidth", { value: 700 });
}

/** Turns the wheel with the pointer `x` into the table. jsdom puts the list's left
 *  edge at 0, so that is its distance from there past the table's inset. */
export function wheelAt(
	container: HTMLElement,
	x: number,
	deltas: { deltaX: number; deltaY?: number },
): WheelEvent {
	const event = new WheelEvent("wheel", {
		bubbles: true,
		cancelable: true,
		clientX: TABLE_INSET_X + x,
		...deltas,
	});
	listViewport(container).dispatchEvent(event);

	return event;
}

export function sidewaysThumb(): HTMLElement | null {
	return document.querySelector(`.${THUMB_CLASS}[data-axis=horizontal]`);
}

/** How far right the sideways thumb reaches, from the list's left edge. */
export function sidewaysThumbEnd(): number {
	const thumb = sidewaysThumb();

	return (
		Number.parseFloat(thumb?.style.left ?? "") +
		Number.parseFloat(thumb?.style.width ?? "")
	);
}

export function dragThumbPastItsEnd(): void {
	sidewaysThumb()?.dispatchEvent(
		new MouseEvent("pointerdown", { bubbles: true, clientX: 0 }),
	);
	window.dispatchEvent(
		new MouseEvent("pointermove", { bubbles: true, clientX: 1000 }),
	);
	window.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }));
}
