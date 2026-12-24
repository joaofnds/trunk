import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { SCHEDULER, type Scheduler } from "../../lib/scheduler.js";

/** The context that hands a component its timers. They stand still unless the
 *  test keeps `scheduler` and moves it. */
export function clockContext(
	scheduler: Scheduler = new FakeScheduler(),
): Map<symbol, Scheduler> {
	return new Map([[SCHEDULER, scheduler]]);
}
