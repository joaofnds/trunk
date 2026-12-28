import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { findButton } from "../../__tests__/helpers/button-named.js";
import { makeRef } from "../../__tests__/helpers/factories.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	hoverPill,
	listedRefs,
	openGraphOnRefs,
} from "../../__tests__/helpers/graph/graph-refs.js";
import { StoredColumnWidths } from "../../__tests__/helpers/graph/stored-column-widths.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
	REMOTE_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { LANDED } from "../../__tests__/helpers/outcomes.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import CommitGraph from "./CommitGraph.svelte";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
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

			await fireEvent.dblClick(await findButton("origin/topic"));
			await repliesShown();

			expect(host.sent("checkout_remote_branch")).toEqual([
				{
					path: "/test/repo",
					remoteRef: "refs/remotes/origin/topic",
					editsInTheWay: "refuse",
				},
			]);
		});

		it("is the full name of the branch an interactive rebase previews", async () => {
			const previews: RebasePreviewTarget[] = [];
			openGraph({ onopenrebaseeditor: (target) => previews.push(target) });
			await host.openMenuOnPill("feature");

			host.contextMenu.choose("Interactive Rebase feature…");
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

		it("lists every ref of a commit that holds more than one", async () => {
			await openGraphOnRefs(host, MAIN, REMOTE);

			await hoverPill("main");

			expect(
				screen.getByRole("menu", { name: "Refs on this commit" }),
			).toBeInTheDocument();
			expect(listedRefs()).toEqual(["main", "origin/topic"]);
		});

		it("lists every ref where the column is too narrow to count them", async () => {
			new StoredColumnWidths(host).set({ ref: 1 });
			await openGraphOnRefs(host, MAIN, REMOTE);

			await hoverPill("main");

			expect(
				screen.queryByRole("button", { name: "main and 1 more" }),
			).not.toBeInTheDocument();
			expect(listedRefs()).toEqual(["main", "origin/topic"]);
		});

		it("opens nothing over a single ref whose name fits", async () => {
			await openGraphOnRefs(host, MAIN);

			await hoverPill("main");

			expect(screen.queryByRole("menu")).not.toBeInTheDocument();
		});

		it("checks out a listed branch on a double click", async () => {
			host.seedResponse("checkout_remote_branch", aBranchName("topic"));
			await openGraphOnRefs(host, MAIN, REMOTE);
			await hoverPill("main");

			await fireEvent.dblClick(
				screen.getByRole("menuitem", { name: "origin/topic" }),
			);
			await repliesShown();

			expect(host.sent("checkout_remote_branch")).toEqual([
				{
					path: "/test/repo",
					remoteRef: "refs/remotes/origin/topic",
					editsInTheWay: "refuse",
				},
			]);
		});

		it("opens a listed ref's own menu on a right click", async () => {
			await openGraphOnRefs(host, MAIN, REMOTE);
			await hoverPill("main");

			await host.openMenuOn(
				screen.getByRole("menuitem", { name: "origin/topic" }),
			);

			expect(host.menuLabels).toContain("Checkout origin/topic");
		});

		it("checks nothing out on a double click of a tag", async () => {
			await openGraphOnRefs(host, TAG);

			await fireEvent.dblClick(await findButton("v1.0.0"));
			await repliesShown();

			expect(
				host.commands.filter((command) => command.startsWith("checkout_")),
			).toEqual([]);
		});

		it("opens the commit's menu on a right click of HEAD, which no branch holds", async () => {
			const HEAD = makeRef({
				short_name: "HEAD",
				name: "HEAD",
				ref_type: "DetachedHead",
				is_head: true,
			});
			await openGraphOnRefs(host, HEAD);

			await host.openMenuOnPill("HEAD");

			expect(host.menuLabels).toContain("Create Branch…");
		});

		describe("whose name the column cut short", () => {
			beforeEach(async () => {
				await openGraphOnRefs(host, LONG);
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
					{
						path: "/test/repo",
						branchName: LONG.short_name,
						editsInTheWay: "refuse",
					},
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
});
