import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	click,
	heading,
	line,
	output,
	paintedOutput,
	RESET,
	typeOutput,
} from "../../__tests__/helpers/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge-editor-host.js";
import {
	THREE_CURRENT,
	THREE_INCOMING,
	THREE_LINES,
} from "../../__tests__/helpers/merge-sides.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(THREE_LINES);
});

function choices(): HTMLElement | null {
	return screen.queryByRole("group", { name: "Resolve conflict 1" });
}

describe(MergeEditor, () => {
	describe("the choices in the Output", () => {
		it.each([
			["Take Current", THREE_CURRENT],
			["Take Incoming", THREE_INCOMING],
			[
				"Take Both",
				"first\nours one\nours two\nours three\ntheirs one\ntheirs two\ntheirs three\nlast\n",
			],
		])("resolve the conflict with %s", async (choice, resolved) => {
			await host.open();
			const group = screen.getByRole("group", { name: "Resolve conflict 1" });

			await click(within(group).getByRole("button", { name: choice }));

			expect(output()).toHaveValue(resolved);
			expect(choices()).toBeNull();
		});

		it("go once the Output is typed", async () => {
			await host.open();

			await typeOutput("typed");

			expect(choices()).toBeNull();
		});
	});

	it("marks each line with the side it was taken from", async () => {
		const container = await host.open();

		await click(line("theirs two"));

		const marks = Array.from(
			container.querySelectorAll<HTMLElement>(".output-line"),
		);
		expect(marks.map((mark) => mark.dataset.source)).toEqual([
			undefined,
			"theirs",
			undefined,
			undefined,
		]);
	});

	it("draws what the user types while its colors are pending", async () => {
		await host.open();

		await typeOutput("edited");

		expect(paintedOutput()).toBeVisible();
		expect(paintedOutput().textContent).toBe("edited\u200b");
	});

	describe("changing how text is shown", () => {
		let preferences: DiffPreferences;

		beforeEach(async () => {
			preferences = new DiffPreferences();
			await host.open({ diffPreferences: preferences });
			await typeOutput("[] local draft");
			await press("Toggle word wrap");
			await press("Show invisible characters");
		});

		it("applies to the Output and keeps what was typed", () => {
			expect(output()).toHaveAttribute("wrap", "soft");
			expect(paintedOutput().querySelector("[data-glyph]")).not.toBeNull();
			expect(output()).toHaveValue("[] local draft");
		});

		it("changes the setting every diff shares", () => {
			expect(preferences.wordWrap.value).toBe(true);
			expect(preferences.showInvisibles.value).toBe(true);
		});
	});

	describe("when the Output was typed", () => {
		const typed = "first\nmine\nlast\n";

		beforeEach(async () => {
			await host.open();
			await typeOutput(typed);
		});

		it("replaces it with a side the user confirms taking", async () => {
			host.dialog.confirms();

			await click(heading("incoming"));

			expect(output()).toHaveValue(THREE_INCOMING);
		});

		it("keeps it when the user declines to take a line", async () => {
			await click(line("theirs two"));

			expect(host.dialog.questions).toHaveLength(1);
			expect(output()).toHaveValue(typed);
			expect(line("theirs two")).toHaveAttribute("aria-pressed", "false");
		});

		it("keeps it when the user declines a reset", async () => {
			await press(RESET);

			expect(host.dialog.questions).toHaveLength(1);
			expect(output()).toHaveValue(typed);
		});
	});

	it("takes a side without asking while nothing is typed", async () => {
		await host.open();

		await click(heading("incoming"));

		expect(host.dialog.questions).toEqual([]);
	});
});
