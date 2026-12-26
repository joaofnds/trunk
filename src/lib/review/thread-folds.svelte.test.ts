import { describe, expect, it } from "vitest";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { aStateChange } from "../../__tests__/helpers/thread-fixture.js";
import type { Thread, ThreadState } from "../command-replies.js";
import { ThreadFolds } from "./thread-folds.svelte.js";

function moved(thread: Thread, state: ThreadState): Thread {
	return {
		...thread,
		state,
		history: [...thread.history, aStateChange({ state, channel: "human" })],
	};
}

describe(ThreadFolds, () => {
	it.each(["open", "addressed"] as const)("opens a %s thread", (state) => {
		expect(
			new ThreadFolds().isCollapsed(new ThreadBuilder({ state }).build()),
		).toBe(false);
	});

	it.each(["done", "dismissed"] as const)("folds a %s thread", (state) => {
		expect(
			new ThreadFolds().isCollapsed(new ThreadBuilder({ state }).build()),
		).toBe(true);
	});

	it("folds a thread the reader toggles", () => {
		const folds = new ThreadFolds();
		const thread = new ThreadBuilder({ state: "open" }).build();

		folds.toggle(thread);

		expect(folds.isCollapsed(thread)).toBe(true);
	});

	it("keeps each thread's toggle apart", () => {
		const folds = new ThreadFolds();

		folds.toggle(
			new ThreadBuilder({ id: aThreadId("a"), state: "open" }).build(),
		);

		expect(
			folds.isCollapsed(
				new ThreadBuilder({ id: aThreadId("b"), state: "open" }).build(),
			),
		).toBe(false);
	});

	it("opens a done thread a jump lands on", () => {
		const folds = new ThreadFolds();
		const done = new ThreadBuilder({ state: "done" }).build();

		folds.open(done);

		expect(folds.isCollapsed(done)).toBe(false);
	});

	it("opens a thread the reader had folded when a jump lands on it", () => {
		const folds = new ThreadFolds();
		const open = new ThreadBuilder({ state: "open" }).build();
		folds.toggle(open);

		folds.open(open);

		expect(folds.isCollapsed(open)).toBe(false);
	});

	it("keeps an open thread open when a jump lands on it", () => {
		const folds = new ThreadFolds();
		const open = new ThreadBuilder({ state: "open" }).build();

		folds.open(open);

		expect(folds.isCollapsed(open)).toBe(false);
	});

	it("leaves another thread's fold alone when a jump opens one", () => {
		const folds = new ThreadFolds();
		const folded = new ThreadBuilder({
			id: aThreadId("a"),
			state: "open",
		}).build();
		folds.toggle(folded);

		folds.open(
			new ThreadBuilder({ id: aThreadId("b"), state: "done" }).build(),
		);

		expect(folds.isCollapsed(folded)).toBe(true);
	});

	it("folds a thread a jump opened once it is resolved", () => {
		const folds = new ThreadFolds();
		const done = new ThreadBuilder({ state: "done" }).build();
		folds.open(done);

		const doneAgain = moved(moved(done, "open"), "done");

		expect(folds.isCollapsed(doneAgain)).toBe(true);
	});

	it("folds a thread once it is resolved, though the reader had opened it", () => {
		const folds = new ThreadFolds();
		const done = new ThreadBuilder({ state: "done" }).build();
		folds.toggle(done);

		const doneAgain = moved(moved(done, "open"), "done");

		expect(folds.isCollapsed(doneAgain)).toBe(true);
	});

	it("opens a thread once it is reopened, though the reader had folded it", () => {
		const folds = new ThreadFolds();
		const done = new ThreadBuilder({ state: "done" }).build();
		folds.toggle(done);
		folds.toggle(done);

		expect(folds.isCollapsed(moved(done, "open"))).toBe(false);
	});

	it("keeps a toggle through an edit that moves no state", () => {
		const folds = new ThreadFolds();
		const open = new ThreadBuilder({ state: "open", text: "first" }).build();
		folds.toggle(open);

		const edited: Thread = { ...open, text: "second" };

		expect(folds.isCollapsed(edited)).toBe(true);
	});
});
