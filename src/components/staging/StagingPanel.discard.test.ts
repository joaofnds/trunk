import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	actionOn,
	fileRow,
	filesIn,
	filterFiles,
	folderRow,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { CommandError } from "../../lib/command-replies.js";
import StagingPanel from "./StagingPanel.svelte";

const DENIED: CommandError = { code: "io_error", message: "permission denied" };

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({
		unstaged: [
			makeFile("src/a.ts"),
			makeFile("src/b.ts", "New"),
			makeFile("docs/c.md"),
		],
	});
	host.dialog.confirms();
});

describe(StagingPanel, () => {
	describe("discarding every change", () => {
		it("discards only the files the user confirmed", async () => {
			await host.open();

			await press("Discard all changes");

			expect(host.writes).toEqual([
				[
					"discard_all",
					{ path: "/repo", filePaths: ["src/a.ts", "src/b.ts", "docs/c.md"] },
				],
			]);
		});

		it("warns that the untracked file will be deleted", async () => {
			await host.open();

			await press("Discard all changes");

			expect(host.dialog.questions).toEqual([
				"Discard all changes to 3 files? This deletes 1 untracked file and cannot be undone.",
			]);
			expect(host.dialog.confirmButtons).toEqual(["Discard All"]);
		});

		it("names one discarded file in the singular", async () => {
			host.holds({ unstaged: [makeFile("README.md")] });
			await host.open();

			await press("Discard all changes");

			expect(toastsShown().map(({ message }) => message)).toEqual([
				"Discarded all changes (1 file)",
			]);
		});

		describe("when a filter hides the untracked file", () => {
			beforeEach(async () => {
				await host.open();
				await filterFiles("docs/");
				await press("Discard 1 match");
			});

			it("discards only the edit that matches", () => {
				expect(host.writes).toEqual([
					["discard_all", { path: "/repo", filePaths: ["docs/c.md"] }],
				]);
			});

			it("asks about the matches alone", () => {
				expect(host.dialog.questions).toEqual([
					"Discard all changes to 1 file matching the filter? This cannot be undone.",
				]);
				expect(host.dialog.confirmButtons).toEqual(["Discard 1 match"]);
			});
		});
	});

	describe("discarding a folder", () => {
		beforeEach(() => host.open({ treeViewEnabled: true }));

		function discardSrc() {
			return host.chooseOn(folderRow("src (2)"), "Discard All (2)");
		}

		it("discards the folder's changes in one index update", async () => {
			await discardSrc();

			expect(host.writes).toEqual([
				[
					"discard_files",
					{ path: "/repo", filePaths: ["src/a.ts", "src/b.ts"] },
				],
			]);
		});

		it("warns that the folder's untracked file will be deleted", async () => {
			await discardSrc();

			expect(host.dialog.questions).toEqual([
				"Discard all changes in src/ (2 files)? This deletes 1 untracked file and cannot be undone.",
			]);
			expect(host.dialog.confirmButtons).toEqual(["Discard"]);
		});

		it("holds the folder's files busy until the discard finishes", async () => {
			const running = host.holdNextReply("discard_files");

			await discardSrc();
			const whileRunning = actionOn(folderRow("src (2)"), "Stage directory");
			running.release();
			await repliesShown();

			expect(whileRunning).toBeNull();
			expect(actionOn(folderRow("src (2)"), "Stage directory")).toBeEnabled();
		});

		it("reports a failed discard and shows what it left behind", async () => {
			host.failsLeaving("discard_files", DENIED, {
				unstaged: [makeFile("src/b.ts", "New")],
			});

			await discardSrc();

			expect(errorsShown()).toEqual(["permission denied"]);
			expect(filesIn("unstaged")).toEqual(["src/b.ts"]);
		});
	});

	describe("discarding a file", () => {
		beforeEach(() => host.open());

		function discardA() {
			return host.chooseOn(fileRow("src/a.ts"), "Discard Changes");
		}

		it("discards that file alone", async () => {
			await discardA();

			expect(host.writes).toEqual([
				["discard_file", { path: "/repo", filePath: "src/a.ts" }],
			]);
		});

		it("holds the file busy until the discard finishes", async () => {
			const running = host.holdNextReply("discard_file");

			await discardA();
			const whileRunning = actionOn(fileRow("src/a.ts"), "Stage file");
			running.release();
			await repliesShown();

			expect(whileRunning).toBeNull();
			expect(actionOn(fileRow("src/a.ts"), "Stage file")).toBeEnabled();
		});

		it("reports a failed discard and shows what it left behind", async () => {
			host.failsLeaving("discard_file", DENIED, {
				unstaged: [makeFile("src/a.ts")],
			});

			await discardA();

			expect(errorsShown()).toEqual(["permission denied"]);
			expect(filesIn("unstaged")).toEqual(["src/a.ts"]);
		});
	});
});
