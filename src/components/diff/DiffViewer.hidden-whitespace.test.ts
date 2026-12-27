import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import { hidingWhitespace } from "../../__tests__/helpers/diff/hiding-whitespace.js";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { press } from "../../__tests__/helpers/press-button.js";
import DiffViewer from "./DiffViewer.svelte";

describe(DiffViewer, () => {
	describe("with whitespace changes left out of the diff", () => {
		it.each([
			[1, "1 whitespace change is hidden"],
			[3, "3 whitespace changes are hidden"],
		])("says that %i of them is hidden", async (changes, words) => {
			await showDiffViewer({ file: hidingWhitespace(changes) });

			expect(screen.getByText(words)).toBeInTheDocument();
		});

		it("shows them again", async () => {
			FakePreferences.install();
			const preferences = preferencesWith({ ignoreWhitespace: true });
			await showDiffViewer({ preferences, file: hidingWhitespace(1) });

			await press("Show Whitespace Changes");

			expect(preferences.ignoreWhitespace.value).toBe(false);
		});
	});

	it("says nothing about whitespace where none is hidden", async () => {
		await showDiffViewer({
			preferences: preferencesWith({ ignoreWhitespace: true }),
			file: hidingWhitespace(0),
		});

		expect(screen.queryByText(/hidden/)).toBeNull();
	});
});
