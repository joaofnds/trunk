import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";
import { fileOf } from "./file-of.js";
import { baseLines, changedLine } from "./rebased-lines.js";

export const FILE = "src/rebase.ts";

const SECOND = changedLine(baseLines(), 2, "two changed");
const THIRD = changedLine(SECOND, 8, "eight changed");
const FOURTH = changedLine(THIRD, 1, "one changed");

const FOUR_VERSIONS: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(baseLines()) },
		{ step: "commit", message: "C1" },
		{ step: "file", path: FILE, content: fileOf(SECOND) },
		{ step: "commit", message: "C2" },
		{ step: "file", path: FILE, content: fileOf(THIRD) },
		{ step: "commit", message: "C3" },
		{ step: "file", path: FILE, content: fileOf(FOURTH) },
		{ step: "commit", message: "C4" },
	],
};

export async function planRebaseFocusedOnC3(): Promise<AppDriver> {
	const app = await setup({ repo: FOUR_VERSIONS });
	await app.repo.open();
	await focusC3InANewPlan(app);

	return app;
}

export async function focusC3InANewPlan(app: AppDriver): Promise<void> {
	await app.repo.contextMenu("C2");
	app.contextMenu.choose("Interactive Rebase...");
	await app.rebaseEditor.focus("C3");
}

export async function draftComment(
	app: AppDriver,
	text: string,
): Promise<void> {
	await app.rebaseEditor.openFile(FILE);
	await app.composer.commentOnHunk(0);
	await app.composer.write(text);
}

export async function addThread(app: AppDriver, text: string): Promise<void> {
	await draftComment(app, text);
	await app.composer.submit();
	await waitFor(
		"the thread on the rebase diff",
		() => app.threads.locations().length === 1,
	);
	await app.rebaseEditor.closeDiff();
}

export async function addAnsweredNote(app: AppDriver): Promise<void> {
	await app.commitNotes.start();
	await app.commitNotes.write("the note as first written");
	await app.commitNotes.save();
	await waitFor(
		"the note on the focused commit",
		() => app.threads.locations().length === 1,
	);
	await app.threads.writeReply("the reply as first written");
	await app.threads.submitReply();
	await waitFor(
		"the reply to the note",
		() => app.threads.replies().length === 1,
	);
}

export async function reviewDocument(app: AppDriver): Promise<string> {
	await app.review.copyDoc();

	return waitFor("the copied review document", () => app.clipboard.text);
}
