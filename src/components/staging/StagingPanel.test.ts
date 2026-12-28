import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { commentPills } from "../../__tests__/helpers/comment-pills.js";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	filesListed,
	sectionOf,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import { toasts } from "../../lib/toast.svelte.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({
		unstaged: [makeFile("README.md")],
		staged: [makeFile("src/main.ts", "New")],
	});
});

describe(StagingPanel, () => {
	it("reads the status of its own repository", async () => {
		await host.open({ repoPath: "/my/repo" });

		expect(host.sent("get_status")).toEqual([
			{ path: "/my/repo", ignoreWhitespace: false },
		]);
	});

	it.each([
		[320, "2 files changed"],
		[319, "2 changed"],
	])(
		"counts the changed files in a header %i pixels wide",
		async (width, count) => {
			stubLayout({ width, height: 700 });

			await host.open();

			expect(screen.getByText(count)).toBeVisible();
		},
	);

	it("counts a file once that is staged in part", async () => {
		stubLayout({ width: 320, height: 700 });
		host.holds({
			unstaged: [makeFile("README.md"), makeFile("src/main.ts")],
			staged: [makeFile("src/main.ts")],
		});

		await host.open();

		expect(screen.getByText("2 files changed")).toBeVisible();
	});

	it("says a clean working tree has no changes, in place of counting none", async () => {
		host.holds({});

		await host.open({ currentBranch: "main" });

		expect(screen.getByText("No changes")).toBeVisible();
	});

	it("counts nothing until the status is here", async () => {
		const status = host.holdNextReply("get_status");

		await host.open({ currentBranch: "main" });
		await status.entered;

		expect(screen.queryByText(/chang/)).toBeNull();
		expect(screen.getByRole("button", { name: "main" })).toBeVisible();
	});

	it("names each section's list after the section", async () => {
		await host.open();

		const lists = screen.getAllByRole("listbox");

		expect(lists.map((list) => list.getAttribute("aria-label"))).toEqual([
			"Unstaged files",
			"Staged files",
		]);
	});

	it("draws the view switch as a small icon control", async () => {
		await host.open();

		expect(screen.getByRole("switch")).toHaveClass("w-control-sm");
	});

	it("copies the current branch when its chip is pressed", async () => {
		await host.open({ currentBranch: "feature/test" });

		await press("feature/test");

		expect(host.clipboard.text).toBe("feature/test");
	});

	it.each([
		["Stage all changes", "bg-success-bg"],
		["Discard all changes", "bg-danger-bg"],
		["Unstage all", "bg-warning-bg"],
	])("paints %s with %s", async (name, tone) => {
		await host.open();

		expect(screen.getByRole("button", { name })).toHaveClass(tone);
	});

	it("counts each section's files in a muted badge", async () => {
		host.holds({
			unstaged: [makeFile("README.md"), makeFile("LICENSE")],
			staged: [makeFile("src/main.ts", "New")],
		});

		await host.open();

		expect(within(sectionOf("unstaged")).getByText("2")).toHaveClass(
			"bg-surface-chip",
			"text-text-muted",
		);
		expect(within(sectionOf("staged")).getByText("1")).toHaveClass(
			"text-text-muted",
		);
	});

	it("folds a section's files away when its header is clicked", async () => {
		await host.open();

		await press(/^Unstaged files/);

		expect(filesListed()).toEqual(["src/main.ts"]);
	});

	it("rules a section off from the files above it", async () => {
		await host.open();

		expect(sectionOf("staged")).toHaveClass("shadow-hairline-top");
	});

	it("draws one rule between a folded section and the next", async () => {
		await host.open();

		await press(/^Unstaged files/);

		expect(sectionOf("staged")).not.toHaveClass("shadow-hairline-top");
	});

	it.each(["Stage all changes", "Discard all changes", "Unstage all"])(
		"keeps both sections open when %s is clicked",
		async (name) => {
			await host.open();

			await press(name);

			expect(filesListed()).toEqual(["README.md", "src/main.ts"]);
		},
	);

	it("counts the comments on each side of a file beside it, in their tone", async () => {
		await host.open({
			snapshots: {
				working_tree_snapshot: "working-tree",
				index_snapshot: "index",
			},
			commentTallies: new Map<string, ReviewTally>([
				["working-tree\0README.md", { addressed: 2 }],
				["index\0src/main.ts", { done: 1 }],
			]),
		});

		expect(commentPills(sectionOf("unstaged"))).toEqual(["2 addressed"]);
		expect(commentPills(sectionOf("staged"))).toEqual(["1 done"]);
	});

	it("says a bare repository has no working tree, in place of the commit form", async () => {
		host.refuses("get_status", {
			code: "git_bare_repo",
			message:
				"cannot status. This operation is not allowed against bare repositories.",
		});

		await host.open();

		expect(
			screen.getByText(
				"This is a bare repository. It has no working tree, so there are no changes to stage or commit.",
			),
		).toBeVisible();
		expect(screen.queryByRole("button", { name: "Commit" })).toBeNull();
		expect(toasts.items).toEqual([]);
	});
});
