import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aConflict, makeFile } from "../../__tests__/helpers/factories.js";
import { FakeMessageEditor } from "../../__tests__/helpers/fake-message-editor.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	buttonStates,
	fileRow,
	filesIn,
	filesListed,
	pressOn,
} from "../../__tests__/helpers/staging/staging-panel.js";
import { displayPath, pathKey } from "../../lib/files/file-status.js";
import type { CommandName } from "../../lib/invoke.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.stops(aMerge());
	host.seedResponse("get_merge_message", "Merge branch 'feature'");
	host.holds({ staged: [makeFile("src/main.ts", "New")] });
});

describe(StagingPanel, () => {
	describe("when every conflict of a merge is resolved", () => {
		it("opens the editor on the message git wrote", async () => {
			const editor = new FakeMessageEditor("edited message");
			await host.open({ onopenmessageeditor: editor.open });

			await press("Commit Merge");

			expect(editor.opened).toEqual([
				{ message: "Merge branch 'feature'", title: "Merge Commit Message" },
			]);
		});

		it("commits the merge with the message the user wrote", async () => {
			const editor = new FakeMessageEditor("edited message");
			await host.open({ onopenmessageeditor: editor.open });

			await press("Commit Merge");

			expect(host.writes).toEqual([
				["merge_continue", { path: "/repo", message: "edited message" }],
			]);
		});

		it("commits nothing when the editor is cancelled", async () => {
			const editor = new FakeMessageEditor(null);
			await host.open({ onopenmessageeditor: editor.open });

			await press("Commit Merge");

			expect(editor.opened).toHaveLength(1);
			expect(host.writes).toEqual([]);
		});

		it.each<{ running: string; other: string; command: CommandName }>([
			{
				running: "Commit Merge",
				other: "Abort Merge",
				command: "merge_continue",
			},
			{ running: "Abort Merge", other: "Commit Merge", command: "merge_abort" },
		])(
			"shows $running as busy under its own label and holds $other while it runs",
			async ({ running, other, command }) => {
				host.dialog.confirms();
				host.holdNextReply(command);
				const editor = new FakeMessageEditor("edited message");
				await host.open({ onopenmessageeditor: editor.open });

				await press(running);

				expect(buttonStates(running, other)).toEqual([
					{ name: running, busy: true, disabled: false },
					{ name: other, busy: false, disabled: true },
				]);
			},
		);
	});

	describe("when a merge stops at a conflict", () => {
		it("counts the conflicts and offers to resolve them in a narrow pane", async () => {
			stubLayout({ width: 200, height: 700 });
			host.holds({ conflicted: [aConflict("src/a.ts")] });

			await host.open();

			expect(screen.getByText("1 conflict")).toBeVisible();
			expect(
				screen.getByRole("button", { name: "Mark All Resolved" }),
			).toBeVisible();
		});

		it("hides an empty unstaged list", async () => {
			host.holds({ conflicted: [aConflict("src/a.ts")] });

			await host.open();

			expect(filesIn("conflicted")).toEqual(["src/a.ts"]);
			expect(screen.queryByTestId("staging-unstaged-section")).toBeNull();
		});

		it("lists no file before it can show the merge above them, so no row moves under the pointer", async () => {
			host.holds({ conflicted: [aConflict("src/a.ts")] });
			host.holdNextReply("get_operation_state");

			await host.open();

			expect(filesListed()).toEqual([]);
		});

		it("lists the files even when the merge itself cannot be read", async () => {
			host.holds({ conflicted: [aConflict("src/a.ts")] });
			host.refuses("get_operation_state", {
				code: "git_error",
				message: "unreadable",
			});

			await host.open();

			expect(filesListed()).toEqual(["src/a.ts"]);
		});

		it("lists the user's own edits beside the conflicts", async () => {
			host.holds({
				conflicted: [aConflict("src/a.ts")],
				unstaged: [makeFile("notes.md")],
			});

			await host.open();

			expect(filesIn("conflicted")).toEqual(["src/a.ts"]);
			expect(filesIn("unstaged")).toEqual(["notes.md"]);
		});

		it("moves a staged conflict into the staged list before the status answers", async () => {
			host.holds({
				conflicted: [aConflict("src/a.ts")],
				staged: [makeFile("src/main.ts", "New")],
			});
			await host.open();
			host.holdNextReply("get_status");

			await pressOn(fileRow("src/a.ts"), "Stage file");

			expect(filesIn("staged")).toContain("src/a.ts");
			expect(screen.queryByTestId("staging-conflicted-section")).toBeNull();
		});

		it("moves on from the open conflict once it is marked resolved", async () => {
			const left: [path: string, section: string][] = [];
			host.holds({ conflicted: [aConflict("src/a.ts")] });
			await host.open({
				selected: { path: pathKey("src/a.ts"), kind: "conflicted" },
				onfileadvance: (path, section) =>
					left.push([displayPath(path), section]),
			});

			await pressOn(fileRow("src/a.ts"), "Stage file");

			expect(left).toEqual([["src/a.ts", "conflicted"]]);
		});
	});
});
