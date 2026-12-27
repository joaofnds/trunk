import type { AppDriver } from "../drivers/index.js";
import { git } from "../harness/git.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitForSome } from "../harness/wait.js";

const FILE = "main.txt";

const ORIGINAL_AND_FIX: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "before\n" },
		{ step: "commit", message: "Original" },
		{ step: "file", path: FILE, content: "after\n" },
		{ step: "commit", message: "Fix" },
		{ step: "branch", name: "decaffe" },
	],
};

interface NamedCommit {
	readonly app: AppDriver;
	readonly shortHash: string;
	readonly fullHash: string;
}

/** Opens the review panel on a comment about the second commit whose text
 *  `comment` writes, given the first commit's short hash. */
export async function reviewNaming(
	comment: (shortHash: string) => string,
): Promise<NamedCommit> {
	const app = await setup({ repo: ORIGINAL_AND_FIX });
	await app.repo.open();
	const shortHash = app.repo.shaOf("Original");
	const fullHash = git(app.repo.path, ["rev-parse", shortHash]).trim();
	await app.repo.selectCommit("Fix");
	await app.commitDetail.openFile(FILE);
	await app.composer.commentOnHunk(0);
	await app.composer.write(comment(shortHash));
	await app.composer.submit();
	await app.review.openPanel();
	await waitForSome("the thread in the panel", () => app.threads.ids());

	return { app, shortHash, fullHash };
}
