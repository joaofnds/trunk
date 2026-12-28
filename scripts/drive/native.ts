#!/usr/bin/env bun

import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Instance } from "./client.js";
import { findInNarrowCommitPane } from "./native/commit-message-find.js";
import { cutAFolderAtItsStart, writeDeepFile } from "./native/cut-folder.js";
import { deleteBranches } from "./native/delete-branch.js";
import {
	findInDiffKeepsItsViewport,
	writeLongFile,
} from "./native/diff-find.js";
import { findFromTheMenuBar } from "./native/history-find.js";
import { openAnotherRepository } from "./native/open-repository.js";
import {
	aimAtTheDiff,
	ignoreTheUsersPointer,
	openALink,
	writePointedAtFiles,
} from "./native/pointer.js";
import { seedRepositories } from "./native/repositories.js";
import { readTheResetSubmenu } from "./native/reset-submenu.js";
import { selectCode, writeSelectedRows } from "./native/text-selection.js";
import { editTheSummary, keepTheSummaryAsTyped } from "./native/typing.js";
import { undoAndRedoFromTheKeyboard } from "./native/undo-redo.js";
import { floatNothingOverASelection } from "./native/web-features.js";
import { comeBackAfterARestart, resizeAndLeave } from "./native/window.js";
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
const repositories = seedRepositories({ work, fixture });
// Before the app opens the repository, since a busy fseventsd can lose the event
// of a file written while it runs.
for (const write of [
	writeLongFile,
	writePointedAtFiles,
	writeSelectedRows,
	writeDeepFile,
]) {
	write(repositories.other);
}

await driveScenario(
	{ logger, work, deadlineMs: DEADLINE_MS },
	async ({ launch, relaunch }) => {
		const app = await launch({ binary, repo: repositories.repo });
		await app.until(
			`window.__trunkDrive.list("button").includes("Commit") || null`,
		);

		// Delete runs on the launched repository, before Open switches away from
		// it, and Find runs after every other step but the restart, since the search
		// field it focuses takes the picker's Meta+R. Each step reports its own
		// failure and the next still runs.
		for (const step of [
			ignoreTheUsersPointer,
			deleteBranches,
			undoAndRedoFromTheKeyboard,
			readTheResetSubmenu,
			findInNarrowCommitPane,
			openAnotherRepository,
			findInDiffKeepsItsViewport,
			aimAtTheDiff,
			openALink,
			selectCode,
			floatNothingOverASelection,
			cutAFolderAtItsStart,
			editTheSummary,
			keepTheSummaryAsTyped,
			resizeAndLeave,
			findFromTheMenuBar,
			(running: Instance) =>
				comeBackAfterARestart(repositories, () => relaunch(running, binary)),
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
