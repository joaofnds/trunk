import { render, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { MinuteLabel } from "../__tests__/helpers/minute-label.svelte.js";
import ThreadAuthor from "../components/review/ThreadAuthor.svelte";
import { MinuteClock } from "./minute-clock.svelte.js";

const MINUTE_MS = 60_000;
const THREE_HOURS_MS = 180 * MINUTE_MS;
const STARTED_AT = Date.UTC(2026, 6, 28, 10, 28, 37);
const STARTING_MINUTE = Math.floor(STARTED_AT / MINUTE_MS);
const TO_THE_NEXT_MINUTE_MS = 23_000;

let scheduler: FakeScheduler;
let clock: MinuteClock;

beforeEach(() => {
	scheduler = new FakeScheduler(STARTED_AT);
	clock = new MinuteClock(scheduler);
});

describe(MinuteClock, () => {
	it("stands at the minute it starts in", () => {
		expect(new MinuteLabel(clock).text).toBe(STARTING_MINUTE);
	});

	it("moves on as the time of day reaches the next minute, and not before", () => {
		const label = new MinuteLabel(clock);

		scheduler.advanceBy(TO_THE_NEXT_MINUTE_MS - 1);
		const before = label.text;
		scheduler.advanceBy(1_000);

		expect(before).toBe(STARTING_MINUTE);
		expect(label.text).toBe(STARTING_MINUTE + 1);
	});

	it("moves on at each minute after that", () => {
		const label = new MinuteLabel(clock);

		scheduler.advanceBy(TO_THE_NEXT_MINUTE_MS + 9 * MINUTE_MS + 1_000);

		expect(label.text).toBe(STARTING_MINUTE + 10);
	});

	it("catches up at the first minute after the machine slept", () => {
		const label = new MinuteLabel(clock);

		scheduler.sleep(THREE_HOURS_MS);
		scheduler.advanceBy(MINUTE_MS);

		expect(label.text).toBe(STARTING_MINUTE + 181);
	});

	it("is current for a label shown after a while without any", async () => {
		new MinuteLabel(clock).takeAway();
		await waitFor(() => expect(scheduler.pending).toBe(0));
		scheduler.advanceBy(THREE_HOURS_MS);

		expect(new MinuteLabel(clock).text).toBe(STARTING_MINUTE + 180);
	});

	it("runs one timer however many labels read it", () => {
		new MinuteLabel(clock);
		new MinuteLabel(clock);

		expect(scheduler.pending).toBe(1);
	});

	it("runs no timer once no label reads it", async () => {
		new MinuteLabel(clock).takeAway();

		await waitFor(() => expect(scheduler.pending).toBe(0));
	});

	it("refuses a label that nobody handed a minute clock", () => {
		const props = { channel: "human", createdAt: 0 } as const;

		expect(() => render(ThreadAuthor, { props })).toThrow(
			"Nothing handed this component a minute clock.",
		);
	});
});
