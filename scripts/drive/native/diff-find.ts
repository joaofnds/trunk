import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import type { Repositories } from "./repositories.js";

const FILE = "find-overlay.txt";
const VIEWPORT = `document.querySelector('[data-testid="diff-viewport"]')`;

/** Find in a scrolled diff floats over the code without moving it, and leaves
 *  the matches at both ends of the file uncovered. */
export async function findInDiffKeepsItsViewport(
	app: Instance,
	{ other }: Repositories,
): Promise<void> {
	writeLongFile(join(other, FILE));
	await app.until(`document.querySelector('[data-path="${FILE}"]') !== null`);
	await app.evaluate(`document.querySelector('[data-path="${FILE}"]').click()`);
	try {
		await app.until(`${VIEWPORT}?.scrollHeight > ${VIEWPORT}?.clientHeight`);

		await checkFindMovesNothing(app);
		await checkTheFieldIsInTheDiff(app);
		await checkBothMatchesShow(app);
	} finally {
		await app.click({ role: "button", name: "Close diff" });
	}
}

/** A file longer than the viewport, with a match at each end, past the width of
 *  the Find field. */
function writeLongFile(path: string): void {
	const line = `${"x".repeat(90)}needle`;
	const body = new Array<string>(160).fill("body");

	writeFileSync(path, [`first ${line}`, ...body, `last ${line}`].join("\n"));
}

async function checkFindMovesNothing(app: Instance): Promise<void> {
	const geometry = `(() => {
		const view = ${VIEWPORT};
		const { top, height } = view.getBoundingClientRect();
		return JSON.stringify([top, height, view.scrollTop]);
	})()`;
	await app.evaluate(`${VIEWPORT}.scrollTop = ${VIEWPORT}.scrollHeight`);
	const before = await app.until(`${VIEWPORT}.scrollTop > 0 && ${geometry}`);

	await app.key("Meta+f");
	await app.until('document.activeElement.placeholder === "Find in diff…"');

	const after = await app.evaluate(geometry);
	check(before === after, {
		ok: "opening Find preserves the scrolled diff viewport",
		failure: `opening Find changed [top, height, scrollTop] from ${before} to ${after}`,
	});
}

async function checkTheFieldIsInTheDiff(app: Instance): Promise<void> {
	const overCode = await app.evaluate(`(() => {
		const rect = document.activeElement.getBoundingClientRect();
		const view = ${VIEWPORT}.getBoundingClientRect();
		return rect.left >= view.left && rect.right <= view.right && rect.top >= view.top && rect.bottom <= view.bottom;
	})()`);

	check(overCode === true, {
		ok: "the Find field floats within the diff",
		failure: "the Find field is outside the diff",
	});
}

async function checkBothMatchesShow(app: Instance): Promise<void> {
	await app.type({ role: "textbox", name: "Find in diff…" }, "needle");
	await app.until(uncoveredMatchOn("first"));
	await app.key("Enter");
	await app.until(uncoveredMatchOn("last"));

	console.log("ok: the first and last occurrences are visible beside Find");
}

/** An expression for whether the current match is on the row holding `text`,
 *  with nothing drawn over it. */
function uncoveredMatchOn(text: string): string {
	return `(() => {
		const mark = document.querySelector("[data-diff-match]");
		if (!mark?.closest("[data-line-index]")?.textContent.includes(${JSON.stringify(text)})) return false;
		const rect = mark.getBoundingClientRect();
		return mark.contains(document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2));
	})()`;
}
