/**
 * A wait for something the page is still moving into place, such as a control a
 * dialog slides in, which no change to the DOM marks the end of.
 */

import { NotYet } from "./drive-gestures.js";
import type { WaitLimit } from "./drive-wait-limit.js";

/** What `read` answers once two frames in a row agree on it. It gives up at
 *  the deadline with the reason `read` last gave for having no answer. */
export async function settled<T>(
	read: () => T,
	{ scheduler, deadlineMs }: WaitLimit,
): Promise<T> {
	const deadline = scheduler.currentTimeMs() + deadlineMs;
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

		if (scheduler.currentTimeMs() >= deadline) {
			throw new Error(`waited ${deadlineMs}ms, and ${reason.message}`);
		}
		await new Promise((drawn) => scheduler.requestFrame(drawn));
	}
}
