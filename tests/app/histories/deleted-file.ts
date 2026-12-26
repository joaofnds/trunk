import type { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export async function deleteTheOpenFile(
	app: Awaited<ReturnType<typeof setup>>,
	query: string,
	path: string,
): Promise<void> {
	app.repo.deleteWorkingTreeFile(path);
	await app.events.externalChange(app.repo.path);
	await waitFor(`the failed read of ${query} in the pane`, () =>
		app.diffPane.showsLoadError() ? true : null,
	);
}
