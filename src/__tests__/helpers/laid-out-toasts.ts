import { fireEvent, screen } from "@testing-library/svelte";
import { assert } from "vitest";

const ROOM = 120;

/** Lays the stack of toasts out taller than the room it has, with the first one above
 *  the edge, and gives that one back. */
export async function clipFirstToast(): Promise<Element> {
	const first = screen.getByRole("log").firstElementChild;
	assert(first, "no toast is shown");
	first.getBoundingClientRect = () => new DOMRect(0, -60, 100, 90);
	await layOutToasts({ stack: 180, scrolls: 180 });

	return first;
}

/** Lays the stack out within its room while its last toast is still on its way up, which
 *  a browser counts as something to scroll to. */
export function slideInLastToast(): Promise<void> {
	return layOutToasts({ stack: ROOM, scrolls: ROOM + 8 });
}

async function layOutToasts({
	stack,
	scrolls,
}: {
	readonly stack: number;
	readonly scrolls: number;
}): Promise<void> {
	const notifications = screen.getByRole("log");
	const viewport = notifications.parentElement;
	assert(viewport, "the toasts are in no viewport");
	Object.defineProperty(notifications, "offsetHeight", { value: stack });
	Object.defineProperty(viewport, "scrollHeight", { value: scrolls });
	Object.defineProperty(viewport, "clientHeight", { value: ROOM });

	await fireEvent.scroll(viewport);
}
