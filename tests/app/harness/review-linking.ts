import type { AppDriver } from "../drivers/index.js";
import { setup } from "./index.js";

const FILE = "main.txt";

/** Opens the diff of the commit `Fix`, whose one comment links the commit
 *  `Original`, and answers the hash the comment shows. */
export async function openReviewLinking(): Promise<{
	app: AppDriver;
	hash: string;
}> {
	const app = await setup({
		repo: {
			steps: [
				{ step: "file", path: FILE, content: "before\n" },
				{ step: "commit", message: "Original" },
				{ step: "file", path: FILE, content: "after\n" },
				{ step: "commit", message: "Fix" },
			],
		},
	});
	await app.repo.open();
	const hash = app.repo.shaOf("Original");

	await app.repo.selectCommit("Fix");
	await app.repo.openCommitFile(FILE);
	await app.composer.commentOnHunk(0);
	await app.composer.write(`Compare with ${hash}.`);
	await app.composer.submit();

	return { app, hash };
}
