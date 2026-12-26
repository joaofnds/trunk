import { expect } from "vitest";
import type { AppDriver } from "../drivers/index.js";
import { waitFor } from "../harness/wait.js";

export async function commentOnTheFile(app: AppDriver): Promise<void> {
	await app.composer.commentOnFile();

	const draft = await waitFor("the whole-file composer", () =>
		app.composer.draft(),
	);
	expect(draft.range).toBe("Lines 1-12");
}

export async function sendWholeFileComment(
	app: AppDriver,
	text: string,
): Promise<void> {
	await app.composer.commentOnFile();
	await app.composer.write(text);
	await app.composer.submit();
}
