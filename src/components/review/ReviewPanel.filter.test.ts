import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import {
	openUnder,
	preset,
	pressedPresets,
	pressedStates,
	stateTallies,
	stateTally,
} from "../../__tests__/helpers/review/thread-filter.js";
import {
	COMMIT_B,
	commitThread,
	done,
	NEEDS_ME,
	ReviewPanelHost,
	SETTLED,
} from "../../__tests__/helpers/review-panel-host.js";
import {
	ALL_THREADS,
	type ThreadFilter,
} from "../../lib/review/review-filter.js";
import ReviewPanel from "./ReviewPanel.svelte";

const THREADS = [
	commitThread("open", "an open note"),
	{ ...commitThread("stale", "a stale note"), stale: true },
	{
		...commitThread("addressed", "an answered note"),
		state: "addressed" as const,
	},
	done(commitThread("done", "a settled note")),
];

let host: ReviewPanelHost;
let asked: ThreadFilter[];

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ threads: THREADS });
	asked = [];
});

describe(ReviewPanel, () => {
	describe("the counts of each state", () => {
		it("name only the states a thread is in", async () => {
			await openUnder(host, asked, ALL_THREADS);

			expect(
				stateTallies().map((state) => [
					state.getAttribute("aria-label"),
					state.textContent?.trim(),
				]),
			).toEqual([
				["Open threads", "2"],
				["Addressed threads", "1"],
				["Done threads", "1"],
				["Stale threads", "1"],
			]);
		});

		it("are all pressed while every thread shows", async () => {
			await openUnder(host, asked, ALL_THREADS);

			expect(pressedStates(stateTallies())).toEqual([
				["Open threads", true],
				["Addressed threads", true],
				["Done threads", true],
				["Stale threads", true],
			]);
		});

		it("are released for a state the filter hides", async () => {
			await openUnder(host, asked, NEEDS_ME);

			expect(pressedStates([stateTally("Open"), stateTally("Done")])).toEqual([
				["Open threads", true],
				["Done threads", false],
			]);
		});

		it("hide a state's threads when pressed", async () => {
			await openUnder(host, asked, ALL_THREADS);

			await fireEvent.click(stateTally("Done"));

			expect(asked).toEqual([
				{ states: ["open", "addressed", "dismissed"], stale: true },
			]);
		});

		it("hide the stale threads when pressed", async () => {
			await openUnder(host, asked, ALL_THREADS);

			await fireEvent.click(stateTally("Stale"));

			expect(asked).toEqual([{ ...ALL_THREADS, stale: false }]);
		});

		it("say what they count and what a press does", async () => {
			await openUnder(host, asked, NEEDS_ME);
			expect(tooltipOver(stateTally("Done"))).toBe(
				"Done: 1 thread. Click to show.",
			);
		});
	});

	describe("the presets", () => {
		it("count the threads each shows", async () => {
			await openUnder(host, asked, ALL_THREADS);

			expect(preset("All")).toHaveTextContent("4");
			expect(preset("Needs Me")).toHaveTextContent("3");
			expect(preset("Settled")).toHaveTextContent("1");
		});

		it("press the one whose threads show", async () => {
			await openUnder(host, asked, NEEDS_ME);

			expect(pressedPresets()).toEqual(["Needs Me"]);
		});

		it("press none for a mix of states no preset holds", async () => {
			await openUnder(host, asked, { states: ["open", "done"], stale: true });

			expect(pressedPresets()).toEqual([]);
		});

		it("ask for their threads when pressed", async () => {
			await openUnder(host, asked, ALL_THREADS);

			await fireEvent.click(preset("Settled"));

			expect(asked).toEqual([SETTLED]);
		});
	});

	describe("the threads a filter hides", () => {
		it("are counted", async () => {
			await openUnder(host, asked, NEEDS_ME);

			expect(screen.getByText(/1 thread\s+hidden\./)).toBeVisible();
		});

		it("are not mentioned while every thread shows", async () => {
			await openUnder(host, asked, ALL_THREADS);

			expect(screen.queryByText(/hidden\./)).toBeNull();
		});

		it("come back with Show all", async () => {
			await openUnder(host, asked, NEEDS_ME);

			await fireEvent.click(screen.getByRole("button", { name: "Show all" }));

			expect(asked).toEqual([ALL_THREADS]);
		});

		it("come back with Show all when they are every thread there is", async () => {
			host.holds({ threads: [commitThread("open", "an open note")] });
			await openUnder(host, asked, SETTLED);

			await fireEvent.click(screen.getByRole("button", { name: "Show all" }));

			expect(screen.getByText(/No threads here/)).toBeVisible();
			expect(asked).toEqual([ALL_THREADS]);
		});

		it("take their commit away, from its branch's counts too", async () => {
			host.holds({
				threads: [
					commitThread("open", "an open note"),
					done(commitThread("done", "a settled note", COMMIT_B)),
				],
			});

			await openUnder(host, asked, NEEDS_ME);

			expect(screen.getByText("bbbbbbb")).not.toBeVisible();
			expect(screen.getByText("1 commit · 1 thread")).toBeVisible();
		});
	});
});
