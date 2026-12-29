import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import {
	conflictRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import {
	output,
	scrollerOf,
	selectionIn,
	typeOutput,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { sidesOf } from "../../__tests__/helpers/merge/merge-sides.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { pathKey } from "../../lib/files/file-status.js";
import { MERGE_LINE_HEIGHT } from "../../lib/merge/merge-line-height.js";
import { CONFLICT_HEADER_HEIGHT } from "../../lib/merge/merge-side-rows.js";
import { TakenLines } from "../../lib/merge/taken-lines.js";
import MergeEditor from "./MergeEditor.svelte";

const CONTEXT = mergedRegion(...new Array<string>(100).fill("context"));
const NEXT = "Next conflict";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(
		sidesOf(
			CONTEXT,
			conflictRegion(["ours 1"], ["theirs 1"]),
			CONTEXT,
			conflictRegion(["ours 2"], ["theirs 2"]),
			CONTEXT,
			conflictRegion(["ours 3"], ["theirs 3"]),
			mergedRegion(""),
		),
	);
});

describe(MergeEditor, () => {
	describe("when the file holds several conflicts", () => {
		it("opens with the first conflict in the middle of the sides", async () => {
			const height = 300;
			stubLayout({ width: 400, height });

			await host.open();

			const header = 100 * MERGE_LINE_HEIGHT + CONFLICT_HEADER_HEIGHT / 2;
			expect(scrollerOf("current").scrollTop).toBe(header - height / 2);
		});

		it("offers the choices for the conflict stepped to", async () => {
			await host.open();

			await press(NEXT);

			expect(screen.getByText("2/3")).toBeVisible();
			expect(
				screen.getByRole("group", { name: "Resolve conflict 2" }),
			).toBeVisible();
		});

		it("counts the conflict the user scrolled back to", async () => {
			await host.open();
			await press(NEXT);
			await press(NEXT);
			// The editor takes no scroll for the user's until its own has settled.
			host.scheduler.drawFrame();

			output().scrollTop = 0;
			await fireEvent.scroll(output());
			host.scheduler.drawFrame();
			await repliesShown();

			expect(screen.getByText("1/3")).toBeVisible();
			expect(screen.getByRole("button", { name: NEXT })).toBeEnabled();
		});

		it("returns to the conflict, the scroll and the selection the user left", async () => {
			await host.open();
			await press(NEXT);
			await typeOutput("edited resolution");
			output().setSelectionRange(3, 8, "backward");
			output().scrollTop = 46;
			const sideTop = scrollerOf("current").scrollTop;

			await host.showFile("src/other.ts");
			await host.showFile("src/main.ts");

			expect(screen.getByText("2/3")).toBeVisible();
			expect(scrollerOf("current").scrollTop).toBe(sideTop);
			expect(output().scrollTop).toBe(46);
			expect(selectionIn(output())).toEqual([3, 8, "backward"]);
		});
	});

	it("returns to the conflict the user left for a draft that is no longer conflicted", async () => {
		host.picks.set(
			{ repo: "/repo", path: pathKey("src/other.ts") },
			"snapshot",
			{
				taken: TakenLines.NONE,
				draft: { text: "my unsaved output", typed: true },
			},
		);
		await host.open();
		await press(NEXT);

		await host.update({
			filePath: pathKey("src/other.ts"),
			unlistedDraft: true,
		});
		await host.update({
			filePath: pathKey("src/main.ts"),
			unlistedDraft: false,
		});

		expect(screen.getByText("2/3")).toBeVisible();
	});

	describe("stepping with the bracket keys", () => {
		beforeEach(() => {
			host.holds(
				sidesOf(
					conflictRegion(["a"], ["b"]),
					mergedRegion("middle"),
					conflictRegion(["c"], ["d"]),
				),
			);
		});

		it("moves the focus to the same kind of line in the next conflict", async () => {
			await host.open();
			const first = screen.getByRole("button", { name: "1 b" });
			first.focus();

			await fireEvent.keyDown(first, { key: "]", altKey: true });
			await repliesShown();

			expect(screen.getByRole("button", { name: "3 d" })).toHaveFocus();
			expect(screen.getByText("2/2")).toBeVisible();
		});

		it("goes back to the conflict before", async () => {
			await host.open();
			await press(NEXT);

			await fireEvent.keyDown(window, { key: "[" });

			expect(screen.getByText("1/2")).toBeVisible();
		});

		it("types the bracket in the Output", async () => {
			await host.open();
			output().focus();

			const typed = await fireEvent.keyDown(output(), { key: "]" });

			expect(typed).toBe(true);
			expect(screen.getByText("1/2")).toBeVisible();
		});

		it("stays put while the editor is in a tab out of sight", async () => {
			await host.open({ keysActive: false });

			await fireEvent.keyDown(window, { key: "]" });

			expect(screen.getByText("1/2")).toBeVisible();
		});

		it("steps while a tab out of sight has a dialog open", async () => {
			const tab = document.createElement("div");
			tab.className = "invisible";
			const dialog = document.createElement("dialog");
			dialog.open = true;
			tab.append(dialog);
			document.body.append(tab);
			onTestFinished(() => tab.remove());
			await host.open();

			await fireEvent.keyDown(window, { key: "]" });

			expect(screen.getByText("2/2")).toBeVisible();
		});
	});
});
