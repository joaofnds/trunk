import { beforeEach, describe, expect, it } from "vitest";
import { FakeMessageEditor } from "../../__tests__/helpers/fake-message-editor.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	FEATURE_TIP,
	MAIN_TIP,
} from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { aStopOf } from "../../__tests__/helpers/outcomes.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import CommitGraph from "./CommitGraph.svelte";

const MAIN_ROW = 0;
const FEATURE_ROW = 1;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
	host.seedCommits([MAIN_TIP, FEATURE_TIP]);
});

describe(CommitGraph, () => {
	describe("cherry-picking a commit", () => {
		it("reports no error when the pick stops on conflicts", async () => {
			host.seedResponse("cherry_pick", {
				kind: "stopped",
				operation: "cherry_pick",
				commit: FEATURE_TIP.oid,
			});
			openGraph();

			await host.chooseOnRow(FEATURE_ROW, "Cherry-pick");

			expect(errorsShown()).toEqual([]);
		});

		it("reports a pick that fails for another reason", async () => {
			host.refuses("cherry_pick", {
				code: "cherry_pick_error",
				message: "bad object",
			});
			openGraph();

			await host.chooseOnRow(FEATURE_ROW, "Cherry-pick");

			expect(errorsShown()).toEqual([
				"Could not cherry-pick the commit: bad object",
			]);
		});

		it("says why nothing was picked when HEAD already has the commit's changes", async () => {
			host.refuses("cherry_pick", {
				code: "cherry_pick_empty",
				message: "The previous cherry-pick is now empty",
			});
			openGraph();

			await host.chooseOnRow(FEATURE_ROW, "Cherry-pick");

			expect(toastsShown()).toEqual([
				{
					message: `HEAD already has the changes in ${FEATURE_TIP.short_oid} "${FEATURE_TIP.summary}", so there was nothing to cherry-pick.`,
					kind: "success",
				},
			]);
		});
	});

	describe("reverting a commit", () => {
		it("asks for the message, starting from the one Git proposes", async () => {
			const editor = new FakeMessageEditor(null);
			host.seedResponse("revert_commit_begin", {
				kind: "ready",
				message: "Revert default",
			});
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(MAIN_ROW, "Revert");

			expect(editor.opened).toEqual([
				{ message: "Revert default", title: "Revert Commit Message" },
			]);
		});

		it("commits the revert with the message the user wrote", async () => {
			const editor = new FakeMessageEditor("edited revert");
			host.seedResponse("revert_commit_begin", {
				kind: "ready",
				message: "Revert default",
			});
			host.seedResponse("revert_continue", { kind: "committed" });
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(MAIN_ROW, "Revert");

			expect(host.sent("revert_commit_begin")).toEqual([
				{ path: "/test/repo", oid: MAIN_TIP.oid },
			]);
			expect(host.sent("revert_continue")).toEqual([
				{ path: "/test/repo", message: "edited revert" },
			]);
		});

		it("commits nothing when the user cancels the message", async () => {
			const editor = new FakeMessageEditor(null);
			host.seedResponse("revert_commit_begin", {
				kind: "ready",
				message: "Revert default",
			});
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(MAIN_ROW, "Revert");

			expect(host.commands).not.toContain("revert_continue");
		});

		it("says why nothing was reverted when HEAD already undoes the commit", async () => {
			host.refuses("revert_commit_begin", {
				code: "revert_empty",
				message:
					"HEAD already undoes this commit's changes, so there was nothing to revert.",
			});
			openGraph();

			await host.chooseOnRow(FEATURE_ROW, "Revert");

			expect(toastsShown()).toEqual([
				{
					message: `HEAD already undoes the changes in ${FEATURE_TIP.short_oid} "${FEATURE_TIP.summary}", so there was nothing to revert.`,
					kind: "success",
				},
			]);
		});

		it("says the revert ended without a commit when nothing was left to commit", async () => {
			const editor = new FakeMessageEditor("edited revert");
			host.seedResponse("revert_commit_begin", {
				kind: "ready",
				message: "Revert default",
			});
			host.seedResponse("revert_continue", { kind: "skipped" });
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(MAIN_ROW, "Revert");

			expect(toastsShown()).toEqual([
				{
					message:
						"Nothing was left to commit, so the revert ended without a commit.",
					kind: "success",
				},
			]);
		});

		it("reports no error when the revert stops on conflicts", async () => {
			host.seedResponse("revert_commit_begin", {
				kind: "stopped",
				operation: "revert",
				commit: MAIN_TIP.oid,
			});
			openGraph();

			await host.chooseOnRow(MAIN_ROW, "Revert");

			expect(errorsShown()).toEqual([]);
		});
	});

	describe("merging a branch", () => {
		it("asks for the message, starting from the one Git proposes", async () => {
			const editor = new FakeMessageEditor(null);
			host.seedResponse("merge_branch_begin", {
				kind: "ready",
				message: "Merge default",
			});
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(FEATURE_ROW, "Merge feature into main");

			expect(editor.opened).toEqual([
				{ message: "Merge default", title: "Merge Commit Message" },
			]);
		});

		it("commits the merge with the message the user wrote", async () => {
			const editor = new FakeMessageEditor("edited merge");
			host.accepts("merge_continue");
			host.seedResponse("merge_branch_begin", {
				kind: "ready",
				message: "Merge default",
			});
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(FEATURE_ROW, "Merge feature into main");

			expect(host.sent("merge_branch_begin")).toEqual([
				{ path: "/test/repo", branch: "refs/heads/feature" },
			]);
			expect(host.sent("merge_continue")).toEqual([
				{ path: "/test/repo", message: "edited merge" },
			]);
		});

		it.each([
			{ outcome: "fast-forwards", begun: { kind: "fast_forwarded" } as const },
			{ outcome: "stops on conflicts", begun: aStopOf("merge") },
		])("asks for no message when the merge $outcome", async ({ begun }) => {
			const editor = new FakeMessageEditor("edited merge");
			host.seedResponse("merge_branch_begin", begun);
			openGraph({ onopenmessageeditor: editor.open });

			await host.chooseOnRow(FEATURE_ROW, "Merge feature into main");

			expect(editor.opened).toEqual([]);
			expect(host.commands).not.toContain("merge_continue");
		});
	});
});
