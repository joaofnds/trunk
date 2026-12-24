import { startPerfSession } from "./perf-session.js";
import { realScheduler } from "./scheduler.js";
import { trackScrollActivity } from "./scroll/scrollbar-activity.js";
import { trackTooltips } from "./tooltips.js";

export function startAppServices(): () => void {
	const untrackScroll = trackScrollActivity(realScheduler);
	const untrackTooltips = trackTooltips(realScheduler);

	void startPerfSession();

	return () => {
		untrackScroll();
		untrackTooltips();
	};
}
