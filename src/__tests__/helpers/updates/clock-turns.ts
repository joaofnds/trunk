import { setImmediate } from "node:timers";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";

export async function lookAgain(
	clock: FakeScheduler,
	times: number,
): Promise<void> {
	for (let turn = 0; turn < times; turn += 1) {
		clock.advanceBy(0);
		await new Promise<void>((resolve) => setImmediate(resolve));
	}
}
