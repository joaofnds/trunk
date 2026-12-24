import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { MINUTE_CLOCK, MinuteClock } from "../../lib/minute-clock.svelte.js";
import { SCHEDULER, type Scheduler } from "../../lib/scheduler.js";

/** The context that hands a component its timers and the time of day. They
 *  stand still unless the test keeps `scheduler` and moves it. */
export function clockContext(
	scheduler: Scheduler = new FakeScheduler(),
): Map<symbol, unknown> {
	return new Map<symbol, unknown>([
		[SCHEDULER, scheduler],
		[MINUTE_CLOCK, new MinuteClock(scheduler)],
	]);
}
