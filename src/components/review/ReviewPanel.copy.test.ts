import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { FIXTURE_REVIEW_ID } from "../../__tests__/helpers/review-fixture.js";
import { aReplyId } from "../../__tests__/helpers/review-ids.js";
import {
	commitThread,
	currentFileThread,
	done,
	lineThread,
	NEEDS_ME,
	ReviewPanelHost,
	SETTLED,
} from "../../__tests__/helpers/review-panel-host.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";

const OPEN = lineThread("c1", "look here");
const DONE = done(commitThread("c2", ""));

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ threads: [OPEN, DONE] });
	host.seedResponse("generate_review_doc", "the doc");
});

function copyButton(): HTMLElement {
	return screen.getByRole("button", { name: /^Copy \d+ (?:shown )?threads?$/ });
}

async function copy(): Promise<void> {
	await fireEvent.click(copyButton());
	await repliesShown();
}

describe("Copy", () => {
	it("copies the doc of every thread the panel shows", async () => {
		await host.open();

		await copy();

		expect(host.sent("generate_review_doc")).toEqual([
			{
				path: "/repo",
				reviewId: FIXTURE_REVIEW_ID,
				threadIds: ["c1", "c2"],
			},
		]);
		expect(host.clipboard.text).toBe("the doc");
	});

	it("says how many threads it copied", async () => {
		await host.open();

		await copy();

		expect(toastsShown()).toEqual([
			{
				message: `Copied 2 threads from ${FIXTURE_REVIEW_ID} as an agent prompt`,
				kind: "success",
			},
		]);
	});

	it.each([
		{ view: "the threads that need the user", filter: NEEDS_ME, copied: "c1" },
		{ view: "the settled threads", filter: SETTLED, copied: "c2" },
	])("copies $view alone when only they show", async ({ filter, copied }) => {
		await host.open({ threadFilter: filter });

		await copy();

		expect(host.sent("generate_review_doc")).toMatchObject([
			{ threadIds: [copied] },
		]);
	});

	it("is disabled while no thread shows, and says why", async () => {
		host.holds({ threads: [OPEN] });

		await host.open({ threadFilter: SETTLED });

		await fireEvent.click(copyButton());

		expect(copyButton()).toHaveAttribute("aria-disabled", "true");
		expect(copyButton()).toHaveAttribute(
			"data-tooltip",
			"No threads shown to copy",
		);
		expect(host.clipboard.text).toBeNull();
	});

	it("says why the clipboard refused the copy", async () => {
		host.clipboard.refuseWrites("plugin disabled");
		await host.open();

		await copy();

		expect(toastsShown()).toEqual([
			{ message: "Failed to copy: plugin disabled", kind: "error" },
		]);
	});

	it("says why the doc could not be written", async () => {
		host.refuses("generate_review_doc", {
			code: "no_threads",
			message: "No comments to include",
		});
		await host.open();

		await copy();

		expect(errorsShown()).toEqual(["Failed to copy: No comments to include"]);
	});
});

describe("a text filter over the threads", () => {
	function field(): HTMLElement {
		return screen.getByRole("textbox", { name: "Filter threads" });
	}

	async function filterBy(text: string): Promise<void> {
		await fireEvent.input(field(), { target: { value: text } });
	}

	async function openWithFilter(
		props: Parameters<ReviewPanelHost["open"]>[0] = {},
	): Promise<void> {
		await host.open(props);
		await fireEvent.click(
			screen.getByRole("button", { name: "Filter threads" }),
		);
	}

	it("opens with the focus in it on /", async () => {
		await host.open();
		const panel = screen.getByRole("region", { name: "Review threads" });
		panel.focus();

		await fireEvent.keyDown(panel, { key: "/" });

		expect(field()).toHaveFocus();
	});

	describe("over a thread with more replies than it shows", () => {
		const EARLY = '[data-thread-entry="r0"]';

		beforeEach(async () => {
			const replies = ["checkpoints", "later", "context", "more", "latest"].map(
				(text, i) => aReply({ id: aReplyId(`r${i}`), text, created_at: i }),
			);
			host.holds({
				threads: [
					{ ...DONE, replies },
					{ ...OPEN, text: "checkpoints" },
				],
			});
			await openWithFilter({ threadFilter: SETTLED });
		});

		it("unfolds an earlier reply that matches, whatever its case", async () => {
			await filterBy("CHECKPOINT");

			expect(document.querySelector(EARLY)).toBeVisible();
		});

		it("folds the reply again on Escape", async () => {
			await filterBy("CHECKPOINT");

			await fireEvent.keyDown(field(), { key: "Escape" });

			expect(document.querySelector(EARLY)).toBeNull();
		});

		it("copies the matches of the pressed preset alone", async () => {
			await filterBy("CHECKPOINT");

			await copy();

			expect(host.sent("generate_review_doc")).toMatchObject([
				{ threadIds: ["c2"] },
			]);
		});
	});

	it("leaves nothing to copy once the commit of its matches is folded", async () => {
		host.holds({ threads: [OPEN] });
		await openWithFilter();
		await filterBy("look");

		await fireEvent.click(
			screen.getByRole("button", { name: "Collapse commit" }),
		);

		expect(
			screen.getByRole("button", { name: "Copy 0 shown threads" }),
		).toHaveAccessibleDescription("No threads shown to copy");
	});

	it("matches the paths of files in diffs and as they are now", async () => {
		host.holds({
			threads: [OPEN, currentFileThread("cf", "track this"), DONE],
		});
		await openWithFilter();

		await filterBy("SRC/");

		expect(
			screen.getByRole("button", { name: "Copy 2 shown threads" }),
		).toBeVisible();
	});

	it("says when nothing matches", async () => {
		await openWithFilter();

		await filterBy("missing.file");

		expect(screen.getByText("No threads match this filter.")).toBeVisible();
	});

	it("leaves the pressed preset as it was when it is cleared", async () => {
		await openWithFilter({ threadFilter: NEEDS_ME });
		await filterBy("missing.file");

		await fireEvent.click(
			screen.getByRole("button", { name: "Clear text filter" }),
		);

		expect(field()).toHaveValue("");
		expect(screen.getByRole("button", { name: /Needs me/ })).toHaveAttribute(
			"aria-pressed",
			"true",
		);
	});
});
