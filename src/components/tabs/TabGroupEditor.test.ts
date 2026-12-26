import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	groupNameField,
	showGroupEditor,
} from "../../__tests__/helpers/tabs/shown-group-editor.js";
import TabGroupEditor from "./TabGroupEditor.svelte";

describe(TabGroupEditor, () => {
	it("shows the group's name, ready to type over", () => {
		showGroupEditor();

		expect({
			value: groupNameField().value,
			selected: [
				groupNameField().selectionStart,
				groupNameField().selectionEnd,
			],
			focused: document.activeElement,
		}).toEqual({ value: "work", selected: [0, 4], focused: groupNameField() });
	});

	it("renames the group as the name is typed", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.input(groupNameField(), { target: { value: "web" } });

		expect(edits.names).toEqual(["web"]);
	});

	it("offers the eight lane colors by name", () => {
		showGroupEditor();

		const colors = screen.getByRole("group", { name: "Color" });
		const names = Array.from(colors.querySelectorAll("button")).map((swatch) =>
			swatch.getAttribute("aria-label"),
		);

		expect(names).toEqual([
			"Blue",
			"Orange",
			"Pink",
			"Purple",
			"Green",
			"Cyan",
			"Teal",
			"Grey",
		]);
	});

	it("marks the group's own color as chosen", () => {
		showGroupEditor();

		expect(screen.getByRole("button", { name: "Purple" })).toHaveAttribute(
			"aria-pressed",
			"true",
		);
	});

	it("recolors the group from a swatch", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Green" }));

		expect(edits.colors).toEqual([4]);
	});

	it("fills each swatch with its lane color", () => {
		showGroupEditor();

		const lane = screen
			.getByRole("button", { name: "Cyan" })
			.parentElement?.style.getPropertyValue("--lane");

		expect(lane).toBe("var(--lane-5)");
	});

	it("moves the group the way it can go", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Move Left" }));
		await fireEvent.click(screen.getByRole("button", { name: "Move Right" }));

		expect(edits.moves).toEqual([1]);
	});

	it("ungroups the tabs on Ungroup", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));

		expect(edits.ungrouped).toBe(1);
	});

	it("closes the group on Close Group", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Close Group" }));

		expect(edits.groupsClosed).toBe(1);
	});

	it("closes on Enter in the name field", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.keyDown(groupNameField(), { key: "Enter" });

		expect(edits.closed).toBe(1);
	});

	it("closes on Escape", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.keyDown(groupNameField(), { key: "Escape" });

		expect(edits.closed).toBe(1);
	});

	it("closes on a press outside it", async () => {
		const { edits, outside } = showGroupEditor();

		await fireEvent.pointerDown(outside);

		expect(edits.closed).toBe(1);
	});

	it("stays open on a press inside it", async () => {
		const { edits } = showGroupEditor();

		await fireEvent.pointerDown(screen.getByRole("button", { name: "Blue" }));

		expect(edits.closed).toBe(0);
	});

	describe("while an input method composes the name", () => {
		it.each(["Enter", "Escape"])(
			"leaves %s to the input method",
			async (key) => {
				const { edits } = showGroupEditor();

				await fireEvent.keyDown(groupNameField(), { key, isComposing: true });

				expect(edits.closed).toBe(0);
			},
		);
	});
});
