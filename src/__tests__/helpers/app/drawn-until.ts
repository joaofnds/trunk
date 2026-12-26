import { setImmediate } from "node:timers/promises";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";

export async function drawnUntil<T>(
	clock: FakeScheduler,
	work: Promise<T>,
): Promise<T> {
	let done = false;
	const watched = work.finally(() => {
		done = true;
	});
	watched.catch(() => undefined);
	while (!done) {
		clock.drawFrame();
		await setImmediate();
	}

	return watched;
}
