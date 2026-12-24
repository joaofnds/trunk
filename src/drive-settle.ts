/**
 * A wait for something the page is still moving into place, such as a control a
 * dialog slides in, which no change to the DOM marks the end of.
 */

import { NotYet } from "./drive-gestures.js";

/** What `read` answers once two frames in a row agree on it. It gives up after
 *  `deadlineMs` with the reason `read` last gave for having no answer. */
export async function settled<T>(
	read: () => T,
	deadlineMs: number,
): Promise<T> {
	const deadline = performance.now() + deadlineMs;
	let last: string | null = null;
	for (;;) {
		let reason = new NotYet("it never stops moving");
		try {
			const value = read();
			const now = JSON.stringify(value);
			if (now === last) return value;
			last = now;
		} catch (error) {
			if (!(error instanceof NotYet)) throw error;
			reason = error;
			last = null;
		}

		if (performance.now() >= deadline) {
			throw new Error(`waited ${deadlineMs}ms, and ${reason.message}`);
		}
		await new Promise((drawn) => requestAnimationFrame(drawn));
	}
}
