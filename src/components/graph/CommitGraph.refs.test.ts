import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeRef } from "../../__tests__/helpers/factories.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
	REMOTE_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { LANDED } from "../../__tests__/helpers/outcomes.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import type { RefLabel } from "../../lib/command-replies.js";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

function pill(label: string): Promise<HTMLElement> {
	return screen.findByRole("button", { name: label });
}

// git resolves a bare shorthand by trying refs/tags before refs/heads and
// refs/remotes, so a tag named `origin/topic` would capture every action aimed at
// the branch pill reading `origin/topic`. The full ref name leaves no choice.
describe("the ref an action names to Git", () => {
	const FEATURE_ROW = 1;

	beforeEach(() => {
		host.seedCommits([MAIN_TIP, FEATURE_TIP, REMOTE_TIP]);
	});

	it("is the full name of the branch a merge brings in", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });
		openGraph();
		await host.openMenuOnRow(FEATURE_ROW);

		host.contextMenu.choose("Merge feature into main");
		await repliesShown();

		expect(host.sent("merge_branch_begin")).toEqual([
			{ path: "/test/repo", branch: "refs/heads/feature" },
		]);
	});

	it("is the full name of the branch a rebase lands on", async () => {
		host.seedResponse("rebase_branch", LANDED);
		openGraph();
		await host.openMenuOnRow(FEATURE_ROW);

		host.contextMenu.choose("Rebase main onto feature");
		await repliesShown();

		expect(host.sent("rebase_branch")).toEqual([
			{ path: "/test/repo", ontoBranch: "refs/heads/feature" },
		]);
	});

	it("is the full name of the remote branch checked out", async () => {
		host.seedResponse("checkout_remote_branch", aBranchName("topic"));
		openGraph();

		await fireEvent.dblClick(await pill("origin/topic"));
		await repliesShown();

		expect(host.sent("checkout_remote_branch")).toEqual([
			{ path: "/test/repo", remoteRef: "refs/remotes/origin/topic" },
		]);
	});

	it("is the full name of the branch an interactive rebase previews", async () => {
		const previews: RebasePreviewTarget[] = [];
		openGraph({ onopenrebaseeditor: (target) => previews.push(target) });
		await host.openMenuOnPill("feature");

		host.contextMenu.choose("Interactive Rebase feature...");
		await repliesShown();

		expect(previews).toEqual([
			{ kind: "branch", refName: "refs/heads/feature" },
		]);
	});
});

describe("a ref pill under the pointer", () => {
	const [MAIN] = MAIN_TIP.refs;
	const [REMOTE] = REMOTE_TIP.refs;
	const TAG = makeRef({
		short_name: "v1.0.0",
		name: "refs/tags/v1.0.0",
		ref_type: "Tag",
	});
	const LONG = makeRef({
		short_name: "feature/a-name-far-too-long-for-the-column-it-sits-in",
	});

	async function openGraphOnRefs(...refs: readonly RefLabel[]): Promise<void> {
		host.seedCommits([{ ...MAIN_TIP, refs }]);
		openGraph();
		await screen.findAllByTestId("commit-row");
		await repliesShown();
	}

	async function hoverPill(label: string): Promise<void> {
		await fireEvent.mouseEnter(await pill(label));
	}

	function listedRefs(): (string | null)[] {
		return screen
			.getAllByRole("menuitem")
			.map((ref) => ref.getAttribute("aria-label"));
	}

	it("lists every ref of a commit that holds more than one", async () => {
		await openGraphOnRefs(MAIN, REMOTE);

		await hoverPill("main");

		expect(
			screen.getByRole("menu", { name: "Refs on this commit" }),
		).toBeInTheDocument();
		expect(listedRefs()).toEqual(["main", "origin/topic"]);
	});

	it("opens nothing over a single ref whose name fits", async () => {
		await openGraphOnRefs(MAIN);

		await hoverPill("main");

		expect(screen.queryByRole("menu")).not.toBeInTheDocument();
	});

	it("checks out a listed branch on a double click", async () => {
		host.seedResponse("checkout_remote_branch", aBranchName("topic"));
		await openGraphOnRefs(MAIN, REMOTE);
		await hoverPill("main");

		await fireEvent.dblClick(
			screen.getByRole("menuitem", { name: "origin/topic" }),
		);
		await repliesShown();

		expect(host.sent("checkout_remote_branch")).toEqual([
			{ path: "/test/repo", remoteRef: "refs/remotes/origin/topic" },
		]);
	});

	it("opens a listed ref's own menu on a right click", async () => {
		await openGraphOnRefs(MAIN, REMOTE);
		await hoverPill("main");

		await host.openMenuOn(
			screen.getByRole("menuitem", { name: "origin/topic" }),
		);

		expect(host.menuLabels).toContain("Checkout origin/topic");
	});

	it("checks nothing out on a double click of a tag", async () => {
		await openGraphOnRefs(TAG);

		await fireEvent.dblClick(await pill("v1.0.0"));
		await repliesShown();

		expect(
			host.commands.filter((command) => command.startsWith("checkout_")),
		).toEqual([]);
	});

	describe("whose name the column cut short", () => {
		beforeEach(async () => {
			await openGraphOnRefs(LONG);
			await hoverPill(LONG.short_name);
		});

		it("shows the whole name", () => {
			expect(
				screen.getByRole("menu", { name: "Full name of this ref" }),
			).toHaveTextContent(LONG.short_name);
		});

		it("checks the branch out on a double click of the whole name", async () => {
			host.accepts("checkout_branch");

			await fireEvent.dblClick(
				screen.getByRole("menuitem", { name: LONG.short_name }),
			);
			await repliesShown();

			expect(host.sent("checkout_branch")).toEqual([
				{ path: "/test/repo", branchName: LONG.short_name },
			]);
		});

		it("leaves keyboard focus on the list when the whole name is pressed", () => {
			screen.getByRole("menuitem", { name: LONG.short_name }).focus();

			expect(screen.getByRole("listbox")).toHaveFocus();
		});

		it("opens the ref's menu on a right click of the whole name", async () => {
			await host.openMenuOn(
				screen.getByRole("menuitem", { name: LONG.short_name }),
			);

			expect(host.menuLabels).toContain(`Checkout ${LONG.short_name}`);
		});
	});
});
