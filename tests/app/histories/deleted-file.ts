import type { AppDriver } from "../drivers/index.js";
import { waitFor } from "../harness/wait.js";

export async function deleteTheOpenFile(
	app: AppDriver,
	query: string,
	path: string,
): Promise<void> {
	app.repo.deleteWorkingTreeFile(path);
	await app.events.externalChange(app.repo.path);
	await waitFor(`the failed read of ${query} in the pane`, () =>
		app.diffPane.showsLoadError() ? true : null,
	);
}
