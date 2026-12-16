/**
 * Creates a requestAnimationFrame (RAF) scheduler for debouncing animation frame callbacks.
 *
 * This factory returns a function that schedules a callback to run on the next animation frame.
 * If multiple calls are made before the frame executes, only the last callback is executed.
 *
 * @returns A scheduler function. Call with a callback to schedule it for the next animation frame; `cancel` drops the pending frame.
 *
 * @see https://developer.mozilla.org/en-US/docs/Web/API/window/requestAnimationFrame
 */
export const createRafScheduler = () => {
	let frame: number | null = null;
	let callback: (() => void) | null = null;
	const schedule = (fn: () => void) => {
		callback = fn;
		if (frame === null) {
			frame = requestAnimationFrame(() => {
				frame = null;
				if (callback) {
					callback();
					callback = null;
				}
			});
		}
	};
	schedule.cancel = () => {
		if (frame !== null) cancelAnimationFrame(frame);
		frame = null;
		callback = null;
	};
	return schedule;
};
