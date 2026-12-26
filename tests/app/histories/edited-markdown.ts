import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";
import { EDITED_MARKDOWN } from "./two-markdown-commits.js";

export async function openEditedMarkdown() {
	const app = await setup({ repo: EDITED_MARKDOWN });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("doc.md");
	await waitFor("the plain diff of doc.md", () =>
		app.staging.addedLines().includes("fresh paragraph") ? true : null,
	);
	await app.settled();
	return app;
}
