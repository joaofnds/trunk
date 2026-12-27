import { git } from "../harness/git.js";
import type { AppDriver } from "./index.js";
import { sendCommand } from "./send-command.js";

export async function noteOnHeadElsewhere(
	app: AppDriver,
	text: string,
): Promise<void> {
	await sendCommand("add_commit_thread", {
		path: app.repo.path,
		commitOid: git(app.repo.path, ["rev-parse", "HEAD"]).trim(),
		text,
		delivery: "send",
	});
}
