import { waitFor } from "../harness/wait.js";
import type { AppDriver } from "./index.js";

export async function showRenderedDoc(app: AppDriver): Promise<void> {
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("doc.md");
	await waitFor(
		"the plain diff of doc.md",
		() => app.staging.removedLines().length > 0,
	);
	await app.diffPane.showRendered();
}
