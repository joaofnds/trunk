import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aConflict, makeFile } from "../../__tests__/helpers/factories.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	resolvedCall,
	StagingHost,
} from "../../__tests__/helpers/staging/staging-host.js";
import {
	actionOn,
	filesIn,
	filterFiles,
	folderRow,
	pressOn,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { CommandError } from "../../lib/command-replies.js";
import StagingPanel from "./StagingPanel.svelte";

const LOCKED: CommandError = {
	code: "git_error",
	message: "the index is locked",
};
const CONFLICTS = ["src/a.ts", "src/b.ts", "docs/c.md"].map(aConflict);

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.stops(aMerge());
	host.holds({
		conflicted: CONFLICTS,
		staged: [makeFile("src/main.ts", "New")],
	});
});

describe(StagingPanel, () => {
	describe("marking every conflict resolved", () => {
		it("marks every conflicted file in one index update", async () => {
			await host.open();

			await press("Mark All Resolved");

			expect(host.writes).toEqual([
				resolvedCall("src/a.ts", "src/b.ts", "docs/c.md"),
			]);
		});

		it("holds the files busy until it finishes", async () => {
			const running = host.holdNextReply("mark_conflicts_resolved");
			await host.open({ treeViewEnabled: true });

			await press("Mark All Resolved");
			const whileRunning = actionOn(folderRow("src (2)"), "Stage directory");
			running.release();
			await repliesShown();

			expect(whileRunning).toBeNull();
			expect(actionOn(folderRow("src (2)"), "Stage directory")).toBeEnabled();
		});

		it("reports an index it could not write", async () => {
			host.refuses("mark_conflicts_resolved", LOCKED);
			await host.open();

			await press("Mark All Resolved");

			expect(errorsShown()).toEqual([
				"Could not mark the files resolved: the index is locked",
			]);
			expect(filesIn("conflicted")).toHaveLength(3);
		});

		it("reports a status it could not read back", async () => {
			await host.open();
			host.refuses("get_status", LOCKED);

			await press("Mark All Resolved");

			expect(errorsShown()).toEqual([
				"Could not refresh the status: the index is locked",
			]);
		});

		describe("when a filter hides some conflicts", () => {
			beforeEach(async () => {
				await host.open();
				await filterFiles("docs/");
			});

			it("counts the matches against every conflict", () => {
				expect(filesIn("conflicted")).toEqual(["docs/c.md"]);
				expect(screen.getByText("1 of 3")).toBeVisible();
			});

			it("resolves only the conflicts that match", async () => {
				await press("Resolve 1 Match");

				expect(host.writes).toEqual([resolvedCall("docs/c.md")]);
			});
		});

		describe("when a file has Output the user typed but never saved", () => {
			it("changes nothing until the user agrees to stage the working file", async () => {
				host.drafts("src/b.ts", "unsaved");
				await host.open();

				await press("Mark All Resolved");

				expect(host.dialog.questions).toEqual([
					expect.stringContaining("src/b.ts"),
				]);
				expect(host.dialog.confirmButtons).toEqual(["Stage Working Files"]);
				expect(host.writes).toEqual([]);
				expect(host.draftOf("src/b.ts")).toBe("unsaved");
			});
		});
	});

	describe("resolving a folder", () => {
		beforeEach(() => host.open({ treeViewEnabled: true }));

		it("resolves the folder's conflicts from its menu in one index update", async () => {
			await host.chooseOn(folderRow("src (2)"), "Resolve All (2)");

			expect(host.writes).toEqual([resolvedCall("src/a.ts", "src/b.ts")]);
		});

		it("resolves the folder's conflicts from its stage action in one index update", async () => {
			await pressOn(folderRow("src (2)"), "Stage directory");

			expect(host.writes).toEqual([resolvedCall("src/a.ts", "src/b.ts")]);
		});

		// The folder holds a file the merge staged beside its two conflicts, and
		// unstaging it would drop the incoming side.
		it("offers nothing that touches the folder's staged files", async () => {
			await host.openMenuOn(folderRow("src (2)"));

			expect(host.contextMenu.groups()).toEqual([
				["Copy Relative Path", "Copy Absolute Path"],
				["Resolve All (2)"],
			]);
		});

		it("resolves only the files the open menu named when another conflict arrives", async () => {
			await host.openMenuOn(folderRow("src (2)"));
			host.holds({ conflicted: [...CONFLICTS, aConflict("src/new.ts")] });
			await host.reportChange();

			await host.choose("Resolve All (2)");

			expect(folderRow("src (3)")).toBeVisible();
			expect(host.writes).toEqual([resolvedCall("src/a.ts", "src/b.ts")]);
		});

		it("holds the folder's files busy until it finishes", async () => {
			const running = host.holdNextReply("mark_conflicts_resolved");

			await host.chooseOn(folderRow("src (2)"), "Resolve All (2)");
			const whileRunning = actionOn(folderRow("src (2)"), "Stage directory");
			running.release();
			await repliesShown();

			expect(whileRunning).toBeNull();
			expect(actionOn(folderRow("src (2)"), "Stage directory")).toBeEnabled();
		});

		it("reports an index it could not write", async () => {
			host.refuses("mark_conflicts_resolved", LOCKED);

			await host.chooseOn(folderRow("src (2)"), "Resolve All (2)");

			expect(errorsShown()).toEqual([
				"Could not mark the files resolved: the index is locked",
			]);
			expect(filesIn("conflicted")).toHaveLength(3);
		});
	});
});
