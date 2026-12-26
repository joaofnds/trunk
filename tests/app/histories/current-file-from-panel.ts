import type { AppDriver } from "../drivers/index.js";
import { waitFor } from "../harness/wait.js";

export async function openCurrentFile(app: AppDriver): Promise<void> {
	await app.repo.open();
	await app.review.openPanel();
	await openCurrentFileFromPanel(app);
}

export async function openCurrentFileFromPanel(app: AppDriver): Promise<void> {
	await openFileFromPanel(app, "untouched");
}

export async function openFileFromPanel(
	app: AppDriver,
	query: string,
): Promise<void> {
	await app.fileFinder.open();
	await app.fileFinder.find(query);
	await waitFor(`the ${query} file in the finder`, () =>
		app.fileFinder.rows().length === 1 ? true : null,
	);
	await app.fileFinder.openTopRow();
	await waitFor("the current-file contents", () =>
		app.diffPane.contextLines().length > 0 ? true : null,
	);
}
