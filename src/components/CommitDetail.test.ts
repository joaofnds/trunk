import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { reportWidthOf } from "../__tests__/helpers/fake-resize-observer.js";
import { createFakeReviewComments } from "../__tests__/helpers/fake-review-comments.svelte.js";
import { aMarkup } from "../__tests__/helpers/markup.js";
import { aThread } from "../__tests__/helpers/thread-fixture.js";
import type {
	CommitDetail,
	DiffStat,
	FileDiff,
	Thread,
} from "../lib/command-replies.js";
import { BODY_CLAMP_LINES } from "../lib/commit-body-clamp.js";
import type { CommandName } from "../lib/invoke.js";
import { safeInvoke } from "../lib/invoke.js";
import type { ReviewTally } from "../lib/types.js";
import CommitDetailComponent from "./CommitDetail.svelte";

// Shared Tauri mock
import "../__tests__/helpers/tauri-mock";
import { uncountedReview } from "../__tests__/helpers/review-props.js";

vi.mock("../lib/toast.svelte.js", () => ({ showToast: vi.fn() }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

// Command-aware safeInvoke dispatcher, matching ReviewPanel.test.ts's pattern:
// the four migrated thread actions route through safeInvoke, so asserting on
// it exercises the real review-comment-actions.ts wiring instead of a mock on
// a module this project owns.
vi.mock("../lib/invoke.js", async () => {
	const actual =
		await vi.importActual<typeof import("../lib/invoke.js")>(
			"../lib/invoke.js",
		);
	return { ...actual, safeInvoke: vi.fn() };
});

const detail: CommitDetail = {
	oid: "abc123def456",
	short_oid: "abc123d",
	summary: "fix: null check",
	body: null,
	message: "fix: null check",
	author_name: "Test User",
	author_email: "test@test.com",
	author_timestamp: 1700000000,
	committer_name: "Test User",
	committer_email: "test@test.com",
	committer_timestamp: 1700000000,
	parent_oids: ["parent1abc"],
	is_stash: false,
};

const fileDiffs: FileDiff[] = [
	{
		path: "src/main.ts",
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	},
	{
		path: "src/lib/utils.ts",
		old_path: null,
		status: "Added",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	},
];

beforeEach(() => {
	vi.clearAllMocks();
});

describe("CommitDetail", () => {
	it("renders commit summary", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(screen.getByText("fix: null check")).toBeInTheDocument();
	});

	it("renders author name and email", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(screen.getByText("Test User")).toBeInTheDocument();
		expect(screen.getByText("test@test.com")).toBeInTheDocument();
	});

	it("renders parent OIDs", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		// parent_oids[0].slice(0,7) = "parent1"
		expect(screen.getByText("parent1")).toBeInTheDocument();
	});

	it("navigates to the parent when the parent chip is clicked", async () => {
		const onnavigate = vi.fn();
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
				onnavigate,
			},
		});

		await fireEvent.click(screen.getByText("parent1"));

		expect(onnavigate).toHaveBeenCalledWith("parent1abc");
	});

	describe("a merge", () => {
		const merge: CommitDetail = {
			...detail,
			parent_oids: ["first00aaa", "second0bbb", "third00ccc"],
		};

		function renderMerge(commitDetail = merge) {
			const oncompareparent = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					oncompareparent,
				},
			});
			return oncompareparent;
		}

		it("names the first parent its changes are against", () => {
			renderMerge();

			expect(
				screen.getByText("Changes against the first parent,"),
			).toHaveTextContent("Changes against the first parent, first00");
		});

		it("offers to compare it with each parent but the first", () => {
			renderMerge();

			expect(
				screen
					.getAllByRole("button", { name: /^Compare with/ })
					.map((button) => button.textContent?.trim()),
			).toEqual(["Compare with second0", "Compare with third00"]);
		});

		it("compares it with the parent a button names", async () => {
			const oncompareparent = renderMerge();

			await fireEvent.click(
				screen.getByRole("button", { name: "Compare with third00" }),
			);

			expect(oncompareparent).toHaveBeenCalledWith("third00ccc");
		});

		it("names no parent for a commit with one", () => {
			renderMerge(detail);

			expect(
				screen.queryByText("Changes against the first parent,"),
			).not.toBeInTheDocument();
		});

		it("names no parent for a stash, whose later parents hold what it saved", () => {
			renderMerge({ ...merge, is_stash: true });

			expect(
				screen.queryByText("Changes against the first parent,"),
			).not.toBeInTheDocument();
		});
	});

	describe("pager", () => {
		const nav = {
			index: 12,
			total: 340,
			hasMore: true,
			newerOid: "newerOid123",
			olderOid: "olderOid456",
			childOids: [],
		};

		it("shows the position readout with a + when hasMore", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
				},
			});
			expect(screen.getByText("12 / 340+")).toBeInTheDocument();
		});

		it("draws the pager and the close as small ghost icon controls", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
				},
			});

			for (const name of [
				"Go to newer commit",
				"Go to older commit",
				"Close commit detail",
			]) {
				expect(screen.getByLabelText(name)).toHaveClass(
					"w-control-sm",
					"bg-transparent",
				);
			}
		});

		it("sets the SHA in a plain badge", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
				},
			});

			expect(screen.getByTitle("Copy SHA")).toHaveClass(
				"bg-surface-chip",
				"font-mono",
				"font-medium",
				"text-text",
			);
		});

		it("navigates newer/older from the chevrons", async () => {
			const onnavigate = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
					onnavigate,
				},
			});

			await fireEvent.click(screen.getByLabelText("Go to newer commit"));
			expect(onnavigate).toHaveBeenCalledWith("newerOid123");

			await fireEvent.click(screen.getByLabelText("Go to older commit"));
			expect(onnavigate).toHaveBeenCalledWith("olderOid456");
		});

		it("steps older on j and newer on k", async () => {
			const onnavigate = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
					onnavigate,
				},
			});

			await fireEvent.keyDown(window, { key: "j" });
			expect(onnavigate).toHaveBeenCalledWith("olderOid456");

			await fireEvent.keyDown(window, { key: "k" });
			expect(onnavigate).toHaveBeenCalledWith("newerOid123");
		});

		it("leaves j and k to the review panel while it claims them", async () => {
			const onnavigate = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
					onnavigate,
					pagerKeys: false,
				},
			});

			await fireEvent.keyDown(window, { key: "j" });
			await fireEvent.keyDown(window, { key: "k" });

			expect(onnavigate).not.toHaveBeenCalled();
		});

		it.each([
			{ name: "Cmd+J", key: "j", metaKey: true },
			{ name: "Cmd+K", key: "k", metaKey: true },
			{ name: "Ctrl+J", key: "j", ctrlKey: true },
			{ name: "Alt+K", key: "k", altKey: true },
		])("leaves navigation alone on $name", async ({ name: _, ...init }) => {
			const onnavigate = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav,
					onnavigate,
				},
			});

			await fireEvent.keyDown(window, init);

			expect(onnavigate).not.toHaveBeenCalled();
		});

		it("disables the newer chevron at the top of history", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav: { ...nav, newerOid: null },
				},
			});
			expect(screen.getByLabelText("Go to newer commit")).toBeDisabled();
		});

		it("renders child chips that navigate", async () => {
			const onnavigate = vi.fn();
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					nav: { ...nav, childOids: ["childOid789"] },
					onnavigate,
				},
			});

			await fireEvent.click(screen.getByText("childOi"));
			expect(onnavigate).toHaveBeenCalledWith("childOid789");
		});
	});

	it("renders short oid in toolbar", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(screen.getByTitle("Copy SHA")).toHaveTextContent("abc123d");
	});

	it("renders file count", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(screen.getByText("2 files changed")).toBeInTheDocument();
	});

	it("marks the open file in the file list", () => {
		const open = fileDiffs[1].path;
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: open,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});

		expect(screen.getByRole("option", { selected: true })).toHaveAttribute(
			"data-path",
			open,
		);
	});

	describe("stats bar", () => {
		const stat: DiffStat = { insertions: 12, deletions: 3, files_changed: 2 };

		it("shows the stat's insertions and deletions before any file's hunks have loaded", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					stat,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
			expect(screen.getByText("+12")).toBeInTheDocument();
			expect(screen.getByText("−3")).toBeInTheDocument();
		});

		it("shows nothing for insertions and deletions while the stat has not loaded yet", () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
			expect(screen.queryByText(/^\+/)).not.toBeInTheDocument();
			expect(screen.queryByText(/^−/)).not.toBeInTheDocument();
		});

		it("does not change when a file's hunks load", async () => {
			const { rerender } = render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					stat,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
			expect(screen.getByText("+12")).toBeInTheDocument();

			const loadedFileDiffs: FileDiff[] = [
				{
					...fileDiffs[0],
					hunks: [
						{
							header: "@@ -1,3 +1,5 @@",
							old_start: 1,
							old_lines: 3,
							new_start: 1,
							new_lines: 5,
							lines: [
								{
									origin: "Add",
									content: "new line\n",
									old_lineno: null,
									new_lineno: 2,
									spans: [],
									pairing: { kind: "unknown" },
								},
							],
						},
					],
				},
				fileDiffs[1],
			];
			await rerender({
				commitDetail: detail,
				stat,
				fileDiffs: loadedFileDiffs,
			});

			expect(screen.getByText("+12")).toBeInTheDocument();
			expect(screen.getByText("−3")).toBeInTheDocument();
		});

		it("reports a nonzero files-changed count for a commit whose only change is binary", () => {
			const binaryFileDiffs: FileDiff[] = [
				{
					path: "assets/blob.bin",
					old_path: null,
					status: "Modified",
					is_binary: true,
					old_size: null,
					new_size: null,
					old_id: null,
					new_id: null,
					hunks: [],
				},
			];
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					stat: { insertions: 0, deletions: 0, files_changed: 1 },
					fileDiffs: binaryFileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
			expect(screen.getByText("1 file changed")).toBeInTheDocument();
			expect(screen.queryByText("+0")).not.toBeInTheDocument();
			expect(screen.queryByText("−0")).not.toBeInTheDocument();
		});

		it("counts a rename as one changed file, consistent with the compare panel", () => {
			const renameFileDiffs: FileDiff[] = [
				{
					path: "code/math-util.ts",
					old_path: "code/util.ts",
					status: "Renamed",
					is_binary: false,
					old_size: null,
					new_size: null,
					old_id: null,
					new_id: null,
					hunks: [],
				},
			];
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					stat: { insertions: 1, deletions: 1, files_changed: 1 },
					fileDiffs: renameFileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
			expect(screen.getByText("1 file changed")).toBeInTheDocument();
		});
	});

	it("calls onclose when close button clicked", async () => {
		const onclose = vi.fn();
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose,
			},
		});
		const closeBtn = screen.getByLabelText("Close commit detail");
		await fireEvent.click(closeBtn);
		expect(onclose).toHaveBeenCalledOnce();
	});

	describe("clicking a SHA", () => {
		beforeEach(() => {
			vi.mocked(writeText).mockClear();
			vi.mocked(writeText).mockResolvedValue(undefined);
		});

		it("copies the full commit oid from the toolbar SHA", async () => {
			render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});

			await fireEvent.click(screen.getByText("abc123d"));

			expect(vi.mocked(writeText)).toHaveBeenCalledWith("abc123def456");
		});
	});

	it("renders commit body when present", () => {
		const detailWithBody: CommitDetail = {
			...detail,
			body: "This fixes a null pointer issue in the parser.",
		};
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detailWithBody,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(
			screen.getByText("This fixes a null pointer issue in the parser."),
		).toBeInTheDocument();
	});

	it("makes the commit summary selectable", () => {
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detail,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(screen.getByText("fix: null check")).toHaveClass("select-text");
	});

	it("makes the commit body selectable", () => {
		const detailWithBody: CommitDetail = {
			...detail,
			body: "This fixes a null pointer issue in the parser.",
		};
		render(CommitDetailComponent, {
			props: {
				...uncountedReview(),
				commitDetail: detailWithBody,
				fileDiffs,
				selectedFile: null,
				onfileselect: vi.fn(),
				onclose: vi.fn(),
			},
		});
		expect(
			screen.getByText("This fixes a null pointer issue in the parser."),
		).toHaveClass("select-text");
	});

	// A long body used to push the file list arbitrarily far down the panel's one
	// scroller, so the files a reader opened the commit for sat below the fold
	// (TRUNK-140).
	describe("long commit bodies", () => {
		const longBody = Array.from(
			{ length: BODY_CLAMP_LINES + 5 },
			(_, i) => `body line ${i}`,
		).join("\n");

		function renderWithBody(body: string | null) {
			return render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: { ...detail, body },
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
				},
			});
		}

		it("folds a wrapped paragraph at narrow widths and unfolds it when it fits", async () => {
			const paragraph = "Review the queued changes before proceeding. "
				.repeat(12)
				.trim();
			const layout = reportWidthOf(
				(target) => target.textContent === paragraph,
				600,
			);
			onTestFinished(() => {
				vi.unstubAllGlobals();
			});
			renderWithBody(paragraph);
			screen.getByText(paragraph).style.lineHeight = "18px";

			layout.resize(176, 24 * 18);
			expect(
				await screen.findByRole("button", { name: "Show more" }),
			).toBeVisible();

			layout.resize(600, 7 * 18);
			await waitFor(() => {
				expect(screen.queryByRole("button", { name: "Show more" })).toBeNull();
				expect(screen.getByTestId("commit-body")).toHaveAttribute(
					"data-clamped",
					"false",
				);
			});
		});

		it("finds literal occurrences across subject and collapsed body, then returns to the message", async () => {
			const scrolled: Element[] = [];
			const previousScroll = Element.prototype.scrollIntoView;
			Element.prototype.scrollIntoView = function () {
				scrolled.push(this);
			};
			onTestFinished(() => {
				Element.prototype.scrollIntoView = previousScroll;
			});
			const body =
				Array.from({ length: BODY_CLAMP_LINES + 1 }, () => "line").join("\n") +
				"\nNULL check";
			renderWithBody(body);
			await fireEvent.click(
				screen.getByRole("button", { name: "Find in commit message" }),
			);
			const field = screen.getByRole("textbox", {
				name: "Find in commit message…",
			});
			await fireEvent.input(field, { target: { value: "null" } });
			expect(screen.getByText("1 of 2")).toBeVisible();
			await fireEvent.keyDown(field, { key: "Enter" });
			expect(screen.getByText("2 of 2")).toBeVisible();
			const bodyNode = screen.getByTestId("commit-body");
			expect(bodyNode.querySelector("mark")).toHaveTextContent("NULL");
			expect(scrolled.at(-1)).toBe(bodyNode.querySelector("mark"));
			expect(bodyNode).toHaveAttribute("data-clamped", "false");
			await fireEvent.keyDown(field, { key: "Escape" });
			expect(bodyNode.querySelector("mark")).toBeNull();
			expect(bodyNode).toHaveAttribute("data-clamped", "true");
			expect(
				screen.getByRole("region", { name: "Commit message" }),
			).toHaveFocus();
		});

		it("clamps a body past the limit and offers to show the rest", () => {
			renderWithBody(longBody);
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"true",
			);
			expect(
				screen.getByRole("button", { name: /show more/i }),
			).toBeInTheDocument();
		});

		it("leaves a body within the limit unclamped and offers no control", () => {
			renderWithBody("short enough to read in place");
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"false",
			);
			expect(screen.queryByRole("button", { name: /show more/i })).toBeNull();
		});

		it("renders no body block and no control when there is no body", () => {
			renderWithBody(null);
			expect(screen.queryByTestId("commit-body")).toBeNull();
			expect(screen.queryByRole("button", { name: /show more/i })).toBeNull();
		});

		it("shows the whole body once expanded, and clamps again on show less", async () => {
			renderWithBody(longBody);

			await fireEvent.click(screen.getByRole("button", { name: /show more/i }));
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"false",
			);

			await fireEvent.click(screen.getByRole("button", { name: /show less/i }));
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"true",
			);
		});

		// An inner scroller here would be an inline scroll area inside the panel's
		// own scroller, which readers skip past. The clamp hides the overflow
		// instead.
		it("never gives the body its own scrollbar", () => {
			renderWithBody(longBody);
			expect(screen.getByTestId("commit-body").style.overflowY).not.toBe(
				"auto",
			);
			expect(screen.getByTestId("commit-body").style.overflowY).not.toBe(
				"scroll",
			);
		});

		it("keeps the files-changed header rendered above the fold while clamped", () => {
			renderWithBody(longBody);
			const body = screen.getByTestId("commit-body");
			const header = screen.getByText("2 files changed");
			// The clamp is what bounds the body's contribution to the panel height;
			// with it applied the header is a sibling below a bounded block rather
			// than below an unbounded one.
			expect(body).toHaveAttribute("data-clamped", "true");
			expect(
				body.compareDocumentPosition(header) & Node.DOCUMENT_POSITION_FOLLOWING,
			).toBeTruthy();
		});

		it("re-clamps when a different commit is selected", async () => {
			const { rerender } = renderWithBody(longBody);

			await fireEvent.click(screen.getByRole("button", { name: /show more/i }));
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"false",
			);

			await rerender({
				commitDetail: {
					...detail,
					oid: "othercommitoid",
					short_oid: "otherco",
					body: longBody,
				},
			});
			expect(screen.getByTestId("commit-body")).toHaveAttribute(
				"data-clamped",
				"true",
			);
		});
	});

	describe("commit note thread actions", () => {
		const note = aThread({
			id: "note-1",
			text: "left on the whole commit",
			commit_oid: detail.oid,
		});

		function calledCommands(): string[] {
			return vi.mocked(safeInvoke).mock.calls.map((c) => c[0] as string);
		}

		function callArgs(cmd: CommandName): Record<string, unknown> | undefined {
			const call = vi.mocked(safeInvoke).mock.calls.find((c) => c[0] === cmd);
			return call?.[1] as Record<string, unknown> | undefined;
		}

		function renderWithThreads(threads: Thread[]) {
			const reviewComments = createFakeReviewComments();
			reviewComments.seed({ threads });
			reviewComments.refresh();
			return render(CommitDetailComponent, {
				props: {
					...uncountedReview(),
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					repoPath: "/repo",
					reviewComments,
				},
			});
		}

		it("forwards an explicit filtered file badge and note population", async () => {
			const doneNote = aThread({
				...note,
				id: "done-note",
				text: "completed note",
				state: "done",
			});
			const reviewComments = createFakeReviewComments();
			reviewComments.seed({ threads: [note, doneNote] });
			await reviewComments.refresh();

			render(CommitDetailComponent, {
				props: {
					commitDetail: detail,
					fileDiffs,
					selectedFile: null,
					onfileselect: vi.fn(),
					onclose: vi.fn(),
					repoPath: "/repo",
					reviewComments,
					reviewFilter: { states: ["done"], stale: true },
					commentCounts: new Map([[`${detail.oid}\0${fileDiffs[0].path}`, 2]]),
					commentTallies: new Map<string, ReviewTally>([
						[`${detail.oid}\0${fileDiffs[0].path}`, { done: 2 }],
					]),
				},
			});

			const badge = screen.getByLabelText("2 review comments");
			expect(badge.querySelector(".comment-badge-pill")).toHaveClass(
				"tone-done",
			);
			expect(screen.getByText("completed note")).toBeVisible();
			expect(
				screen.getByText("left on the whole commit").closest("li"),
			).toHaveStyle({ display: "none" });
		});

		it("files a note composed here against the full commit oid, not the abbreviation", async () => {
			renderWithThreads([]);

			await fireEvent.click(screen.getByText("Add note"));
			await fireEvent.input(
				screen.getByPlaceholderText("Leave a note on this commit…"),
				{ target: { value: "on the whole commit" } },
			);
			await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

			expect(callArgs("add_commit_thread")).toEqual({
				path: "/repo",
				commitOid: detail.oid,
				text: "on the whole commit",
				delivery: "send",
			});
		});

		it("submits a note reply via add_reply with the repo path", async () => {
			renderWithThreads([note]);

			const textarea = screen.getByLabelText("Reply") as HTMLTextAreaElement;
			await fireEvent.input(textarea, { target: { value: "reply text" } });
			await fireEvent.keyDown(textarea, { key: "Enter", metaKey: true });

			expect(calledCommands()).toContain("add_reply");
			expect(callArgs("add_reply")).toEqual({
				path: "/repo",
				threadId: "note-1",
				text: "reply text",
				delivery: "send",
			});
		});

		it("changes a note's state via set_thread_state with the repo path", async () => {
			renderWithThreads([note]);

			await fireEvent.click(screen.getByText("Mark done"));

			expect(calledCommands()).toContain("set_thread_state");
			expect(callArgs("set_thread_state")).toEqual({
				path: "/repo",
				id: "note-1",
				next: "done",
			});
		});

		it("edits a note reply via edit_reply with the repo path", async () => {
			const withReply = aThread({
				...note,
				replies: [
					{
						id: "reply-1",
						text: "original",
						text_html: aMarkup(""),
						channel: "human",
						created_at: 1_000,
						pending: false,
						seen: true,
					},
				],
			});
			renderWithThreads([withReply]);

			await fireEvent.click(screen.getByRole("button", { name: "Edit reply" }));
			const textarea = screen.getByRole("textbox", {
				name: "Edit reply",
			}) as HTMLTextAreaElement;
			await fireEvent.input(textarea, { target: { value: "corrected" } });
			await fireEvent.click(screen.getByText("Save"));

			expect(calledCommands()).toContain("edit_reply");
			expect(callArgs("edit_reply")).toEqual({
				path: "/repo",
				id: "reply-1",
				text: "corrected",
			});
		});

		it("deletes a note reply via delete_reply with the repo path (no confirmation, commit notes are confirmDelete=false)", async () => {
			const withReply = aThread({
				...note,
				replies: [
					{
						id: "reply-1",
						text: "original",
						text_html: aMarkup(""),
						channel: "human",
						created_at: 1_000,
						pending: false,
						seen: true,
					},
				],
			});
			renderWithThreads([withReply]);

			await fireEvent.click(
				screen.getByRole("button", { name: "Delete reply" }),
			);

			expect(calledCommands()).toContain("delete_reply");
			expect(callArgs("delete_reply")).toEqual({
				path: "/repo",
				id: "reply-1",
			});
		});
	});
});
