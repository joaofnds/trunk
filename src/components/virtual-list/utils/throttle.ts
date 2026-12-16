/**
 * Runs `callback` at once when `delay` ms have passed since its last run, and
 * otherwise once more at the end of that window, however many calls came in
 * it. `cancel` drops that pending run.
 */
export const throttle = (callback: () => void, delay: number) => {
	let lastRun = Number.NEGATIVE_INFINITY;
	let trailing: ReturnType<typeof setTimeout> | null = null;
	const run = () => {
		lastRun = performance.now();
		callback();
	};
	const throttled = () => {
		if (trailing) clearTimeout(trailing);
		trailing = null;
		const elapsed = performance.now() - lastRun;
		if (elapsed >= delay) {
			run();
			return;
		}
		trailing = setTimeout(() => {
			trailing = null;
			run();
		}, delay - elapsed);
	};
	throttled.cancel = () => {
		if (trailing) clearTimeout(trailing);
		trailing = null;
	};
	return throttled;
};
