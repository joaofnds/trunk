import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { answerDialogs } from "../__tests__/helpers/answered-dialog.js";
import { ask } from "./dialog.js";

afterEach(() => {
	clearMocks();
});

describe(ask, () => {
	it("offers the action it names beside Cancel", async () => {
		const asked = answerDialogs(() => "Discard");

		const confirmed = await ask("Discard this hunk?", {
			title: "Discard Hunk",
			kind: "warning",
			okLabel: "Discard",
		});

		expect(confirmed).toBe(true);
		expect(asked).toEqual([
			{
				message: "Discard this hunk?",
				buttons: { OkCancelCustom: ["Discard", "Cancel"] },
			},
		]);
	});

	it("declines when the user presses Cancel", async () => {
		answerDialogs(() => "Cancel");

		const confirmed = await ask("Discard this hunk?", {
			title: "Discard Hunk",
			kind: "warning",
			okLabel: "Discard",
		});

		expect(confirmed).toBe(false);
	});

	it.each([
		["a line separator", "\u2028"],
		["a paragraph separator", "\u2029"],
		["a line feed", "\n"],
		["a bidi override", "\u202e"],
	])("shows %s in a name as a replacement character", async (_, mark) => {
		const asked = answerDialogs(() => "Delete");

		await ask(`Delete a${mark}b?`, {
			title: "Delete File",
			kind: "warning",
			okLabel: "Delete",
		});

		expect(asked).toMatchObject([{ message: "Delete a\ufffdb?" }]);
	});

	it("breaks the question only between the lines it was given", async () => {
		const asked = answerDialogs(() => "Mark Resolved");

		await ask(["Mark these resolved?", "", "a\nb", "c\u2028d"], {
			title: "Conflict Markers Remain",
			kind: "warning",
			okLabel: "Mark Resolved",
		});

		expect(asked).toMatchObject([
			{ message: "Mark these resolved?\n\na\ufffdb\nc\ufffdd" },
		]);
	});
});
