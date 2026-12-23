import { startPerfSession } from "./perf-session.js";
import { realScheduler } from "./scheduler.js";
import { trackScrollActivity } from "./scroll/scrollbar-activity.js";

export function startAppServices(): () => void {
	const untrackScroll = trackScrollActivity(realScheduler);

	void startPerfSession();

	return untrackScroll;
}
