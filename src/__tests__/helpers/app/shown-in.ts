import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { NotYet } from "../../../drive-gestures.js";

/** Reads `shown` from `delayMs` on, and says it is not there yet before that. */
export function shownIn<T>(
	delayMs: number,
	clock: FakeScheduler,
	shown: T,
): () => T {
	const shownAt = clock.time + delayMs;

	return () => {
		if (clock.time < shownAt) throw new NotYet("nothing shows yet");

		return shown;
	};
}
