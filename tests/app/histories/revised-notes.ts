import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export const NOTES: RepoSpec["steps"] = [
	{ step: "file", path: "notes.txt", content: "alpha\nbeta\ngamma\n" },
	{ step: "commit", message: "write the notes" },
	{ step: "file", path: "notes.txt", content: "alpha\nbeta, revised\ngamma\n" },
	{ step: "commit", message: "revise the notes" },
];

export const REVISED_NOTES: RepoSpec = {
	steps: [
		...NOTES,
		{
			step: "file",
			path: "notes.txt",
			content: "kept above\nalpha\nbeta, revised\ngamma\n",
		},
		{ step: "file", path: "draft.txt", content: "a draft\n" },
	],
};

export async function openStashed(
	repo: RepoSpec,
	path: string,
): Promise<AppDriver> {
	const app = await setup({ repo });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.toolbar.stash();
	await app.elapseUntil("the stash in the graph", () =>
		app.repo.commitRows().some((row) => row.includes("WIP on main"))
			? true
			: null,
	);
	await app.repo.selectStash();
	await app.commitDetail.openFile(path);
	return app;
}

export async function notesShownAgainFromAReview(): Promise<AppDriver> {
	const app = await setup({ repo: REVISED_NOTES });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("notes.txt");
	await waitFor("the edit's diff", () => {
		const lines = app.staging.addedLines();
		return lines.length > 0 ? lines : null;
	});
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await app.review.openPanel();
	await app.threads.jumpToCode();
	return app;
}
