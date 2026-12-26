import { describe, expect, it } from "vitest";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import {
	ALL_THREADS,
	badgeFor,
	badgeToneForThread,
	filterThreads,
	isSettled,
	mostUrgentTone,
	presetOf,
	type ReviewFilter,
	THREAD_PRESETS,
	tallyBadgeThreads,
	toggleStale,
	toggleState,
} from "./review-filter.js";

function preset(id: (typeof THREAD_PRESETS)[number]["id"]): ReviewFilter {
	const found = THREAD_PRESETS.find((candidate) => candidate.id === id);
	if (!found) throw new Error(`no preset ${id}`);

	return found.filter;
}

describe("review filter projection", () => {
	const open = new ThreadBuilder({
		id: aThreadId("open"),
		state: "open",
	}).build();
	const addressed = new ThreadBuilder({
		id: aThreadId("addressed"),
		state: "addressed",
	}).build();
	const done = new ThreadBuilder({
		id: aThreadId("done"),
		state: "done",
	}).build();
	const dismissed = new ThreadBuilder({
		id: aThreadId("dismissed"),
		state: "dismissed",
	}).build();
	const staleDone = new ThreadBuilder({
		id: aThreadId("stale"),
		state: "done",
		stale: true,
	}).build();
	const threads = [open, addressed, done, dismissed, staleDone];

	it("draws several threads in the tone of the most urgent, whatever their order", () => {
		expect(mostUrgentTone([dismissed, addressed, open, done])).toBe("open");
		expect(mostUrgentTone([dismissed, done])).toBe("done");
	});

	it("draws no tone for no threads", () => {
		expect(mostUrgentTone([])).toBeNull();
	});

	it.each([
		["all", ["open", "addressed", "done", "dismissed", "stale"]],
		["needs", ["open", "addressed"]],
		["settled", ["done", "dismissed", "stale"]],
	] as const)("shows the %s preset's threads", (id, ids) => {
		expect(filterThreads(threads, preset(id)).map((t) => t.id)).toEqual(ids);
	});

	it("shows the threads in any of a filter's states", () => {
		const filter = { states: ["open", "done"], stale: true } as const;

		expect(filterThreads(threads, filter).map((t) => t.id)).toEqual([
			"open",
			"done",
			"stale",
		]);
	});

	it("hides a stale thread while stale threads are off", () => {
		const filter = { ...ALL_THREADS, stale: false };

		expect(filterThreads(threads, filter).map((t) => t.id)).not.toContain(
			"stale",
		);
	});

	it("shows nothing while review threads are hidden", () => {
		expect(filterThreads(threads, "none")).toEqual([]);
	});

	it("pills only open and addressed threads while every thread shows", () => {
		expect(badgeFor(threads, ALL_THREADS)).toEqual({ count: 2, tone: "open" });
		expect(badgeToneForThread(done, ALL_THREADS)).toBeNull();
	});

	it("pills each shown thread in its own state's tone under a narrower filter", () => {
		expect(badgeToneForThread(staleDone, preset("settled"))).toBe("done");
		expect(badgeToneForThread(dismissed, preset("settled"))).toBe("dismissed");
		expect(badgeToneForThread(open, preset("settled"))).toBeNull();
	});
});

describe(isSettled, () => {
	it.each(["done", "dismissed"] as const)("settles a %s thread", (state) => {
		expect(isSettled(state)).toBe(true);
	});

	it.each(["open", "addressed"] as const)(
		"leaves a %s thread unsettled",
		(state) => {
			expect(isSettled(state)).toBe(false);
		},
	);
});

describe("presetOf", () => {
	it.each(["all", "needs", "settled"] as const)(
		"names the %s preset from its filter",
		(id) => {
			expect(presetOf(preset(id))).toBe(id);
		},
	);

	it("names the preset whatever order its states are in", () => {
		expect(presetOf({ states: ["addressed", "open"], stale: true })).toBe(
			"needs",
		);
	});

	it("names no preset for a mix of states no preset holds", () => {
		expect(presetOf({ states: ["open", "done"], stale: true })).toBeNull();
	});

	it("names no preset while stale threads are off", () => {
		expect(presetOf({ ...ALL_THREADS, stale: false })).toBeNull();
	});

	it("names no preset while review threads are hidden", () => {
		expect(presetOf("none")).toBeNull();
	});
});

describe("tallyBadgeThreads", () => {
	const threads = [
		new ThreadBuilder({ id: aThreadId("o1"), state: "open" }).build(),
		new ThreadBuilder({ id: aThreadId("o2"), state: "open" }).build(),
		new ThreadBuilder({ id: aThreadId("a1"), state: "addressed" }).build(),
		new ThreadBuilder({ id: aThreadId("d1"), state: "done" }).build(),
	];

	it("counts the unresolved threads by state while every thread shows", () => {
		expect(tallyBadgeThreads(threads, ALL_THREADS)).toEqual({
			open: 2,
			addressed: 1,
		});
	});

	it("counts only the shown states under a narrower filter", () => {
		expect(tallyBadgeThreads(threads, preset("settled"))).toEqual({ done: 1 });
	});

	it("counts nothing while review threads are hidden", () => {
		expect(tallyBadgeThreads(threads, "none")).toEqual({});
	});
});

describe("toggleState", () => {
	it("hides a state that shows", () => {
		expect(toggleState(ALL_THREADS, "done")).toEqual({
			states: ["open", "addressed", "dismissed"],
			stale: true,
		});
	});

	it("shows a hidden state in the tally's order", () => {
		expect(toggleState({ states: ["done"], stale: false }, "open")).toEqual({
			states: ["open", "done"],
			stale: false,
		});
	});

	it("shows only the pressed state while review threads are hidden", () => {
		expect(toggleState("none", "addressed")).toEqual({
			states: ["addressed"],
			stale: true,
		});
	});
});

describe("toggleStale", () => {
	it.each([true, false])("flips stale threads from %s", (stale) => {
		expect(toggleStale({ ...ALL_THREADS, stale })).toEqual({
			...ALL_THREADS,
			stale: !stale,
		});
	});

	it("turns only the stale threads on while review threads are hidden", () => {
		expect(toggleStale("none")).toEqual({ states: [], stale: true });
	});
});
