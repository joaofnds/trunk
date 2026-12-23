import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { refusalOf } from "./refusal.js";
import { git, type Repositories } from "./repositories.js";

/** Cmd+Z, pressed through AppKit's key path, undoes the last commit, and
 *  Cmd+Shift+Z redoes it, which only holds while the page meets those keys
 *  before the Edit menu's own Undo and Redo do. Cmd+Q through the same path is
 *  refused, since the page would pass it on to Quit. */
export async function undoAndRedoFromTheKeyboard(
	app: Instance,
	{ repo }: Repositories,
): Promise<void> {
	const head = git(repo, "rev-parse", "HEAD");
	const parent = git(repo, "rev-parse", "HEAD~1");
	await app.until(toolbarButtonEnabled("Undo"));

	await app.request({ op: "chord", chord: "Meta+z" });
	// The parent is a root commit, which Undo refuses, so Undo going off shows
	// the toolbar has read where HEAD went.
	await app.until(
		`${toolbarButtonEnabled("Redo")} && !(${toolbarButtonEnabled("Undo")})`,
	);
	const undone = git(repo, "rev-parse", "HEAD");
	check(
		undone === parent,
		"Cmd+Z moves HEAD from main one back to its parent",
		`after Cmd+Z HEAD is ${undone}, not the parent ${parent}`,
	);

	await app.request({ op: "chord", chord: "Meta+Shift+z" });
	// Redo drops its button as it starts, and Undo returns once HEAD is back on
	// a commit it can undo.
	await app.until(toolbarButtonEnabled("Undo"));
	const redone = git(repo, "rev-parse", "HEAD");
	check(
		redone === head,
		"Cmd+Shift+Z puts HEAD back on main one",
		`after Cmd+Shift+Z HEAD is ${redone}, not main one at ${head}`,
	);

	await refuseQuit(app);
}

async function refuseQuit(app: Instance): Promise<void> {
	const quit = await refusalOf(app.request({ op: "chord", chord: "Meta+q" }));
	await app.request({ op: "ping" });

	check(
		/^Trunk > Quit .+ owns that chord/.test(quit),
		"Cmd+Q through chord is refused, since the page would pass it on to Quit, and the instance keeps answering",
		`Cmd+Q through chord answered: ${quit}`,
	);
}

/** An expression for whether the toolbar's button named `name` is enabled. */
function toolbarButtonEnabled(name: string): string {
	return `document.querySelector('[aria-label="${name}"]')?.disabled === false`;
}
