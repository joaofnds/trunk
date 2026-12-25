import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { MINUTE_CLOCK, MinuteClock } from "../../lib/minute-clock.svelte.js";
import { SCHEDULER, type Scheduler } from "../../lib/scheduler.js";

export function clockContext(
	scheduler: Scheduler = new FakeScheduler(),
): Map<symbol, unknown> {
	return new Map<symbol, unknown>([
		[SCHEDULER, scheduler],
		[MINUTE_CLOCK, new MinuteClock(scheduler)],
	]);
}
