import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	COMMIT_B,
	commitThread,
	done,
	NEEDS_ME,
	ReviewPanelHost,
	SETTLED,
} from "../__tests__/helpers/review-panel-host.js";
import { ALL_THREADS } from "../lib/review-filter.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
import type { ThreadFilter } from "../lib/types.js";

/** One thread in each state a review shows but dismissed, and a stale open one. */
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

async function openUnder(threadFilter: ThreadFilter): Promise<void> {
	await host.open({
		threadFilter,
		onthreadfilterchange: (filter) => asked.push(filter),
	});
}

/** Each of `buttons`, and whether it is pressed. */
function pressed(buttons: HTMLElement[]): [string, boolean][] {
	return buttons.map((button) => [
		button.getAttribute("aria-label") ?? "",
		button.getAttribute("aria-pressed") === "true",
	]);
}

describe("the counts of each state", () => {
	afterEach(() => {
		vi.useRealTimers();
	});

	function counts(): HTMLElement[] {
		return within(
			screen.getByRole("list", { name: "Show threads by state" }),
		).getAllByRole("button");
	}

	function count(name: string): HTMLElement {
		return screen.getByRole("button", { name: `${name} threads` });
	}

	it("name only the states a thread is in", async () => {
		await openUnder(ALL_THREADS);

		expect(
			counts().map((state) => [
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
		await openUnder(ALL_THREADS);

		expect(pressed(counts())).toEqual([
			["Open threads", true],
			["Addressed threads", true],
			["Done threads", true],
			["Stale threads", true],
		]);
	});

	it("are released for a state the filter hides", async () => {
		await openUnder(NEEDS_ME);

		expect(pressed([count("Open"), count("Done")])).toEqual([
			["Open threads", true],
			["Done threads", false],
		]);
	});

	it("hide a state's threads when pressed", async () => {
		await openUnder(ALL_THREADS);

		await fireEvent.click(count("Done"));

		expect(asked).toEqual([
			{ states: ["open", "addressed", "dismissed"], stale: true },
		]);
	});

	it("hide the stale threads when pressed", async () => {
		await openUnder(ALL_THREADS);

		await fireEvent.click(count("Stale"));

		expect(asked).toEqual([{ ...ALL_THREADS, stale: false }]);
	});

	it("say what they count and what a press does", async () => {
		await openUnder(NEEDS_ME);
		vi.useFakeTimers();

		await fireEvent.mouseEnter(count("Done"));
		vi.advanceTimersByTime(SHOW_DELAY_MS);

		expect(document.querySelector(".tooltip-pop")).toHaveTextContent(
			"Done: 1 thread. Click to show.",
		);
	});
});

describe("the presets", () => {
	function preset(label: string): HTMLElement {
		return screen.getByRole("button", { name: new RegExp(`^${label} ?\\d`) });
	}

	function pressedPresets(): string[] {
		return ["All", "Needs me", "Settled"].filter(
			(label) => preset(label).getAttribute("aria-pressed") === "true",
		);
	}

	it("count the threads each shows", async () => {
		await openUnder(ALL_THREADS);

		expect(preset("All")).toHaveTextContent("4");
		expect(preset("Needs me")).toHaveTextContent("3");
		expect(preset("Settled")).toHaveTextContent("1");
	});

	it("press the one whose threads show", async () => {
		await openUnder(NEEDS_ME);

		expect(pressedPresets()).toEqual(["Needs me"]);
	});

	it("press none for a mix of states no preset holds", async () => {
		await openUnder({ states: ["open", "done"], stale: true });

		expect(pressedPresets()).toEqual([]);
	});

	it("ask for their threads when pressed", async () => {
		await openUnder(ALL_THREADS);

		await fireEvent.click(preset("Settled"));

		expect(asked).toEqual([SETTLED]);
	});
});

describe("the threads a filter hides", () => {
	it("are counted", async () => {
		await openUnder(NEEDS_ME);

		expect(screen.getByText(/1 thread\s+hidden\./)).toBeVisible();
	});

	it("are not mentioned while every thread shows", async () => {
		await openUnder(ALL_THREADS);

		expect(screen.queryByText(/hidden\./)).toBeNull();
	});

	it("come back with Show all", async () => {
		await openUnder(NEEDS_ME);

		await fireEvent.click(screen.getByRole("button", { name: "Show all" }));

		expect(asked).toEqual([ALL_THREADS]);
	});

	it("come back with Show all when they are every thread there is", async () => {
		host.holds({ threads: [commitThread("open", "an open note")] });
		await openUnder(SETTLED);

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

		await openUnder(NEEDS_ME);

		expect(screen.getByText("bbbbbbb")).not.toBeVisible();
		expect(screen.getByText("1 commit · 1 thread")).toBeVisible();
	});
});
