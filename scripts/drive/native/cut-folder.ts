import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Instance } from "../client.js";
import { check } from "../scenario.js";

const FOLDER = "src/__tests__/helpers/markup-guards";
const FILE = "action-wording.ts";
const NARROWEST = 40;
const STEP = 7;
const WIDTHS = Array.from({ length: 20 }, (_, at) => NARROWEST + at * STEP);
const SHEET = "cut-folders";

export function writeDeepFile(repository: string): void {
	const path = join(repository, FOLDER, FILE);
	mkdirSync(dirname(path), { recursive: true });
	writeFileSync(path, "new\n");
}

/** Runs in the web view macOS ships, since the WebKit that Playwright builds
 *  places an ellipsis right where this one has drawn it over the letters. */
export async function cutAFolderAtItsStart(app: Instance): Promise<void> {
	await app.until(`${folderShown} ?? null`);

	try {
		await app.evaluate(
			`(${layOut})({ folder: ${folderShown}, path: "${FOLDER}", widths: ${JSON.stringify(WIDTHS)}, id: "${SHEET}" })`,
		);
		const misdrawn = await misdrawnWidths(app);

		check(misdrawn === "", {
			ok: "a folder cut at its start ends whole beside its ellipsis",
			failure: `a folder cut at its start is not its last letters after an ellipsis at ${misdrawn} pixels`,
		});
	} finally {
		await app.evaluate(`${sheetShown}?.remove()`);
	}
}

const folderShown = `document.querySelector('[data-path="${FOLDER}/${FILE}"] [data-testid="path-directory"]')`;

const sheetShown = `document.getElementById("${SHEET}")`;

/** Lays the whole path out cut to each width at the left, and at the right the most
 *  of its last letters that fit there after an ellipsis. */
function layOut(page: {
	readonly folder: HTMLElement;
	readonly path: string;
	readonly widths: readonly number[];
	readonly id: string;
}): void {
	const sheet = document.createElement("div");
	sheet.id = page.id;
	sheet.style.cssText =
		"position: fixed; inset: 0; z-index: 9; background: black; color: white; display: grid; grid-template-columns: 300px 300px; justify-items: start; align-content: start;";
	sheet.style.font = getComputedStyle(page.folder).font;
	document.body.append(sheet);

	for (const width of page.widths) {
		const cut = document.createElement("div");
		cut.style.cssText = `width: ${width}px; display: grid;`;
		const whole = page.folder.cloneNode();
		whole.textContent = page.path;
		cut.append(whole);
		const written = document.createElement("div");
		written.style.cssText = `width: ${width}px; white-space: nowrap; text-align: right;`;
		sheet.append(cut, written);

		const ending = document.createElement("span");
		written.append("…", ending);
		const letters = Array.from(page.path);
		const drawn = document.createRange();
		drawn.selectNodeContents(written);
		do {
			letters.shift();
			ending.textContent = letters.join("");
		} while (drawn.getBoundingClientRect().width > width);
	}
}

async function misdrawnWidths(app: Instance): Promise<string> {
	const path = join(app.dir, "cut-folders.png");
	await app.request({ op: "snapshot", path });
	const png = readFileSync(path).toString("base64");
	const misdrawn = await app.evaluate(
		`(${compare})({ png: "${png}", sheet: ${sheetShown} })`,
	);

	return String(misdrawn);
}

/** Says at which widths the two sides of the sheet differ by more than the soft
 *  edge of a letter. */
async function compare(shown: {
	readonly png: string;
	readonly sheet: HTMLElement;
}): Promise<string> {
	const SOFT_EDGE = 48;
	const bytes = Uint8Array.from(atob(shown.png), (char) => char.charCodeAt(0));
	const image = await createImageBitmap(new Blob([bytes]));
	const drawing = new OffscreenCanvas(image.width, image.height).getContext(
		"2d",
	);
	if (!drawing) throw new Error("the page has no canvas to read pixels from");

	drawing.drawImage(image, 0, 0);
	const scale = image.width / innerWidth;
	const pixels = (element: Element) => {
		const box = element.getBoundingClientRect();

		return drawing.getImageData(
			Math.round(box.left * scale),
			Math.round(box.top * scale),
			Math.round(box.width * scale),
			Math.round(box.height * scale),
		).data;
	};

	const drawn = Array.from(shown.sheet.children);
	const misdrawn = drawn.filter((cut, at) => {
		const written = drawn[at + 1];
		if (at % 2 === 1 || !written) return false;

		const expected = pixels(written);

		return pixels(cut).some(
			(level, i) => Math.abs(level - (expected[i] ?? 0)) > SOFT_EDGE,
		);
	});

	return misdrawn.map((cut) => cut.getBoundingClientRect().width).join(", ");
}
