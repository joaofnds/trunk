import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { StagingHost } from "../../__tests__/helpers/staging-host.js";
import {
	filesListed,
	sectionOf,
} from "../../__tests__/helpers/staging-panel.js";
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

		expect(host.sent("get_status")).toEqual([{ path: "/my/repo" }]);
	});

	it("counts the changed files in a header of the shared height", async () => {
		await host.open();

		expect(
			screen.getByText("2 files changed").closest("div.h-bar"),
		).toBeVisible();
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

	it("counts each section's files in a muted badge set apart from the label's tracking", async () => {
		host.holds({
			unstaged: [makeFile("README.md"), makeFile("LICENSE")],
			staged: [makeFile("src/main.ts", "New")],
		});

		await host.open();

		const unstaged = within(sectionOf("unstaged")).getByText("2");
		expect(unstaged).toHaveClass("bg-surface-chip", "text-text-muted");
		expect(unstaged.closest(".tracking-widest")).toBeNull();
		expect(within(sectionOf("staged")).getByText("1")).toHaveClass(
			"text-text-muted",
		);
	});

	it("folds a section's files away when its header is clicked", async () => {
		await host.open();

		await press(/^Unstaged files/);

		expect(filesListed()).toEqual(["src/main.ts"]);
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

		const unstaged = sectionOf("unstaged").querySelector(".comment-badge-pill");
		expect(unstaged).toHaveTextContent("2");
		expect(unstaged).toHaveClass("tone-addressed");
		const staged = sectionOf("staged").querySelector(".comment-badge-pill");
		expect(staged).toHaveTextContent("1");
		expect(staged).toHaveClass("tone-done");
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
