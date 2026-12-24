import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { refusalOf } from "./refusal.js";

const SEARCHING = `window.__trunkDrive.list("textbox").includes("Search commits…")`;

/** The app menu bar's Edit > Find opens the history search bar, and an item the
 *  drive route cannot choose is refused by name. */
export async function findFromTheMenuBar(app: Instance): Promise<void> {
	const before = await app.until(`String(${SEARCHING})`);

	await app.request({ op: "menu-bar", path: ["Edit", "Find"] });

	check(before === "false", {
		ok: "the history search bar is closed before Edit > Find is chosen",
		failure: "the history search bar was open before Edit > Find was chosen",
	});
	await app.until(`${SEARCHING} || null`);
	console.log("ok: Edit > Find from the menu bar opens the history search bar");

	await refuses(app, ["Edit", "Nope"], "no menu bar item titled Nope");
	await refuses(
		app,
		["Edit"],
		"Edit opens a submenu; name one of its items too",
	);
	await refuses(
		app,
		["Window", "Minimize"],
		"Minimize acts on the screen (performMiniaturize:), which the drive route never does",
	);
	await app.request({ op: "ping" });
	console.log("ok: the instance keeps answering after the refusals");
}

async function refuses(
	app: Instance,
	path: readonly string[],
	refusal: string,
): Promise<void> {
	const answer = await refusalOf(app.request({ op: "menu-bar", path }));

	check(answer === refusal, {
		ok: `choosing ${path.join(" > ")} from the menu bar is refused: ${refusal}`,
		failure: `choosing ${path.join(" > ")} answered: ${answer}`,
	});
}
