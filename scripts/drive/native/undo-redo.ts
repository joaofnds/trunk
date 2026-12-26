import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { refusalOf } from "./refusal.js";
import { git, type Repositories } from "./repositories.js";

export async function undoAndRedoFromTheKeyboard(
	app: Instance,
	{ repo }: Repositories,
): Promise<void> {
	const head = git(repo, "rev-parse", "HEAD");
	const parent = git(repo, "rev-parse", "HEAD~1");
	await app.until(toolbarButtonEnabled("Undo"));

	await app.key("Meta+z");
	// The parent is a root commit, which Undo refuses, so Undo going off shows
	// the toolbar has read where HEAD went.
	await app.until(
		`${toolbarButtonEnabled("Redo")} && !(${toolbarButtonEnabled("Undo")})`,
	);
	const undone = git(repo, "rev-parse", "HEAD");
	check(undone === parent, {
		ok: "Cmd+Z moves HEAD from main one back to its parent",
		failure: `after Cmd+Z HEAD is ${undone}, not the parent ${parent}`,
	});

	await app.key("Meta+Shift+z");
	// Redo drops its button as it starts, and Undo returns once HEAD is back on
	// a commit it can undo.
	await app.until(toolbarButtonEnabled("Undo"));
	const redone = git(repo, "rev-parse", "HEAD");
	check(redone === head, {
		ok: "Cmd+Shift+Z puts HEAD back on main one",
		failure: `after Cmd+Shift+Z HEAD is ${redone}, not main one at ${head}`,
	});

	await refuseQuit(app);
}

async function refuseQuit(app: Instance): Promise<void> {
	const quit = await refusalOf(app.key("Meta+q"));
	await app.request({ op: "ping" });

	check(/^Trunk > Quit .+ owns that key/.test(quit), {
		ok: "Cmd+Q through the key path is refused, since the page would pass it on to Quit, and the instance keeps answering",
		failure: `Cmd+Q through the key path answered: ${quit}`,
	});
}

function toolbarButtonEnabled(name: string): string {
	return `document.querySelector('[aria-label="${name}"]:not([aria-disabled="true"])') !== null`;
}
