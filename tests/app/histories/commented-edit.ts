import type { AppDriver } from "../drivers/index.js";
import { waitForSome } from "../harness/wait.js";

export async function commentOnTheEdit(app: AppDriver): Promise<void> {
	await waitForSome("the edit's diff", () => app.staging.addedLines());
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await app.review.openPanel();
}
