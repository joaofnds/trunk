import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	COMMIT_A,
	currentFileThread,
	lineThread,
	ReviewPanelHost,
	resolutionOf,
} from "../../__tests__/helpers/review-panel-host.js";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

function linesButton(): HTMLElement {
	return screen.getByRole("button", { name: "Lines 10–12" });
}

describe("the lines a comment cites", () => {
	it("open in their diff", async () => {
		const jumps: string[] = [];
		host.holds({ threads: [lineThread("c1", "jump me")] });
		await host.open({ onJump: ({ id }) => jumps.push(id) });

		await fireEvent.click(linesButton());

		expect(jumps).toEqual(["c1"]);
	});

	it("open in the file as it is now for a comment made there", async () => {
		host.holds({ threads: [currentFileThread("cf", "on the file")] });

		await host.open();

		expect(screen.getByRole("button", { name: "Line 4" })).toBeEnabled();
	});

	it("are drawn as the diff's added, removed and unchanged lines", async () => {
		host.holds({
			threads: [
				{
					...lineThread("c1", "look at this"),
					cached_excerpt:
						" const ctx = 0;\n+const added = 1;\n-const removed = 2;",
				},
			],
		});

		const { container } = await host.open();

		const lineOf = (code: string) =>
			screen.getByText(code).closest(".diff-line");
		expect(lineOf("const added = 1;")).toHaveClass("diff-line-add");
		expect(lineOf("const removed = 2;")).toHaveClass("diff-line-del");
		expect(lineOf("const ctx = 0;")).toHaveClass("diff-line-context");
		// The marks sit in cells of their own, so copying the code leaves them out.
		expect(container.querySelectorAll(".diff-gutter")).toHaveLength(3);
	});
});

describe("a comment whose code is gone", () => {
	it.each([
		{ reason: "CommitGone" as const, says: "Commit gone" },
		{ reason: "LineOutOfRange" as const, says: "Line out of range" },
		{ reason: "FileGone" as const, says: "File gone" },
	])("says $says", async ({ reason, says }) => {
		host.holds({
			threads: [lineThread("c1", "review this line")],
			lost: { c1: reason },
		});

		await host.open();

		expect(screen.getByText(says)).toBeVisible();
	});

	it("says Code gone when it was on a file as it is now", async () => {
		host.holds({
			threads: [currentFileThread("cf", "review this line")],
			lost: { cf: "ContentGone" },
		});

		await host.open();

		expect(screen.getByText("Code gone")).toBeVisible();
	});

	it("can still be read, and its lines open nothing", async () => {
		host.holds({
			threads: [lineThread("c1", "stale note")],
			lost: { c1: "FileGone" },
		});

		await host.open();

		expect(screen.getByText("stale note")).toBeVisible();
		expect(linesButton()).toBeDisabled();
	});

	it("says so while it is folded too", async () => {
		host.holds({
			threads: [lineThread("c1", "stale note")],
			lost: { c1: "FileGone" },
		});
		await host.open();

		await fireEvent.click(
			screen.getByRole("button", { name: "Collapse thread" }),
		);

		expect(screen.getByRole("button", { name: "Expand thread" })).toBeVisible();
		expect(screen.getByText("File gone")).toBeVisible();
	});

	// The panel looks for the code as it opens, and again once it has read the review
	// afresh. Looking walks a blob for each comment, so the first can answer last.
	it("is told from the newest read when an older one answers last", async () => {
		host.holds({ threads: [lineThread("c1", "stale note")] });
		const older = host.holdNextReply("resolve_threads");
		const newer = host.holdNextReply("resolve_threads");
		await host.open();
		newer.release([resolutionOf("c1", "FileGone")]);
		await repliesShown();

		older.release([resolutionOf("c1", null)]);
		await repliesShown();

		expect(screen.getByText("File gone")).toBeVisible();
		expect(linesButton()).toBeDisabled();
	});
});

describe("the bar of a commit", () => {
	beforeEach(() => {
		host.holds({ threads: [lineThread("c1", "note")] });
	});

	it("goes to the commit from its summary", async () => {
		const jumps: string[] = [];
		await host.open({ onJumpToCommit: (oid) => jumps.push(oid) });

		await fireEvent.click(screen.getByLabelText("Jump to commit aaaaaaa"));

		expect(jumps).toEqual([COMMIT_A]);
	});

	it("copies the commit's full id from its short one", async () => {
		await host.open();

		await fireEvent.click(screen.getByRole("button", { name: "aaaaaaa" }));
		await repliesShown();

		expect(host.clipboard.text).toBe(COMMIT_A);
	});
});
