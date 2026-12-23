#!/usr/bin/env bun
/**
 * The drive route's native paths (scripts/drive/native/), each on its own, on
 * one drive instance, which never becomes the active application. Run by
 * `just drive-native`.
 *
 * Usage: bun scripts/drive/native.ts <drive binary> <fixture repository> <activation logger>
 */

import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { findInNarrowCommitPane } from "./native/commit-message-find.js";
import { deleteBranches } from "./native/delete-branch.js";
import { findInDiffKeepsItsViewport } from "./native/diff-find.js";
import { findFromTheMenuBar } from "./native/history-find.js";
import { openAnotherRepository } from "./native/open-repository.js";
import { seedRepositories } from "./native/repositories.js";
import { readTheResetSubmenu } from "./native/reset-submenu.js";
import { undoAndRedoFromTheKeyboard } from "./native/undo-redo.js";
import { driveScenario } from "./scenario.js";

const DEADLINE_MS = 60_000;

const [binary, fixture, logger] = process.argv.slice(2);
if (!binary || !fixture || !logger) {
	console.error(
		"usage: bun scripts/drive/native.ts <binary> <fixture> <logger>",
	);
	process.exit(2);
}

const work = mkdtempSync(join(tmpdir(), "trunk-drive-native-"));
const repositories = seedRepositories(work, fixture);

await driveScenario(
	{ logger, work, deadlineMs: DEADLINE_MS },
	async (launch) => {
		const app = await launch(binary, repositories.repo);
		await app.until(
			`window.__trunkDrive.list("button").includes("Commit") || null`,
		);

		// Delete runs on the launched repository, before Open switches away from
		// it, and Find runs last, since the search field it focuses takes the
		// picker's Meta+R. Each step reports its own failure and the next still
		// runs.
		for (const step of [
			deleteBranches,
			undoAndRedoFromTheKeyboard,
			readTheResetSubmenu,
			findInNarrowCommitPane,
			openAnotherRepository,
			findInDiffKeepsItsViewport,
			findFromTheMenuBar,
		]) {
			try {
				await step(app, repositories);
			} catch (error) {
				console.error(`${step.name} failed:`, error);
				process.exitCode = 1;
			}
		}
	},
);
