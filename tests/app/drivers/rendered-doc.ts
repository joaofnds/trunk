import { waitFor } from "../harness/wait.js";
import type { AppDriver } from "./index.js";

/** Opens `editedDoc`'s repository and shows its edit rendered as Markdown. */
export async function showRenderedDoc(app: AppDriver): Promise<void> {
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("doc.md");
	await waitFor("the plain diff of doc.md", () =>
		app.staging.removedLines().length > 0 ? true : null,
	);
	await app.diffPane.showRendered();
}
