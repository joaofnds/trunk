import type { Instance } from "../client.js";
import { check, gitLog } from "../scenario.js";
import type { Repositories } from "./repositories.js";

/** Open Repository, answered with a path, opens that repository's commits. */
export async function openAnotherRepository(
	app: Instance,
	{ other }: Repositories,
): Promise<void> {
	await app.key("Meta+r");
	await app.click({
		role: "button",
		name: "Open Repository",
		within: "dialog",
	});
	const asked = await app.hook("picker");
	check(JSON.stringify(asked) === '{"directory":true,"multiple":false}', {
		ok: "Open Repository opens a folder picker for one directory",
		failure: `the picker opened with ${JSON.stringify(asked)}`,
	});
	await app.hook("pick", other);

	const expected = gitLog(other).sort();
	const shown = await app
		.until(
			`(() => {
			const rows = [...document.querySelectorAll('[data-testid="commit-row-summary"]')]
				.map((cell) => cell.textContent.trim()).sort();
			return JSON.stringify(rows) === ${JSON.stringify(JSON.stringify(expected))} ? rows : null;
		})()`,
		)
		.catch(() => app.commitRows());
	check(JSON.stringify(shown) === JSON.stringify(expected), {
		ok: `Open Repository answered with ${other} shows its ${expected.length} commits`,
		failure: `the graph shows ${JSON.stringify(shown)}, not ${JSON.stringify(expected)}`,
	});
}
