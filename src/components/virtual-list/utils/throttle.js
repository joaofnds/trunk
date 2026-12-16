// @ts-nocheck
/**
 * Throttling utilities for performance optimization.
 *
 * @fileoverview Provides throttling functions to limit execution frequency of callbacks,
 * particularly useful for preventing excessive reactive effect triggers and debounced function calls.
 */
/**
 * Uses performance.now() for high precision timing, falling back to Date.now()
 * where it is missing.
 */
const timeProvider = {
  now: () => {
    // Use performance.now() for high precision in production
    if (typeof performance !== "undefined" && performance.now) {
      return performance.now();
    }
    // Fallback to Date.now() (mainly for testing or older environments)
    return Date.now();
  },
};
/**
 * Creates a throttled callback with leading and trailing execution options, which
 * control whether the function executes on the leading edge (immediately) and/or the
 * trailing edge (after delay).
 *
 * @template T - The type of the callback function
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
export const createAdvancedThrottledCallback = (callback, delay, options = {}) => {
  const { leading = true, trailing = false } = options;
  let lastExecutionTime = 0;
  let trailingTimeoutId = null;
  let lastArgs = null;
  let isFirstCall = true;
  const execute = (args) => {
    lastExecutionTime = timeProvider.now();
    callback(...args);
  };
  return (...args) => {
    const now = timeProvider.now();
    const timeSinceLastExecution = isFirstCall ? delay : now - lastExecutionTime;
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
};
