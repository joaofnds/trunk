import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { openTab } from "../../__tests__/helpers/staging/commit-form.js";
import { stageDuringARead } from "../../__tests__/helpers/staging/reads-in-flight.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	actionOn,
	fileRow,
	filesIn,
	filterFiles,
	pressOn,
	rowOf,
	sectionOf,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { CommandName } from "../../lib/invoke.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({ unstaged: [makeFile("README.md")] });
});

describe(StagingPanel, () => {
	it("reports a failed stage and gives the file its stage action back", async () => {
		host.refuses("stage_file", {
			code: "git_locked",
			message: "the index is locked",
		});
		await host.open();

		await pressOn(fileRow("README.md"), "Stage file");

		expect(errorsShown()).toEqual([
			"Could not stage the files: the index is locked",
		]);
		expect(actionOn(fileRow("README.md"), "Stage file")).toBeEnabled();
	});

	it("goes on saying that nothing is staged while other files change", async () => {
		await host.open();
		await openTab("Stash");
		await press("Stash");
		host.holds({ unstaged: [makeFile("README.md"), makeFile("src/main.ts")] });

		await host.reportChange();

		expect(filesIn("unstaged")).toEqual(["README.md", "src/main.ts"]);
		expect(
			screen.getByText("Nothing to stash. Stage changes first."),
		).toBeInTheDocument();
	});

	it.each<[string, CommandName, string, string]>([
		["Stage all changes", "stage_all", "README.md", "Stage file"],
		["Unstage all", "unstage_all", "src/main.ts", "Unstage file"],
		["Discard all changes", "discard_all", "README.md", "Stage file"],
	])(
		"holds the files %s moves busy until it finishes",
		async (button, command, path, action) => {
			host.holds({
				unstaged: [makeFile("README.md")],
				staged: [makeFile("src/main.ts", "New")],
			});
			host.dialog.confirms();
			const running = host.holdNextReply(command);
			await host.open();

			await press(button);
			const whileRunning = actionOn(fileRow(path), action);
			running.release(null);
			await repliesShown();

			expect(whileRunning).toBeNull();
			expect(actionOn(fileRow(path), action)).toBeEnabled();
		},
	);

	describe("when the diffs hide whitespace changes", () => {
		const respaced = {
			...makeFile("src/item.ts"),
			hidden_whitespace_changes: 2,
		};
		const reindented = {
			...makeFile("docs/note.md"),
			hidden_whitespace_changes: 1,
		};

		it.each([
			["Stage all changes, including 3 hidden whitespace changes"],
			["Discard all changes, including 3 hidden whitespace changes"],
			["Unstage all, including 1 hidden whitespace change"],
		])("offers to %s", async (name) => {
			host.holds({ unstaged: [respaced, reindented], staged: [reindented] });

			await host.open();

			expect(screen.getByRole("button", { name })).toHaveAttribute(
				"data-tooltip",
				name,
			);
		});

		it("counts them only in the files a filter leaves", async () => {
			host.holds({ unstaged: [respaced, reindented] });
			await host.open();

			await filterFiles("docs/");

			expect(
				screen.getByRole("button", {
					name: "Stage 1 Match, including 1 hidden whitespace change",
				}),
			).toBeInTheDocument();
		});
	});

	describe("when a filter hides some files", () => {
		const hidden = makeFile("docs/note.md");
		const hit = makeFile("src/item.ts");

		beforeEach(async () => {
			host.holds({ unstaged: [hit, hidden], staged: [hidden] });
			host.leavesAfter("stage_files", {
				unstaged: [hidden],
				staged: [hidden, hit],
			});
			await host.open();
			await filterFiles("src/");
		});

		it("lists only the files that match", () => {
			expect(filesIn("unstaged")).toEqual(["src/item.ts"]);
		});

		it("stages only the files that match", async () => {
			await press("Stage 1 Match");

			expect(host.writes).toEqual([
				["stage_files", { path: "/repo", filePaths: ["src/item.ts"] }],
			]);
		});

		it("keeps the filter and counts the matches against the whole list", async () => {
			await press("Stage 1 Match");

			expect(screen.getByRole("textbox", { name: "Filter files" })).toHaveValue(
				"src/",
			);
			expect(within(sectionOf("staged")).getByText("1 of 2")).toBeVisible();
		});

		it("names the whole index on the commit button", async () => {
			await press("Stage 1 Match");

			expect(
				screen.getByRole("button", { name: "Commit 2 Staged Files" }),
			).toBeVisible();
		});
	});

	describe("when a name outside UTF-8 reads like another file's", () => {
		it("stages the file by its bytes", async () => {
			const bytes = [110, 45, 255];
			const twin = makeFile(String.raw`n-\xff`, "New");
			host.holds({ unstaged: [twin, { ...twin, path_bytes: bytes }] });
			await host.open();

			await pressOn(rowOf(screen.getByText("Byte escapes")), "Stage file");

			expect(host.writes).toEqual([
				["stage_file", { path: "/repo", filePath: bytes }],
			]);
		});

		it("stages both when a filter matches them", async () => {
			const bytes = [110, 45, 255];
			const twin = makeFile(String.raw`n-\xff`, "New");
			host.holds({ unstaged: [twin, { ...twin, path_bytes: bytes }] });
			await host.open();
			await filterFiles("n-");

			await press("Stage 2 Matches");

			expect(host.writes).toEqual([
				["stage_files", { path: "/repo", filePaths: [twin.path, bytes] }],
			]);
		});

		it("stages the folder by its bytes", async () => {
			const bytes = [255, 47, 97];
			const twin = makeFile(String.raw`\xff/a`, "New");
			host.holds({ unstaged: [twin, { ...twin, path_bytes: bytes }] });
			await host.open({ treeViewEnabled: true });
			const folder = screen.getByRole("treeitem", {
				name: /Byte escapes/,
				expanded: true,
			});

			await pressOn(folder, "Stage directory");

			expect(host.writes).toEqual([
				["stage_files", { path: "/repo", filePaths: [bytes] }],
			]);
		});
	});

	describe("when a status read is under way as a file is staged", () => {
		const before = { unstaged: [makeFile("README.md")] };
		const after = { staged: [makeFile("README.md")] };

		it("keeps the file staged when that read answers from before the stage", async () => {
			const { read } = await stageDuringARead(host);

			read.release({ staged: [], conflicted: [], ...before });
			await repliesShown();

			expect(filesIn("staged")).toEqual(["README.md"]);
		});

		it("holds the file busy until a read from after the stage answers", async () => {
			const { read, next } = await stageDuringARead(host);
			read.release({ staged: [], conflicted: [], ...before });
			await repliesShown();
			const whileReading = actionOn(fileRow("README.md"), "Unstage file");

			next.release({ unstaged: [], conflicted: [], ...after });
			await repliesShown();

			expect(whileReading).toBeNull();
			expect(actionOn(fileRow("README.md"), "Unstage file")).toBeEnabled();
		});
	});
});
