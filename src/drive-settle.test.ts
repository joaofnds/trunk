import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AmbiguousControl, NotYet } from "./drive-gestures.js";
import { settled } from "./drive-settle.js";

beforeEach(() => {
	vi.useFakeTimers();
});
afterEach(() => {
	vi.useRealTimers();
});

describe("settled", () => {
	it("answers once two frames in a row agree", async () => {
		const places = [10, 20, 30, 30, 40];

		const settling = settled(() => ({ x: places.shift() }), 1_000);
		await vi.advanceTimersByTimeAsync(1_000);

		expect(await settling).toEqual({ x: 30 });
	});

	it("waits for a first answer", async () => {
		let shown = false;
		const read = () => {
			if (!shown) throw new NotYet("the dialog does not show");
			return "dialog";
		};

		const settling = settled(read, 1_000);
		await vi.advanceTimersByTimeAsync(100);
		shown = true;
		await vi.advanceTimersByTimeAsync(100);

		expect(await settling).toBe("dialog");
	});

	it("gives up with the last reason it had no answer", async () => {
		const outcome = expect(
			settled(() => {
				throw new NotYet("the dialog does not show");
			}, 1_000),
		).rejects.toThrow("waited 1000ms, and the dialog does not show");

		await vi.advanceTimersByTimeAsync(1_100);

		await outcome;
	});

	it("does not wait out a question no frame can settle", async () => {
		await expect(
			settled(() => {
				throw new AmbiguousControl("2 shown buttons");
			}, 1_000),
		).rejects.toThrow(AmbiguousControl);
	});
});
