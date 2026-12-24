#!/usr/bin/env bun
/**
 * The drive route end to end. Two drive instances run side by side, each on its
 * own copy of a fixture repository. Each shows the commits git lists, read back
 * through the socket alone. A commit typed into one and pressed through its
 * Commit button lands in that repository's git log, and leaves the other
 * instance's repository, prefs and review store byte-identical. The page is set
 * to keep drawing while other windows cover it, and runs an animation frame. A
 * PNG of the committing window shows the interface rather than a black frame. Neither
 * instance ever becomes the active application, by the log the activation
 * logger (activations.swift) keeps from launch to quit. Run by
 * `just drive-smoke`.
 *
 * Usage: bun scripts/drive/smoke.ts <drive binary> <fixture repository> <activation logger>
 */

import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Instance } from "./client.js";
import { changedBetween, fingerprint } from "./fingerprint.js";
import { check, driveScenario, gitLog } from "./scenario.js";

const DEADLINE_MS = 60_000;
const SUMMARY = "feat: commit typed through the drive route";

const [binary, fixture, logger] = process.argv.slice(2);
if (!binary || !fixture || !logger) {
	console.error(
		"usage: bun scripts/drive/smoke.ts <binary> <fixture> <logger>",
	);
	process.exit(2);
}

const work = mkdtempSync(join(tmpdir(), "trunk-drive-repos-"));
const committing = join(work, "committing");
const bystander = join(work, "bystander");
cpSync(fixture, committing, { recursive: true });
cpSync(fixture, bystander, { recursive: true });
writeFileSync(
	join(committing, "drive-note.txt"),
	"typed through the drive route\n",
);
const expected = gitLog(bystander).sort();

await driveScenario(
	{ logger, work, deadlineMs: DEADLINE_MS },
	async ({ launch }) => {
		const committer = await launch({ binary, repo: committing });
		const watcher = await launch({ binary, repo: bystander });

		const rows = await watcher.commitRows();
		const shown = rows.sort();
		check(JSON.stringify(shown) === JSON.stringify(expected), {
			ok: `the graph shows ${shown.length} commits`,
			failure: `expected ${JSON.stringify(expected)}\nshown    ${JSON.stringify(shown)}`,
		});
		await committer.commitRows();
		const before = fingerprint(bystander, join(watcher.dir, "data"));
		const ownBefore = fingerprint(join(committer.dir, "data"));

		await commitThroughTheForm(committer);

		const logged = gitLog(committing)[0];
		check(logged === SUMMARY, {
			ok: "the commit typed and pressed through the form is in git log",
			failure: `git log's newest commit is "${logged}"`,
		});
		const changed = changedBetween(
			before,
			fingerprint(bystander, join(watcher.dir, "data")),
		);
		check(changed.length === 0, {
			ok: `the other instance's ${before.size} repository, prefs and review store files are unchanged`,
			failure: `changed under the other instance: ${changed.join(", ")}`,
		});
		// Not a check: whether the committing instance wrote its own prefs or review
		// store says whether the line above could have caught a write to the wrong one.
		const own = changedBetween(
			ownBefore,
			fingerprint(join(committer.dir, "data")),
		);
		console.log(
			`info: the committing instance changed ${own.length} of its own data files${own.length > 0 ? `: ${own.join(", ")}` : ""}`,
		);

		await drawsWhileCovered(committer);
		await showsTheUi(committer);
	},
);

/** Stages the change, types the summary and presses Commit, as a user does,
 *  and returns once the graph shows the new commit. The working-tree row shows
 *  the typed summary as its draft, so only a row ending in a short sha is the
 *  commit. */
async function commitThroughTheForm(instance: Instance): Promise<void> {
	await instance.click({ role: "button", name: "Stage all changes" });
	await instance.until(
		`window.__trunkDrive.list("button").includes("Staged files 1") || null`,
	);
	await instance.type({ role: "textbox", name: "Summary (required)" }, SUMMARY);
	await instance.click({ role: "button", name: "Commit" });
	await instance.until(
		`window.__trunkDrive.list("option").some((name) => name.startsWith(${JSON.stringify(SUMMARY)}) && / [0-9a-f]{7}$/.test(name)) || null`,
	);
}

/** Checks the page keeps drawing while other windows cover the drive window,
 *  which is where it sits, since a page that stops drawing stalls every
 *  transition and leaves a snapshot behind what the page holds. A frame
 *  running says something about a covered page only when the window is covered
 *  now, which depends on the user's windows, so the run says which it saw. */
async function drawsWhileCovered(instance: Instance): Promise<void> {
	const drawing = await instance.request({ op: "drawing" });
	if (!isDrawing(drawing)) {
		throw new Error(`drawing answered ${JSON.stringify(drawing)}`);
	}
	check(drawing.whileCovered, {
		ok: "the page is set to keep drawing while other windows cover it",
		failure: `the page stops drawing while covered, so transitions stall (${instance.dir}/app.log says why)`,
	});

	const framed = await instance
		.evaluate(
			`new Promise((drawn) => requestAnimationFrame(() => drawn("drawn")))`,
		)
		.then(
			() => true,
			() => false,
		);
	const where = drawing.covered
		? "while other windows cover it"
		: "while part of it shows, which says nothing about a covered page";
	check(framed, {
		ok: `the page runs an animation frame ${where}`,
		failure: `the page ran no animation frame ${where}`,
	});
}

function isDrawing(
	value: unknown,
): value is { whileCovered: boolean; covered: boolean } {
	return (
		typeof value === "object" &&
		value !== null &&
		"whileCovered" in value &&
		typeof value.whileCovered === "boolean" &&
		"covered" in value &&
		typeof value.covered === "boolean"
	);
}

/** Writes a PNG of the window and checks it shows the interface, which a
 *  black frame, the failure a capture without the Screen Recording grant
 *  gives, cannot: an interface with text draws many colours. */
async function showsTheUi(instance: Instance): Promise<void> {
	const path = join(instance.dir, "window.png");
	await instance.request({ op: "snapshot", path });
	const colours = await coloursIn(instance, readFileSync(path));
	check(colours >= 16, {
		ok: `the snapshot shows the interface (${colours} colours)`,
		failure: `the snapshot at ${path} has ${colours} colours, so it is not the interface`,
	});
}

/** How many colours `png` holds, as the page decodes it. */
async function coloursIn(instance: Instance, png: Buffer): Promise<number> {
	const colours = await instance.evaluate(`(async () => {
		const bytes = Uint8Array.from(atob("${png.toString("base64")}"), (char) => char.charCodeAt(0));
		const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
		const canvas = new OffscreenCanvas(image.width, image.height);
		const drawing = canvas.getContext("2d");
		drawing.drawImage(image, 0, 0);
		const { data } = drawing.getImageData(0, 0, image.width, image.height);
		return new Set(new Uint32Array(data.buffer)).size;
	})()`);

	return Number(colours);
}
