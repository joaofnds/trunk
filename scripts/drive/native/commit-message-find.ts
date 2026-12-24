import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { git, type Repositories } from "./repositories.js";

const DETAIL = `document.querySelector('[data-testid="commit-detail"]')`;
const SPLITTER = `document.querySelector('[aria-label="Resize detail pane"]')`;

/** Ten 8px arrow steps take the default 280px pane to its 200px floor. */
const STEPS_TO_THE_FLOOR = 10;

/** Find in the commit message leaves its query and the commit's SHA readable in
 *  a detail pane as narrow as it goes. */
export async function findInNarrowCommitPane(
	app: Instance,
	{ repo }: Repositories,
): Promise<void> {
	await openTheCommit(app, git(repo, "rev-parse", "--short=7", "HEAD"));
	try {
		await moveTheSplitter(app, "ArrowRight");
		await app.until(`${DETAIL}.clientWidth === 200`);
		await app.click({ role: "button", name: "Find in commit message" });
		await app.type(
			{ role: "textbox", name: "Find in commit message…" },
			"reconciliation",
		);

		await checkNothingIsClipped(app);
	} finally {
		await moveTheSplitter(app, "ArrowLeft");
		await app.click({ role: "button", name: "Close commit detail" });
	}
}

async function openTheCommit(app: Instance, sha: string): Promise<void> {
	await app.until(`(() => {
		const cells = document.querySelectorAll('[role="option"] [data-column="sha"]');
		const cell = [...cells].find(cell => cell.textContent.trim() === ${JSON.stringify(sha)});
		if (!cell) return false;
		cell.closest('[role="option"]').click();
		return true;
	})()`);
	await app.until(`${DETAIL} !== null`);
}

async function moveTheSplitter(
	app: Instance,
	key: "ArrowLeft" | "ArrowRight",
): Promise<void> {
	await app.evaluate(`${SPLITTER}.focus()`);
	for (let step = 0; step < STEPS_TO_THE_FLOOR; step++) await app.key(key);
}

async function checkNothingIsClipped(app: Instance): Promise<void> {
	const fits = await app.evaluate(`(() => {
		const input = ${DETAIL}.querySelector('search input');
		const sha = ${DETAIL}.querySelector('button[title="Copy SHA"]');
		const rect = sha.getBoundingClientRect();
		const y = rect.top + rect.height / 2;
		return input.scrollWidth <= input.clientWidth &&
			[rect.left + 1, rect.right - 1].every(x => sha.contains(document.elementFromPoint(x, y)));
	})()`);

	check(fits === true, {
		ok: "the narrow commit pane shows the query and complete SHA",
		failure: "the query or SHA is clipped at the detail pane minimum",
	});
}
