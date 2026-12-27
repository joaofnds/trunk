import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export const INCOMING = `${"a long incoming line ".repeat(30)}with a trailing tab\t`;

function oneRewrittenFile(path: string, last: string): RepoSpec {
	return {
		steps: [
			{ step: "file", path, content: "one" },
			{ step: "commit", message: "G-one" },
			{ step: "file", path, content: "two" },
			{ step: "commit", message: "G-two" },
			{ step: "file", path, content: "three" },
			{ step: "commit", message: "G-three" },
			{ step: "file", path, content: last },
			{ step: "commit", message: "G-four" },
		],
	};
}

export async function openRewrittenFile(
	path: string,
	last: string,
): Promise<AppDriver> {
	const app = await setup({ repo: oneRewrittenFile(path, last) });
	await app.repo.open();

	return app;
}

/** Leaves the last commit in conflict, since the version it rewrites is gone. */
export async function dropTheThirdCommit(app: AppDriver): Promise<void> {
	await app.repo.contextMenu("G-two");
	app.contextMenu.choose("Interactive Rebase...");
	await app.rebaseEditor.setAction(1, "Drop");
	await app.rebaseEditor.start();
	await waitFor("the rebase banner", () => app.staging.banner());
}

export async function abortBackToMain(app: AppDriver): Promise<void> {
	app.dialog.confirms();
	await app.staging.abortRebase();
	await waitFor("the banner to clear", () => !app.staging.banner());
	await app.elapseUntil(
		"the four commits back on main",
		() =>
			app.repo.commitRows().length === 4 &&
			app.branches.headBranch() === "main",
	);
	await app.settled();
}

export async function openConflict(): Promise<AppDriver> {
	const app = await openRewrittenFile("g.txt", INCOMING);
	await dropTheThirdCommit(app);
	await app.staging.openConflictedFile("g.txt");

	return app;
}
