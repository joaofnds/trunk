import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { openUnstagedFile } from "./unstaged-file.js";

export const FILE = "src/retry.ts";

export function fileHistory(repo: RepoSpec): Scene<Locator> {
	return async (app, signal) => {
		await app.resize(1440, 900);
		await app.openRepository(repo, signal);
		await openUnstagedFile(app.page, FILE, signal);
		await app.page
			.getByRole("button", { name: "File history", exact: true })
			.click({ signal });
		const history = app.page.getByRole("region", {
			name: "File history",
			exact: true,
		});
		await history.getByRole("option").first().waitFor({ signal });
		await app.idle(signal);

		return history;
	};
}

interface Slid {
	readonly header: number;
	readonly version: number;
}

/** Presses the version of that subject, and says how far the press moved the
 *  list's header and the version. */
export async function pressVersion(
	history: Locator,
	subject: string,
): Promise<Slid> {
	const close = history.getByRole("button", { name: "Close file history" });
	const version = versionOf(history, subject);
	const header = await topOf(close);
	const row = await topOf(version);

	await version.click();
	await painted(history.page());
	const headerAfter = await topOf(close);
	const rowAfter = await topOf(version);

	return { header: headerAfter - header, version: rowAfter - row };
}

export async function isOpen(
	history: Locator,
	subject: string,
): Promise<boolean> {
	const selected = await versionOf(history, subject).getAttribute(
		"aria-selected",
	);

	return selected === "true";
}

export async function scrollToOldest(history: Locator): Promise<void> {
	await history
		.getByText("Beginning of file history", { exact: true })
		.scrollIntoViewIfNeeded();
}

function versionOf(history: Locator, subject: string): Locator {
	return history
		.getByRole("option")
		.filter({ has: history.page().getByText(subject, { exact: true }) });
}

function topOf(found: Locator): Promise<number> {
	return found.evaluate((element) => element.getBoundingClientRect().top);
}

export function measureRenamed(history: Element) {
	const event = Array.from(
		history.querySelectorAll('[data-testid="file-change-event"]'),
	).find((found) => found.textContent?.startsWith("Renamed"));
	const subject = event?.parentElement?.querySelector(
		'[data-testid="file-change-summary"]',
	);
	if (!event || !subject) throw new Error("Missing the renamed version");

	return {
		text: subject.textContent,
		hidden: subject.scrollWidth - subject.clientWidth,
		eventUnder:
			event.getBoundingClientRect().top >=
			subject.getBoundingClientRect().bottom - 1,
	};
}

export function measureGapToDiff(history: Element) {
	const diff = document.querySelector('[data-testid="diff-path"]');
	if (!diff) throw new Error("Missing the diff's header");

	return Math.round(
		diff.getBoundingClientRect().left - history.getBoundingClientRect().right,
	);
}

export function measureVersionLines(history: Element) {
	function find(scope: Element | null, selector: string): Element {
		const match = scope?.querySelector(selector);
		if (!match) throw new Error(`Missing file history element: ${selector}`);

		return match;
	}

	function linesBelow(element: Element, line: Element) {
		const middle = (box: DOMRect) => (box.top + box.bottom) / 2;
		const box = line.getBoundingClientRect();
		const offset = middle(element.getBoundingClientRect()) - middle(box);

		return Math.round(offset / box.height);
	}

	const name = Array.from(history.querySelectorAll("span")).find(
		(span) => span.textContent === "retry.ts",
	);
	if (!name) throw new Error("Missing the file's name in its history");

	const close = find(history, 'button[aria-label="Close file history"]');
	const versions = Array.from(
		history.querySelectorAll('[role="option"]'),
	).filter((option) => option.querySelector("time") !== null);

	return {
		header: linesBelow(close, name),
		versions: versions.map((option) => {
			const subject = find(option, '[data-testid="file-change-summary"]');
			return {
				author: linesBelow(
					find(option, '[data-testid="file-change-author"]'),
					subject,
				),
				date: linesBelow(find(option, "time"), subject),
			};
		}),
	};
}
