import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	COMMIT_B,
	commitThread,
	done,
	lineThread,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import {
	focusedThread,
	press,
} from "../../__tests__/helpers/review-panel-keys.js";
import type { Thread } from "../../lib/command-replies.js";

const ON_LINES = lineThread("a1", "on the first");
const NOTE = commitThread("a2", "a note on the first");
const ON_SECOND = lineThread("b1", "on the second", COMMIT_B);

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

/** The button that folds or unfolds the first commit, or its file. */
function fold(name: string): HTMLElement {
	return within(
		screen.getByRole("listitem", { name: "Commit aaaaaaa" }),
	).getByRole("button", { name });
}

describe("folding", () => {
	beforeEach(async () => {
		host.holds({ threads: [ON_LINES, NOTE, ON_SECOND] });
		await host.open();
	});

	it("puts a commit's threads and notes away, and no other commit's", async () => {
		await fireEvent.click(fold("Collapse commit"));

		expect(screen.getByText(ON_LINES.text)).not.toBeVisible();
		expect(screen.getByText(NOTE.text)).not.toBeVisible();
		expect(screen.getByText(ON_SECOND.text)).toBeVisible();
	});

	it("is undone from the commit's bar", async () => {
		await fireEvent.click(fold("Collapse commit"));

		await fireEvent.click(fold("Expand commit"));

		expect(screen.getByText(ON_LINES.text)).toBeVisible();
	});

	it("puts a file's threads away and leaves its commit's notes", async () => {
		await fireEvent.click(fold("Collapse file"));

		expect(screen.getByText(ON_LINES.text)).not.toBeVisible();
		expect(screen.getByText(NOTE.text)).toBeVisible();
	});

	it("keeps J from the threads it put away", async () => {
		await fireEvent.click(fold("Collapse commit"));

		await press("j");

		expect(focusedThread()).toHaveTextContent(ON_SECOND.text);
	});
});

describe("a commit whose threads are settled", () => {
	function hold(...threads: Thread[]): void {
		host.holds({ commits: ONE_ON_MAIN, threads });
	}

	it("starts folded", async () => {
		hold(done(ON_LINES), {
			...NOTE,
			state: "dismissed",
			allowed_transitions: ["open"],
		});

		await host.open();

		expect(fold("Expand commit")).toHaveAttribute("aria-expanded", "false");
		expect(screen.getByText(NOTE.text)).not.toBeVisible();
	});

	it("starts open while one of them still needs the user, its settled file folded", async () => {
		hold(done(ON_LINES), NOTE);

		await host.open();

		expect(screen.getByText(NOTE.text)).toBeVisible();
		expect(fold("Expand file")).toHaveAttribute("aria-expanded", "false");
	});

	it("unfolds from its bar", async () => {
		hold(done(NOTE));
		await host.open();

		await fireEvent.click(fold("Expand commit"));

		expect(screen.getByText(NOTE.text)).toBeVisible();
	});

	it("stays open when the last one settles in front of the reader", async () => {
		hold(NOTE);
		await host.open();

		hold(done(NOTE));
		await host.refresh();

		expect(fold("Collapse commit")).toHaveAttribute("aria-expanded", "true");
	});

	it("unfolds when one of them reopens", async () => {
		hold(done(NOTE));
		await host.open();

		hold(NOTE);
		await host.refresh();

		expect(screen.getByText(NOTE.text)).toBeVisible();
	});
});
