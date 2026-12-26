import { beforeEach, describe, expect, it } from "vitest";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { emptyUndoHistory } from "../../__tests__/helpers/undo-history.js";
import type { DeletedBranch } from "../command-replies.js";
import { TrunkError } from "../trunk-error.js";
import { deleteBranch, deletePrompt } from "./branch-delete.js";
import { takeDeletion } from "./undo-redo.svelte.js";

const PATH = "/work/wt";

const DELETED: DeletedBranch = {
	deletion: 1,
	name: aBranchName("topic"),
	tip: "5f3c2a1b9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b",
	head_oid: "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
};

describe("deletePrompt", () => {
	it("asks the plain question when no worktree holds the branch", () => {
		expect(deletePrompt(aBranchName("topic"), { kind: "not_held" }, 0)).toEqual(
			{
				kind: "ask",
				message: "Delete branch 'topic'?",
			},
		);
	});

	it.each([
		[
			1,
			"Delete branch 'topic' with the 1 commit no other branch or tag contains?",
		],
		[
			3,
			"Delete branch 'topic' with the 3 commits no other branch or tag contains?",
		],
	])("names how many commits only the branch holds (%i)", (lost, message) => {
		expect(
			deletePrompt(aBranchName("topic"), { kind: "not_held" }, lost),
		).toEqual({
			kind: "ask",
			message,
		});
	});

	it("says it could not count the commits only the branch holds", () => {
		expect(
			deletePrompt(aBranchName("topic"), { kind: "not_held" }, null),
		).toEqual({
			kind: "ask",
			message:
				"Delete branch 'topic'? Trunk could not check whether another branch or tag contains its commits.",
		});
	});

	it("names the commits only the branch holds when it removes the worktree too", () => {
		expect(
			deletePrompt(
				aBranchName("topic"),
				{ kind: "offer", name: "wt", path: PATH },
				2,
			).message,
		).toEqual([
			"'topic' is checked out in the worktree at /work/wt.",
			"",
			"Remove that worktree and delete the branch with the 2 commits no other branch or tag contains? This cannot be undone.",
		]);
	});

	it("offers to remove the worktree that holds it", () => {
		expect(
			deletePrompt(
				aBranchName("topic"),
				{ kind: "offer", name: "wt", path: PATH },
				0,
			),
		).toEqual({
			kind: "remove",
			message: [
				"'topic' is checked out in the worktree at /work/wt.",
				"",
				"Remove that worktree and delete the branch? This cannot be undone.",
			],
			okLabel: "Remove Worktree and Delete",
			removal: { name: "wt", path: PATH, go_ahead: false },
		});
	});

	it("warns with every reason before going ahead", () => {
		const prompt = deletePrompt(
			aBranchName("topic"),
			{
				kind: "warn",
				name: "wt",
				path: PATH,
				reasons: [
					{ kind: "changes" },
					{ kind: "unchecked" },
					{ kind: "locked", reason: "on a usb stick" },
					{ kind: "locked", reason: null },
					{ kind: "submodules" },
				],
			},
			0,
		);

		expect(prompt).toEqual({
			kind: "remove",
			message: [
				"'topic' is checked out in the worktree at /work/wt, and removing it may lose work:",
				"",
				"- It has uncommitted or untracked changes.",
				"- Its changes could not be checked.",
				"- It is locked: on a usb stick",
				"- It is locked.",
				"- It contains submodules, whose commits may exist only there.",
				"",
				"Remove it anyway and delete the branch? This cannot be undone.",
			],
			okLabel: "Remove Anyway and Delete",
			removal: { name: "wt", path: PATH, go_ahead: true },
		});
	});

	it("flattens line breaks a branch name or a lock reason carries", () => {
		const prompt = deletePrompt(
			aBranchName("a\u2028b"),
			{
				kind: "warn",
				name: "wt",
				path: PATH,
				reasons: [{ kind: "locked", reason: "x\ny" }],
			},
			0,
		);

		expect(prompt.message[0]).toContain("'a�b'");
		expect(prompt.message).toContain("- It is locked: x�y");
	});

	it("shows a long worktree path whole and flattens its line breaks", () => {
		const long = `/Users/someone/.t3/worktrees/${"rehearse/".repeat(12)}wt`;
		const broken = "/work/a\u2028b";

		expect(
			deletePrompt(
				aBranchName("topic"),
				{ kind: "offer", name: "wt", path: long },
				0,
			).message[0],
		).toContain(` ${long}.`);
		expect(
			deletePrompt(
				aBranchName("topic"),
				{ kind: "offer", name: "wt", path: broken },
				0,
			).message[0],
		).toContain(" /work/a�b.");
	});

	describe("when a worktree's use of the branch refuses the delete", () => {
		it.each([
			[
				"checked_out",
				[PATH],
				"Cannot delete 'topic' while the worktree at /work/wt has it checked out. Check out another branch there, then delete again.",
			],
			[
				"mismatched",
				[PATH],
				"Cannot delete 'topic'. The worktree at /work/wt has it checked out, and its .git file does not point back at this repository, so Trunk will not remove it.",
			],
			[
				"several_holders",
				[PATH, "/work/wt2"],
				"Cannot delete 'topic'. More than one worktree uses it:\n\n- /work/wt\n- /work/wt2",
			],
			[
				"in_use",
				[PATH],
				"Cannot delete 'topic' while the worktree at /work/wt, which has it checked out, is open in a tab. Close that tab, then delete again.",
			],
			[
				"rebasing",
				[PATH],
				"Cannot delete 'topic' while the worktree at /work/wt is rebasing it. Finish or abort the rebase there, then delete again.",
			],
			[
				"bisecting",
				[PATH],
				"Cannot delete 'topic' while the worktree at /work/wt is bisecting from it. End the bisect there, then delete again.",
			],
			[
				"missing",
				[PATH],
				"Cannot delete 'topic'. Git still counts it as used by the worktree at /work/wt, whose directory is missing.",
			],
		] as const)("explains a %s refusal", (reason, paths, message) => {
			expect(
				deletePrompt(
					aBranchName("topic"),
					{ kind: "refuse", paths: Array.from(paths), reason },
					0,
				),
			).toEqual({ kind: "refuse", message });
		});
	});
});

describe("deleteBranch", () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("branch_hold", { kind: "not_held" });
		host.seedResponse("commits_only_on_branch", 0);
		host.seedResponse("delete_branch", DELETED);
		emptyUndoHistory("/repo");
	});

	it("reports the tip it deleted, so the branch can be made again", async () => {
		host.dialog.confirms();
		host.seedResponse("commits_only_on_branch", 1);

		const outcome = await deleteBranch("/repo", aBranchName("topic"));

		expect(outcome).toEqual({
			kind: "deleted",
			report: "Deleted branch topic (was 5f3c2a1)",
		});
	});

	it("still asks, and deletes, when the commits cannot be counted", async () => {
		host.dialog.confirms();
		host.refuses("commits_only_on_branch", {
			code: "git_error",
			message: "object not found",
		});

		const outcome = await deleteBranch("/repo", aBranchName("topic"));

		expect(outcome.kind).toBe("deleted");
		expect(host.dialog.questions).toEqual([
			"Delete branch 'topic'? Trunk could not check whether another branch or tag contains its commits.",
		]);
	});

	it("leaves a plain delete for Undo to take back", async () => {
		host.dialog.confirms();

		await deleteBranch("/repo", aBranchName("topic"));

		expect(takeDeletion("/repo")).toEqual(DELETED);
	});

	it("leaves nothing for Undo once the delete removed a worktree", async () => {
		host.dialog.confirms();
		host.seedResponse("branch_hold", { kind: "offer", name: "wt", path: PATH });

		await deleteBranch("/repo", aBranchName("topic"));

		expect(takeDeletion("/repo")).toBeNull();
	});

	it("deletes nothing once the user declines", async () => {
		host.dialog.dismisses();

		const outcome = await deleteBranch("/repo", aBranchName("topic"));

		expect(outcome).toEqual({ kind: "declined" });
		expect(host.sent("delete_branch")).toEqual([]);
	});

	describe("when Trunk refuses to remove the worktree", () => {
		it("rejects with the reason and asks nothing", async () => {
			host.seedResponse("branch_hold", {
				kind: "refuse",
				paths: [PATH],
				reason: "rebasing",
			});

			const deleting = deleteBranch("/repo", aBranchName("topic"));

			await expect(deleting).rejects.toEqual(
				new TrunkError({
					code: "delete_refused",
					message:
						"Cannot delete 'topic' while the worktree at /work/wt is rebasing it. Finish or abort the rebase there, then delete again.",
				}),
			);
			expect(host.dialog.questions).toEqual([]);
		});

		it("says to close the tab the worktree was opened in while it asked", async () => {
			host.dialog.confirms();
			host.seedResponse("branch_hold", {
				kind: "offer",
				name: "wt",
				path: PATH,
			});
			host.refuses("delete_branch", {
				code: "worktree_in_use",
				message: "the worktree at /work/wt is in use, so nothing was removed",
			});

			const deleting = deleteBranch("/repo", aBranchName("topic"));

			await expect(deleting).rejects.toEqual(
				new TrunkError({
					code: "worktree_in_use",
					message:
						"the worktree at /work/wt is open in a tab: close it, then delete again, so nothing was removed",
				}),
			);
		});
	});
});
