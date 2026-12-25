import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { waitFor } from "../harness/wait.js";

export const COMMIT = "Change commit";
export const COMMITTED = "src/commit.ts";
export const STAGED = "staged.ts";
export const DIRECTORY = "src/dir";
export const UNSTAGED = `${DIRECTORY}/unstaged.ts`;

/** One changed line in a commit, one to stage and one to leave unstaged. */
export const REPOSITORY: RepoSpec = {
	steps: [
		{ step: "file", path: COMMITTED, content: "one\n" },
		{ step: "file", path: STAGED, content: "one\n" },
		{ step: "file", path: UNSTAGED, content: "one\n" },
		{ step: "commit", message: "Base" },
		{ step: "file", path: COMMITTED, content: "two\n" },
		{ step: "commit", message: COMMIT },
		{ step: "file", path: STAGED, content: "two\n" },
		{ step: "file", path: UNSTAGED, content: "two\n" },
	],
};

export async function commentOnCommit(app: AppDriver): Promise<void> {
	await app.repo.selectCommit(COMMIT);
	await app.repo.openCommitFile(COMMITTED);
	await commentOnChange(app);
}

export async function commentOnStaged(app: AppDriver): Promise<void> {
	await app.staging.open();
	await app.staging.stageFile(STAGED);
	await app.staging.openStagedFile(STAGED);
	await commentOnChange(app);
}

export async function commentOnUnstaged(app: AppDriver): Promise<void> {
	await app.staging.open();
	await app.staging.openFile(UNSTAGED);
	await commentOnChange(app);
}

async function commentOnChange(app: AppDriver): Promise<void> {
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await waitFor("the submitted composer to close", () =>
		app.composer.draft() === null ? true : null,
	);
	await app.diffPane.close();
}

/** Dismisses the thread on each of `paths` and shows only the settled ones. */
export async function settleThreads(
	app: AppDriver,
	paths: readonly string[],
): Promise<void> {
	await app.review.openPanel();
	for (const path of paths) await app.threads.dismiss(`${path}:L1-L1`);
	await app.review.pickPreset("settled", () => true);
	await app.review.closePanel();
	await app.settled();
}
