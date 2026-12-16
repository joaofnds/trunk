/**
 * Throttling utilities for performance optimization.
 *
 * @fileoverview Provides throttling functions to limit execution frequency of callbacks,
 * particularly useful for preventing excessive reactive effect triggers and debounced function calls.
 */
/**
 * Creates a throttled callback with leading and trailing execution options, which
 * control whether the function executes on the leading edge (immediately) and/or the
 * trailing edge (after delay).
 *
 * @param callback - The function to throttle
 * @param delay - Minimum time between executions in milliseconds
 * @param options - Configuration options
 * @param options.leading - Execute on the leading edge (default: true)
 * @param options.trailing - Execute on the trailing edge (default: false)
 * @returns A throttled version of the callback function
 *
 * @example
 * ```typescript
 * // Execute immediately and after delay
 * const throttledWithTrailing = createAdvancedThrottledCallback(
 *   () => console.log("Throttled call"),
 *   100,
 *   { leading: true, trailing: true }
 * );
 * ```
 */
export const createAdvancedThrottledCallback = <Args extends unknown[]>(
	callback: (...args: Args) => void,
	delay: number,
	options: { leading?: boolean; trailing?: boolean } = {},
) => {
	const { leading = true, trailing = false } = options;
	let lastExecutionTime = 0;
	let trailingTimeoutId: ReturnType<typeof setTimeout> | null = null;
	let lastArgs: Args | null = null;
	let isFirstCall = true;
	const execute = (args: Args) => {
		lastExecutionTime = performance.now();
		callback(...args);
	};
	const throttled = (...args: Args) => {
		const now = performance.now();
		const timeSinceLastExecution = isFirstCall
			? delay
			: now - lastExecutionTime;
		lastArgs = args;
		// Clear any pending trailing execution
		if (trailingTimeoutId) {
			clearTimeout(trailingTimeoutId);
			trailingTimeoutId = null;
		}
		if (timeSinceLastExecution >= delay) {
			// Can execute immediately
			if (leading) {
				isFirstCall = false;
				execute(args);
			}
			// Schedule trailing if needed
			if (trailing && !leading) {
				trailingTimeoutId = setTimeout(() => {
					if (lastArgs) {
						execute(lastArgs);
					}
					trailingTimeoutId = null;
				}, delay);
			}
		} else {
			// Still within throttle window, but handle first call
			if (isFirstCall && leading) {
				isFirstCall = false;
				execute(args);
			} else if (trailing) {
				const remainingTime = delay - timeSinceLastExecution;
				trailingTimeoutId = setTimeout(() => {
					if (lastArgs) {
						execute(lastArgs);
					}
					trailingTimeoutId = null;
				}, remainingTime);
			}
		}
	};
	throttled.cancel = () => {
		if (trailingTimeoutId) clearTimeout(trailingTimeoutId);
		trailingTimeoutId = null;
	};

	return throttled;
};
