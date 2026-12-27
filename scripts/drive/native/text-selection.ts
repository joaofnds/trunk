import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Point } from "../../../src/drive-points.js";
import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { git } from "./repositories.js";

const FILE = "selected.txt";
const ROWS = 12;
/** At 110% where a row starts between two pixels repeats every five rows. */
const STARTS = [5, 6, 7, 8, 9];
const DIFF = `document.querySelector('[data-testid="diff-viewport"]')`;

/** The rows are a whole number of pixels tall at 100% and not at 110%, where a
 *  part of a row redrawn on its own can leave a line of it unpainted. */
const ZOOM_IN = "Meta+=";
const ZOOM_BACK = "Meta+0";

export function writeSelectedRows(repository: string): void {
	const path = join(repository, FILE);
	const lines = Array.from({ length: ROWS }, (_, row) => `        row ${row};`);
	writeFileSync(path, lines.join("\n"));
	git(repository, "add", FILE);
	git(
		repository,
		"-c",
		"commit.gpgsign=false",
		"commit",
		"--quiet",
		"-m",
		FILE,
	);
	writeFileSync(path, [...lines, "end"].join("\n"));
}

/** Reads the window, since only there does the selection show as the user sees
 *  it: a snapshot leaves it out and draws the page anew. */
export async function selectCode(app: Instance): Promise<void> {
	await app.click({ role: "option", name: `M ${FILE}`, starting: true });
	await app.click({ role: "button", name: "Show full file" });
	await app.key(ZOOM_IN);
	try {
		await app.until(`${DIFF}?.querySelector('[data-row="${ROWS - 1}"]')`);
		await dragUpAndBack(app);
	} finally {
		await app.key(ZOOM_BACK);
		await app.click({ role: "button", name: "Close diff" });
	}
}

async function dragUpAndBack(app: Instance): Promise<void> {
	const torn: string[] = [];
	for (const last of STARTS) {
		await app.hover({ role: "text", name: `row ${last};` });
		await app.until(AUTHOR_SHOWN);

		const start = await inRow(app, last, 0.1);
		const tops = [0, 1, 2, 1, 0, 1, 2].map((above) => last - above);
		const points = await Promise.all(
			tops.map(async (row) => {
				const { x, y } = await inRow(app, row, 0);
				return { x: x - LEFT_OF_THE_CODE, y };
			}),
		);

		let step = 0;
		await app.dragThrough([start, ...points], async () => {
			const from = tops[step++] ?? last;
			await app.until(selectionStartsOn(from));
			const change = await colorChange(app, { from, to: last });
			if (change > DITHER) torn.push(`rows ${from} to ${last}`);
		});
	}

	check(torn.length === 0, {
		ok: "a selection dragged up and back fills each row it covers",
		failure: `the selection's fill breaks off within its rows, over ${torn.join("; ")}`,
	});
}

/** The name of who last changed the line under the pointer, whose drawing over
 *  the code once broke the selection's own. */
const AUTHOR_SHOWN = `(() => {
	const name = document.querySelector('[data-testid="row-credit"]');
	return name !== null && getComputedStyle(name).visibility === "visible";
})()`;

function selectionStartsOn(row: number): string {
	return `${DIFF}.querySelector("[data-band]")?.dataset.row === "${row}"`;
}

const LEFT_OF_THE_CODE = 8;

/** WebKit varies a gradient's fill by a level or two from pixel to pixel. */
const DITHER = 2;

/** `across` is the share of the code's visible width the point is at. */
async function inRow(
	app: Instance,
	row: number,
	across: number,
): Promise<Point> {
	const point = await app.evaluate(`(() => {
		const view = ${DIFF}.getBoundingClientRect();
		const { left, top, height } = ${DIFF}
			.querySelector('[data-code-line][data-row="${row}"]')
			.getBoundingClientRect();
		return JSON.stringify({
			x: left + 2 + (view.right - left) * ${across},
			y: top + height / 2,
		});
	})()`);

	return JSON.parse(String(point));
}

/** How many levels of 255 the window's color varies by down the rows from the
 *  top of `from` to the bottom of `to`, left of their text. */
async function colorChange(
	app: Instance,
	{ from, to }: { readonly from: number; readonly to: number },
): Promise<number> {
	const window = await steadyWindow(app);
	const start = await inRow(app, from, 0);
	const png = window.toString("base64");

	const change = await app.evaluate(`(async () => {
		const bytes = Uint8Array.from(atob("${png}"), (char) => char.charCodeAt(0));
		const image = await createImageBitmap(new Blob([bytes]));
		const drawing = new OffscreenCanvas(image.width, image.height).getContext("2d");
		drawing.drawImage(image, 0, 0);

		const scale = image.width / innerWidth;
		const edge = (row, side) => ${DIFF}
			.querySelector('[data-code-line][data-row="' + row + '"]')
			.getBoundingClientRect()[side] * scale;
		const top = Math.ceil(edge(${from}, "top"));
		const height = Math.floor(edge(${to}, "bottom")) - top;
		const { data } = drawing.getImageData(Math.round(${start.x} * scale), top, 1, height);

		return Math.max(...[0, 1, 2].map((channel) => {
			const levels = Array.from(data).filter((_, at) => at % 4 === channel);
			return Math.max(...levels) - Math.min(...levels);
		}));
	})()`);

	return Number(change);
}

/** The window once it shows what the page last drew, which reaches it some
 *  frames after the page draws it. */
async function steadyWindow(app: Instance): Promise<Buffer> {
	const path = join(app.dir, "selection.png");
	let before: Buffer | null = null;
	for (;;) {
		await app.evaluate(
			"new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(() => drawn(null))))",
		);
		await app.request({ op: "capture", path });
		const now = readFileSync(path);
		if (before?.equals(now)) return now;

		before = now;
	}
}
