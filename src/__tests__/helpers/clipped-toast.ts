import { fireEvent, screen } from "@testing-library/svelte";
import { assert } from "vitest";

/** Lays the stack of toasts out taller than the room it has, with the first one above
 *  the edge, and gives that one back. */
export async function clipFirstToast(): Promise<Element> {
	const notifications = screen.getByRole("log");
	const viewport = notifications.parentElement;
	const first = notifications.firstElementChild;
	assert(viewport && first, "no toast is shown");
	Object.defineProperty(viewport, "scrollHeight", { value: 180 });
	Object.defineProperty(viewport, "clientHeight", { value: 120 });
	first.getBoundingClientRect = () => new DOMRect(0, -60, 100, 90);
	await fireEvent.scroll(viewport);

	return first;
}
