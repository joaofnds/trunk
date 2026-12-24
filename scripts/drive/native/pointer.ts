import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import type { Repositories } from "./repositories.js";

const LISTED = "pointer.txt";
const LINKED = "pointer.md";
const LINK = "https://example.com/pointer";
const DIFF = `document.querySelector('[data-testid="diff-viewport"]')`;

/** Over a diff, the wheel scrolls it, a drag down the line numbers selects the
 *  lines it passes, and a drag over the code selects text, which Cmd+C puts on
 *  the instance's own clipboard. */
export async function aimAtTheDiff(
	app: Instance,
	{ other }: Repositories,
): Promise<void> {
	const lines = Array.from({ length: 300 }, (_, line) => `row-${line + 1}.`);
	writeFileSync(join(other, LISTED), lines.join("\n"));
	await openTheFile(app, LISTED);
	try {
		await dragTheLineNumbers(app);
		await copyFromTheCode(app);
		await turnTheWheel(app);
	} finally {
		await app.click({ role: "button", name: "Close diff" });
	}
}

async function openTheFile(app: Instance, name: string): Promise<void> {
	await app.click({ role: "option", name: `A ${name}`, starting: true });
	await app.until(`${DIFF} !== null`);
}

async function dragTheLineNumbers(app: Instance): Promise<void> {
	const rowHeight = Number(
		await app.evaluate(
			`${DIFF}.querySelector("[data-line-index]").getBoundingClientRect().height`,
		),
	);

	await app.drag(
		{ role: "button", name: "Select added line 2" },
		{ dx: 0, dy: 3 * rowHeight },
	);

	const selected = await app.until(
		`[...${DIFF}.querySelectorAll(".in-selection")].map((row) => row.dataset.lineIndex).join(" ")`,
	);
	check(selected === "1 2 3 4", {
		ok: "a drag down three line numbers selects the four lines it passes",
		failure: `the drag selected the lines at ${selected}, not 1 2 3 4`,
	});
}

async function copyFromTheCode(app: Instance): Promise<void> {
	await app.select({ from: "row-6.", to: "row-7." });
	await app.key("Meta+c");

	const copied = await app.request({ op: "clipboard" });
	check(/^row-6\.\s+row-7\.$/.test(String(copied)), {
		ok: "Cmd+C copies the code dragged over to the instance's own clipboard",
		failure: `the instance's clipboard holds ${JSON.stringify(copied)}`,
	});
}

async function turnTheWheel(app: Instance): Promise<void> {
	await app.scroll({ role: "text", name: "row-6." }, { dx: 0, dy: 500 });

	const scrolled = await app.evaluate(`${DIFF}.scrollTop`);
	check(scrolled === 500, {
		ok: "the wheel scrolls the diff under the pointer by 500 pixels",
		failure: `the wheel left the diff at ${scrolled}, not 500`,
	});
}

/** A link in rendered markdown, clicked with either button, is kept for the
 *  agent to read and opens no browser. */
export async function openALink(
	app: Instance,
	{ other }: Repositories,
): Promise<void> {
	writeFileSync(join(other, LINKED), `Read [the guide](${LINK}).\n`);
	await openTheFile(app, LINKED);
	await app.click({ role: "button", name: "Show rendered markdown" });

	const link = { role: "link", name: "the guide" };
	await app.click(link);
	await app.click(link, { button: "middle" });

	const opened = await app.hook("links");
	check(JSON.stringify(opened) === JSON.stringify([LINK, LINK]), {
		ok: "a click and a middle click on a link each ask for its address",
		failure: `the app asked to open ${JSON.stringify(opened)}`,
	});
	await app.click({ role: "button", name: "Close diff" });
}
