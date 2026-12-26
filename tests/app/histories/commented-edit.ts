import type { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export async function commentOnTheEdit(
	app: Awaited<ReturnType<typeof setup>>,
): Promise<void> {
	await waitFor("the edit's diff", () => {
		const lines = app.staging.addedLines();
		return lines.length > 0 ? lines : null;
	});
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await app.review.openPanel();
}
