import Laptop from "@lucide/svelte/icons/laptop";
import Share2 from "@lucide/svelte/icons/share-2";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import SectionList from "./SectionList.svelte";

const GENERAL = { id: "general", name: "General", icon: Laptop };
const SHARING = { id: "sharing", name: "Sharing", icon: Share2 };

/** A list of the two sections with `selected` shown, which keeps the id of every
 *  section it is asked to show. */
function sections(selected: typeof GENERAL) {
	const shown: string[] = [];
	render(SectionList, {
		props: {
			label: "Settings sections",
			sections: [GENERAL, SHARING],
			selected,
			onselect: (section) => shown.push(section.id),
		},
	});

	return {
		shown,
		list: screen.getByRole("listbox", { name: "Settings sections" }),
	};
}

describe("SectionList", () => {
	it("lists each section by its name", () => {
		sections(GENERAL);

		expect(
			screen.getAllByRole("option").map((o) => o.textContent?.trim()),
		).toEqual(["General", "Sharing"]);
	});

	it("marks the section on show as selected", () => {
		sections(SHARING);

		expect(screen.getByRole("option", { name: "Sharing" })).toHaveAttribute(
			"aria-selected",
			"true",
		);
	});

	it("is a keyed list, which lifts the section on show in the neutral key fill while it holds the focus", () => {
		const { list } = sections(GENERAL);

		expect(list).toHaveClass("keyed-list");
	});

	it("asks to show a section when it is pressed", async () => {
		const { shown } = sections(GENERAL);

		await fireEvent.click(screen.getByRole("option", { name: "Sharing" }));

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the next section on the down arrow", async () => {
		const { shown, list } = sections(GENERAL);

		await fireEvent.keyDown(list, { key: "ArrowDown" });

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the previous section on the up arrow", async () => {
		const { shown, list } = sections(SHARING);

		await fireEvent.keyDown(list, { key: "ArrowUp" });

		expect(shown).toEqual(["general"]);
	});

	describe("when the section on show is the last", () => {
		it("stays on it past the end", async () => {
			const { shown, list } = sections(SHARING);

			await fireEvent.keyDown(list, { key: "ArrowDown" });

			expect(shown).toEqual([]);
		});
	});

	describe("when the section on show is the first", () => {
		it("stays on it before the start", async () => {
			const { shown, list } = sections(GENERAL);

			await fireEvent.keyDown(list, { key: "ArrowUp" });

			expect(shown).toEqual([]);
		});
	});

	describe("when a row takes the focus", () => {
		it("hands it back to the list, which holds the arrow keys", () => {
			const { list } = sections(GENERAL);

			screen.getByRole("option", { name: "Sharing" }).focus();

			expect(list).toHaveFocus();
		});
	});
});
