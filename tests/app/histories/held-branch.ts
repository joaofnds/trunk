import { git } from "../harness/git.js";
import type { RepoSpec } from "../harness/host-client.js";
import type { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "c1.txt", content: "1" },
		{ step: "commit", message: "C1" },
		{ step: "file", path: "c2.txt", content: "2" },
		{ step: "commit", message: "C2" },
	],
};

export function heldByWorktree(...extra: RepoSpec["steps"]): RepoSpec {
	return {
		steps: [
			...TWO_COMMITS.steps,
			{ step: "branch", name: "wt-branch" },
			{ step: "checkout", name: "main" },
			{ step: "worktree", name: "wt", branch: "wt-branch" },
			...extra,
		],
	};
}

export function stopMidRebase(repoPath: string, branch: string): string {
	const worktree = git(repoPath, ["worktree", "list", "--porcelain"])
		.split("\n\n")
		.find((entry) => entry.includes(`branch refs/heads/${branch}`))
		?.match(/^worktree (.*)$/m)?.[1];
	if (!worktree) throw new Error(`no worktree has ${branch} checked out`);

	git(worktree, ["rebase", "-i", "HEAD~1"], {
		env: { GIT_SEQUENCE_EDITOR: "sed -i.bak s/^pick/edit/" },
	});

	return worktree;
}

export function askedPath(question: string | undefined): string {
	const path = question?.match(
		/[Ww]orktree at (\/[^,\n]*?)(?:,|\.\n| has )/,
	)?.[1];
	if (!path) throw new Error(`no worktree path in: ${question}`);

	return path;
}

/**
 * Asks to delete wt-branch a second time and waits for that question. The second
 * preflight reaches the host after anything the dismissed answer could have sent, so
 * once it is answered the first answer has been acted on, and a branch it deleted
 * would no longer be there to ask about.
 */
export async function askedAgain(
	app: Awaited<ReturnType<typeof setup>>,
): Promise<void> {
	await app.branches.contextMenu("wt-branch");
	app.contextMenu.choose("Delete");
	await waitFor("the delete question again", () =>
		app.dialog.shown.length === 2 ? true : null,
	);
}
