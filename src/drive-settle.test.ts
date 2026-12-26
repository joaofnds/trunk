import { describe, expect, it } from "vitest";
import { FakeScheduler } from "../tests/app/fakes/scheduler.js";
import { drawnUntil } from "./__tests__/helpers/app/drawn-until.js";
import { AmbiguousControl, NotYet } from "./drive-gestures.js";
import { settled } from "./drive-settle.js";

describe(settled, () => {
	const clock = new FakeScheduler();
	const limit = { scheduler: clock, deadlineMs: 1_000 };

	it("answers once two frames in a row agree", async () => {
		const places = [10, 20, 30, 30, 40];

		const place = drawnUntil(
			clock,
			settled(() => ({ x: places.shift() }), limit),
		);

		await expect(place).resolves.toEqual({ x: 30 });
	});

	it("waits for a first answer", async () => {
		const shownAt = clock.time + 100;
		const read = () => {
			if (clock.time < shownAt) throw new NotYet("the dialog does not show");

			return "dialog";
		};

		await expect(drawnUntil(clock, settled(read, limit))).resolves.toBe(
			"dialog",
		);
	});

	it("gives up with the last reason it had no answer", async () => {
		const nothing = () => {
			throw new NotYet("the dialog does not show");
		};

		await expect(drawnUntil(clock, settled(nothing, limit))).rejects.toThrow(
			"waited 1000ms, and the dialog does not show",
		);
	});

	it("does not wait out a question no frame can settle", async () => {
		const ambiguous = () => {
			throw new AmbiguousControl("2 shown buttons");
		};

		await expect(settled(ambiguous, limit)).rejects.toThrow(AmbiguousControl);
	});
});
