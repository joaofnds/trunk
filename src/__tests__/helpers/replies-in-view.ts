import { screen } from "@testing-library/svelte";
import type { ThreadId } from "../../lib/command-replies.js";
import { FakeIntersectionObserver } from "./fake-intersection-observer.js";
import { repliesShown } from "./replies-shown.js";

export function cardOf(threadId: ThreadId): HTMLElement {
	const card = document.querySelector<HTMLElement>(
		`[data-thread-id="${threadId}"]`,
	);
	if (card === null) throw new Error(`no card for ${threadId}`);

	return card;
}

export function replyReading(text: string): HTMLElement {
	const reply = screen.getByText(text).closest("li");
	if (reply === null) throw new Error(`no reply reading ${text}`);

	return reply;
}

/** The answer in the thread that `answered` made. */
export function answerOn(threadId: ThreadId): HTMLElement {
	return replyReading(`answer on ${threadId}`);
}

export async function scrollIntoView(...elements: readonly HTMLElement[]) {
	for (const element of elements) FakeIntersectionObserver.enter(element);
	await repliesShown();
}

export async function scrollOutOfView(...elements: readonly HTMLElement[]) {
	for (const element of elements) FakeIntersectionObserver.leave(element);
	await repliesShown();
}

/** Scrolls until `element` touches the panel's edge with none of it inside. */
export async function scrollToTheEdge(element: HTMLElement) {
	FakeIntersectionObserver.touch(element);
	await repliesShown();
}

/** Scrolls until each of `elements` reaches from the panel's top edge down to
 *  `bottom` pixels below it. */
export async function scrollDownTo(
	bottom: number,
	...elements: readonly HTMLElement[]
) {
	for (const element of elements) {
		FakeIntersectionObserver.span(element, { top: 0, bottom });
	}
	await repliesShown();
}

export async function scrollIntoViewByAPixel(element: HTMLElement) {
	const ofATallReply = 1 / 4000;
	FakeIntersectionObserver.reveal(element, ofATallReply);
	await repliesShown();
}
