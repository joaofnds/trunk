import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import type { GraphCommit } from "../../lib/command-replies.js";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe("an interactive rebase in a commit's menu", () => {
	it("is offered on a commit in HEAD's history", async () => {
		host.seedCommits([MAIN_TIP, { ...FEATURE_TIP, in_head_chain: true }]);
		openGraph();

		await host.openMenuOnRow(1);

		expect(host.contextMenu.items()).toContainEqual({
			label: "Interactive Rebase...",
			enabled: true,
		});
	});

	it("is refused on a commit outside HEAD's history", async () => {
		host.seedCommits([MAIN_TIP, { ...FEATURE_TIP, in_head_chain: false }]);
		openGraph();

		await host.openMenuOnRow(1);

		expect(host.contextMenu.items()).toContainEqual({
			label: "Interactive Rebase...",
			enabled: false,
		});
	});
});

describe("a stash's menu", () => {
	it("opens when the list of stashes could not be read", async () => {
		host.refuses("list_stashes", { code: "io_error", message: "not ready" });
		host.seedCommits([{ ...FEATURE_TIP, is_stash: true }, MAIN_TIP]);
		openGraph();

		await host.openMenuOnRow(0);

		expect(host.contextMenu.items()).toContainEqual(
			expect.objectContaining({ label: "Pop" }),
		);
	});
});

describe("a fast-forward in a commit's menu", () => {
	it("is offered on a commit that descends from HEAD", async () => {
		const child = { ...FEATURE_TIP, parent_oids: [MAIN_TIP.oid] };
		host.seedCommits([child, MAIN_TIP]);
		openGraph();

		await host.openMenuOnRow(0);

		expect(host.contextMenu.items()).toContainEqual({
			label: "Fast-forward main to here",
			enabled: true,
		});
	});

	it("is refused on a commit HEAD cannot reach forward", async () => {
		host.seedCommits([MAIN_TIP, FEATURE_TIP]);
		openGraph();

		await host.openMenuOnRow(1);

		expect(host.contextMenu.items()).toContainEqual({
			label: "Fast-forward main to here",
			enabled: false,
		});
	});
});

describe("resetting to a commit", () => {
	const OLDER = makeCommit({
		oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
		short_oid: "bbb222b",
		summary: "older work",
	});
	const DETACHED_TIP = makeCommit({ oid: MAIN_TIP.oid, is_head: true });

	/** What the user is asked before the branch of `commits` moves to the second one. */
	async function questionBefore(
		mode: "Soft" | "Mixed" | "Hard",
		commits: readonly GraphCommit[],
		headBranch: string | null = null,
	): Promise<string> {
		host.seedCommits(commits);
		openGraph({ headBranch });
		await host.openMenuOnRow(1);
		host.contextMenu.choose(mode);
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));

		return host.dialog.questions[0];
	}

	it("names the branch it moves and the commit it moves it to", async () => {
		const question = await questionBefore("Hard", [MAIN_TIP, OLDER]);

		expect(question).toMatch(/^Reset main to bbb222b "older work"\?/);
	});

	// The target need not be an ancestor, so the warning says what the branch
	// ends up holding rather than which commits come after the target.
	it("warns that a hard reset leaves the branch with the target's history", async () => {
		const question = await questionBefore("Hard", [MAIN_TIP, OLDER]);

		expect(question).toContain("leaves main with only the history of bbb222b.");
	});

	it("warns that a hard reset deletes new files that were only staged", async () => {
		const question = await questionBefore("Hard", [MAIN_TIP, OLDER]);

		expect(question).toContain(
			"Hard reset discards your uncommitted changes to tracked files and deletes new files you staged but never committed. Neither can be recovered. Untracked files stay.",
		);
	});

	it("says a soft reset leaves unstaged changes unstaged", async () => {
		const question = await questionBefore("Soft", [MAIN_TIP, OLDER]);

		expect(question).toContain(
			"Soft reset keeps your files as they are. The difference from bbb222b shows as staged, and unstaged changes stay unstaged.",
		);
	});

	it("names the checked-out branch even when its tip is not among the loaded rows", async () => {
		const question = await questionBefore(
			"Mixed",
			[FEATURE_TIP, OLDER],
			"main",
		);

		expect(question).toMatch(/^Reset main to bbb222b "older work"\?/);
	});

	it("names HEAD as what moves when no branch is checked out", async () => {
		const question = await questionBefore("Soft", [DETACHED_TIP, OLDER]);

		expect(question).toMatch(/^Reset HEAD to bbb222b "older work"\?/);
	});

	it("names the branch the loaded history shows checked out when the branch list has not caught up", async () => {
		const question = await questionBefore(
			"Mixed",
			[MAIN_TIP, OLDER],
			"feature",
		);

		expect(question).toMatch(/^Reset main to bbb222b/);
	});

	it("names HEAD when the loaded history shows it detached and the branch list has not caught up", async () => {
		const question = await questionBefore(
			"Mixed",
			[DETACHED_TIP, OLDER],
			"main",
		);

		expect(question).toMatch(/^Reset HEAD to bbb222b/);
	});

	it("shows line breaks and direction controls in the branch and summary as marks", async () => {
		const head = makeCommit({
			oid: MAIN_TIP.oid,
			is_head: true,
			refs: [makeRef({ short_name: "ma\u202Ein", is_head: true })],
		});
		const target = { ...OLDER, summary: "older\u2028work" };

		const question = await questionBefore("Mixed", [head, target]);

		expect(question).toMatch(
			/^Reset ma\uFFFDin to bbb222b "older\uFFFDwork"\?/,
		);
	});
});

describe("copying a commit's message", () => {
	it("copies the message as written, where the summary joined its lines", async () => {
		host.seedCommits([
			{ ...MAIN_TIP, summary: "Fix the parser for empty rows" },
		]);
		host.seedResponse(
			"get_commit_detail",
			aCommitDetail({
				message: "Fix the parser\nfor empty rows\n\n  It dropped them.\n",
			}),
		);
		openGraph();
		await host.openMenuOnRow(0);

		host.contextMenu.choose("Copy Message");

		await waitFor(() =>
			expect(host.clipboard.text).toBe(
				"Fix the parser\nfor empty rows\n\n  It dropped them.",
			),
		);
	});
});

describe("a right click", () => {
	beforeEach(async () => {
		openGraph();
		await screen.findAllByTestId("commit-row");
		await repliesShown();
	});

	function columnsOffered(): string[] {
		return host.menuLabels.filter(
			(label) => host.contextMenu.checked(label) !== undefined,
		);
	}

	function headerBar(): Element {
		const bar = screen.getByTestId("column-header").parentElement;
		if (!bar) throw new Error("the column header has no bar around it");

		return bar;
	}

	it("on the column header offers the columns, in place of the native menu", async () => {
		const unhandled = await fireEvent.contextMenu(screen.getByText("Author"));
		await waitFor(() => expect(host.contextMenu.items()).not.toEqual([]));

		expect(unhandled).toBe(false);
		expect(columnsOffered()).toEqual([
			"Branch/Tag",
			"Graph",
			"Message",
			"Diff",
			"Author",
			"Date",
			"SHA",
		]);
	});

	it("on the header bar's own padding offers the columns", async () => {
		await host.openMenuOn(headerBar());

		expect(columnsOffered()).toHaveLength(7);
	});

	it("on a commit offers no columns", async () => {
		await host.openMenuOnRow(1);

		expect(columnsOffered()).toEqual([]);
	});
});
