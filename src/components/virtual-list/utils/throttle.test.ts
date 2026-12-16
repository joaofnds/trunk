import { afterEach, describe, expect, it, vi } from "vitest";
import { createAdvancedThrottledCallback } from "./throttle.js";

describe("a throttled call cancelled before its trailing run", () => {
	afterEach(() => {
		vi.useRealTimers();
	});

	it("leaves no timer pending and never makes that run", () => {
		vi.useFakeTimers({
			toFake: ["setTimeout", "clearTimeout", "performance"],
		});
		const callback = vi.fn();
		const throttled = createAdvancedThrottledCallback(callback, 16, {
			leading: true,
			trailing: true,
		});
		throttled();
		throttled();

		throttled.cancel();

		expect(vi.getTimerCount()).toBe(0);
		vi.advanceTimersByTime(100);
		expect(callback).toHaveBeenCalledTimes(1);
	});

	it("still makes the trailing run when nothing cancels it", () => {
		vi.useFakeTimers({
			toFake: ["setTimeout", "clearTimeout", "performance"],
		});
		const callback = vi.fn();
		const throttled = createAdvancedThrottledCallback(callback, 16, {
			leading: true,
			trailing: true,
		});
		throttled();
		throttled();

		vi.advanceTimersByTime(100);

		expect(callback).toHaveBeenCalledTimes(2);
	});
});
