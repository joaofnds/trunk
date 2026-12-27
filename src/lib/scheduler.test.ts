import { render } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Toast from "../components/Toast.svelte";
import { realScheduler } from "./scheduler.js";

describe("the page's scheduler", () => {
	afterEach(() => vi.useRealTimers());

	it("reads the production scheduler clock from monotonic elapsed time", () => {
		const before = performance.now();
		const now = realScheduler.currentTimeMs();
		const after = performance.now();

		expect(now).toBeGreaterThanOrEqual(before);
		expect(now).toBeLessThanOrEqual(after);
	});

	it("fires the retained callback and cancels the removed callback", () => {
		vi.useFakeTimers();
		const fired: string[] = [];
		const cancelled = realScheduler.setTimeout(
			() => fired.push("cancelled"),
			20,
		);
		realScheduler.setTimeout(() => fired.push("retained"), 10);

		realScheduler.clearTimeout(cancelled);
		vi.advanceTimersByTime(20);

		expect(fired).toEqual(["retained"]);
	});

	it("calls back at the next frame, unless that was cancelled", () => {
		vi.useFakeTimers();
		const drawn: string[] = [];
		const cancelled = realScheduler.requestFrame(() => drawn.push("cancelled"));
		realScheduler.requestFrame((timeMs) => drawn.push(`at ${timeMs}`));

		realScheduler.cancelFrame(cancelled);
		vi.advanceTimersToNextFrame();

		expect(drawn).toEqual([`at ${performance.now()}`]);
	});

	it("refuses a component that nobody handed a scheduler", () => {
		expect(() => render(Toast)).toThrow(
			"Nothing handed this component a scheduler.",
		);
	});
});
