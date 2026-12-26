import type { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

type RunningApp = Awaited<ReturnType<typeof setup>>;

export async function openCurrentFile(app: RunningApp): Promise<void> {
	await app.repo.open();
	await app.review.openPanel();
	await openCurrentFileFromPanel(app);
}

export async function openCurrentFileFromPanel(app: RunningApp): Promise<void> {
	await openFileFromPanel(app, "untouched");
}

export async function openFileFromPanel(
	app: RunningApp,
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
