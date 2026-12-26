import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	GENERAL,
	SHARING,
	showSections,
} from "../../__tests__/helpers/ui/shown-section-list.js";
import SectionList from "./SectionList.svelte";

describe(SectionList, () => {
	it("lists each section by its name", () => {
		showSections(GENERAL);

		expect(
			screen.getAllByRole("option").map((o) => o.textContent?.trim()),
		).toEqual(["General", "Sharing"]);
	});

	it("marks the section on show as selected", () => {
		showSections(SHARING);

		expect(screen.getByRole("option", { name: "Sharing" })).toHaveAttribute(
			"aria-selected",
			"true",
		);
	});

	it("is a keyed list, which lifts the section on show in the neutral key fill while it holds the focus", () => {
		const { list } = showSections(GENERAL);

		expect(list).toHaveClass("keyed-list");
	});

	it("asks to show a section when it is pressed", async () => {
		const { shown } = showSections(GENERAL);

		await fireEvent.click(screen.getByRole("option", { name: "Sharing" }));

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the next section on the down arrow", async () => {
		const { shown, list } = showSections(GENERAL);

		await fireEvent.keyDown(list, { key: "ArrowDown" });

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the previous section on the up arrow", async () => {
		const { shown, list } = showSections(SHARING);

		await fireEvent.keyDown(list, { key: "ArrowUp" });

		expect(shown).toEqual(["general"]);
	});

	describe("when the section on show is the last", () => {
		it("stays on it past the end", async () => {
			const { shown, list } = showSections(SHARING);

			await fireEvent.keyDown(list, { key: "ArrowDown" });

			expect(shown).toEqual([]);
		});
	});

	describe("when the section on show is the first", () => {
		it("stays on it before the start", async () => {
			const { shown, list } = showSections(GENERAL);

			await fireEvent.keyDown(list, { key: "ArrowUp" });

			expect(shown).toEqual([]);
		});
	});

	describe("when a row takes the focus", () => {
		it("hands it back to the list, which holds the arrow keys", () => {
			const { list } = showSections(GENERAL);

			screen.getByRole("option", { name: "Sharing" }).focus();

			expect(list).toHaveFocus();
		});
	});
});
