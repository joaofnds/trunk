import { describe, expect, it } from "vitest";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	aStateChange,
	aThread,
} from "../../__tests__/helpers/thread-fixture.js";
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
		expect(new ThreadFolds().isCollapsed(aThread({ state }))).toBe(false);
	});

	it.each(["done", "dismissed"] as const)("folds a %s thread", (state) => {
		expect(new ThreadFolds().isCollapsed(aThread({ state }))).toBe(true);
	});

	it("folds a thread the reader toggles", () => {
		const folds = new ThreadFolds();
		const thread = aThread({ state: "open" });

		folds.toggle(thread);

		expect(folds.isCollapsed(thread)).toBe(true);
	});

	it("keeps each thread's toggle apart", () => {
		const folds = new ThreadFolds();

		folds.toggle(aThread({ id: aThreadId("a"), state: "open" }));

		expect(
			folds.isCollapsed(aThread({ id: aThreadId("b"), state: "open" })),
		).toBe(false);
	});

	it("opens a done thread a jump lands on", () => {
		const folds = new ThreadFolds();
		const done = aThread({ state: "done" });

		folds.open(done);

		expect(folds.isCollapsed(done)).toBe(false);
	});

	it("opens a thread the reader had folded when a jump lands on it", () => {
		const folds = new ThreadFolds();
		const open = aThread({ state: "open" });
		folds.toggle(open);

		folds.open(open);

		expect(folds.isCollapsed(open)).toBe(false);
	});

	it("keeps an open thread open when a jump lands on it", () => {
		const folds = new ThreadFolds();
		const open = aThread({ state: "open" });

		folds.open(open);

		expect(folds.isCollapsed(open)).toBe(false);
	});

	it("leaves another thread's fold alone when a jump opens one", () => {
		const folds = new ThreadFolds();
		const folded = aThread({ id: aThreadId("a"), state: "open" });
		folds.toggle(folded);

		folds.open(aThread({ id: aThreadId("b"), state: "done" }));

		expect(folds.isCollapsed(folded)).toBe(true);
	});

	it("folds a thread a jump opened once it is resolved", () => {
		const folds = new ThreadFolds();
		const done = aThread({ state: "done" });
		folds.open(done);

		const doneAgain = moved(moved(done, "open"), "done");

		expect(folds.isCollapsed(doneAgain)).toBe(true);
	});

	it("folds a thread once it is resolved, though the reader had opened it", () => {
		const folds = new ThreadFolds();
		const done = aThread({ state: "done" });
		folds.toggle(done);

		const doneAgain = moved(moved(done, "open"), "done");

		expect(folds.isCollapsed(doneAgain)).toBe(true);
	});

	it("opens a thread once it is reopened, though the reader had folded it", () => {
		const folds = new ThreadFolds();
		const done = aThread({ state: "done" });
		folds.toggle(done);
		folds.toggle(done);

		expect(folds.isCollapsed(moved(done, "open"))).toBe(false);
	});

	it("keeps a toggle through an edit that moves no state", () => {
		const folds = new ThreadFolds();
		const open = aThread({ state: "open", text: "first" });
		folds.toggle(open);

		const edited: Thread = { ...open, text: "second" };

		expect(folds.isCollapsed(edited)).toBe(true);
	});
});
