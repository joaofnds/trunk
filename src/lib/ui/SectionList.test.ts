import Laptop from "@lucide/svelte/icons/laptop";
import Share2 from "@lucide/svelte/icons/share-2";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import SectionList from "./SectionList.svelte";

const SECTIONS = [
	{ id: "general", name: "General", icon: Laptop },
	{ id: "sharing", name: "Sharing", icon: Share2 },
];

/** A list of the two sections with `selected` shown, which keeps every section
 *  it is asked to show. */
function sections(selected: string) {
	const shown: string[] = [];
	render(SectionList, {
		props: {
			label: "Settings sections",
			sections: SECTIONS,
			selected,
			onselect: (id) => shown.push(id),
		},
	});

	return {
		shown,
		list: screen.getByRole("listbox", { name: "Settings sections" }),
	};
}

describe("SectionList", () => {
	it("lists each section by its name", () => {
		sections("general");

		expect(
			screen.getAllByRole("option").map((o) => o.textContent?.trim()),
		).toEqual(["General", "Sharing"]);
	});

	it("marks the section on show as selected", () => {
		sections("sharing");

		expect(screen.getByRole("option", { name: "Sharing" })).toHaveAttribute(
			"aria-selected",
			"true",
		);
	});

	it("asks to show a section when it is pressed", async () => {
		const { shown } = sections("general");

		await fireEvent.click(screen.getByRole("option", { name: "Sharing" }));

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the next section on the down arrow", async () => {
		const { shown, list } = sections("general");

		await fireEvent.keyDown(list, { key: "ArrowDown" });

		expect(shown).toEqual(["sharing"]);
	});

	it("asks to show the previous section on the up arrow", async () => {
		const { shown, list } = sections("sharing");

		await fireEvent.keyDown(list, { key: "ArrowUp" });

		expect(shown).toEqual(["general"]);
	});

	describe("when the section on show is the last", () => {
		it("stays on it past the end", async () => {
			const { shown, list } = sections("sharing");

			await fireEvent.keyDown(list, { key: "ArrowDown" });

			expect(shown).toEqual([]);
		});
	});
});
