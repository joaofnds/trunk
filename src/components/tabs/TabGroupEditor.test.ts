import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import type { LaneColor } from "../../lib/lane-color.js";
import type { TabStep } from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import TabGroupEditor from "./TabGroupEditor.svelte";

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 3,
	folded: false,
	members: ["atlas"],
};

interface Edits {
	names: string[];
	colors: LaneColor[];
	moves: TabStep[];
	ungrouped: number;
	groupsClosed: number;
	closed: number;
}

function renderEditor(group: TabGroup = work) {
	const edits: Edits = {
		names: [],
		colors: [],
		moves: [],
		ungrouped: 0,
		groupsClosed: 0,
		closed: 0,
	};
	const outside = document.createElement("button");
	document.body.append(outside);
	onTestFinished(() => outside.remove());
	render(TabGroupEditor, {
		props: {
			group,
			onrename: (name) => edits.names.push(name),
			onrecolor: (color) => edits.colors.push(color),
			canMove: (step) => step === 1,
			onmove: (step) => edits.moves.push(step),
			onungroup: () => {
				edits.ungrouped += 1;
			},
			onclosegroup: () => {
				edits.groupsClosed += 1;
			},
			onclose: () => {
				edits.closed += 1;
			},
		},
	});
	return { edits, outside };
}

function nameField(): HTMLInputElement {
	return screen.getByRole<HTMLInputElement>("textbox", { name: "Group name" });
}

describe("TabGroupEditor", () => {
	it("shows the group's name, ready to type over", () => {
		renderEditor();

		expect({
			value: nameField().value,
			selected: [nameField().selectionStart, nameField().selectionEnd],
			focused: document.activeElement,
		}).toEqual({ value: "work", selected: [0, 4], focused: nameField() });
	});

	it("renames the group as the name is typed", async () => {
		const { edits } = renderEditor();

		await fireEvent.input(nameField(), { target: { value: "web" } });

		expect(edits.names).toEqual(["web"]);
	});

	it("offers the eight lane colors by name", () => {
		renderEditor();

		const colors = screen.getByRole("group", { name: "Color" });
		const names = [...colors.querySelectorAll("button")].map((swatch) =>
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
		renderEditor();

		expect(screen.getByRole("button", { name: "Purple" })).toHaveAttribute(
			"aria-pressed",
			"true",
		);
	});

	it("recolors the group from a swatch", async () => {
		const { edits } = renderEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Green" }));

		expect(edits.colors).toEqual([4]);
	});

	it("fills each swatch with its lane color", () => {
		renderEditor();

		const lane = screen
			.getByRole("button", { name: "Cyan" })
			.parentElement?.style.getPropertyValue("--lane");

		expect(lane).toBe("var(--lane-5)");
	});

	it("moves the group the way it can go", async () => {
		const { edits } = renderEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Move Left" }));
		await fireEvent.click(screen.getByRole("button", { name: "Move Right" }));

		expect(edits.moves).toEqual([1]);
	});

	it("ungroups the tabs on Ungroup", async () => {
		const { edits } = renderEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));

		expect(edits.ungrouped).toBe(1);
	});

	it("closes the group on Close Group", async () => {
		const { edits } = renderEditor();

		await fireEvent.click(screen.getByRole("button", { name: "Close Group" }));

		expect(edits.groupsClosed).toBe(1);
	});

	it("closes on Enter in the name field", async () => {
		const { edits } = renderEditor();

		await fireEvent.keyDown(nameField(), { key: "Enter" });

		expect(edits.closed).toBe(1);
	});

	it("closes on Escape", async () => {
		const { edits } = renderEditor();

		await fireEvent.keyDown(nameField(), { key: "Escape" });

		expect(edits.closed).toBe(1);
	});

	it("closes on a press outside it", async () => {
		const { edits, outside } = renderEditor();

		await fireEvent.pointerDown(outside);

		expect(edits.closed).toBe(1);
	});

	it("stays open on a press inside it", async () => {
		const { edits } = renderEditor();

		await fireEvent.pointerDown(screen.getByRole("button", { name: "Blue" }));

		expect(edits.closed).toBe(0);
	});

	describe("while an input method composes the name", () => {
		it.each(["Enter", "Escape"])(
			"leaves %s to the input method",
			async (key) => {
				const { edits } = renderEditor();

				await fireEvent.keyDown(nameField(), { key, isComposing: true });

				expect(edits.closed).toBe(0);
			},
		);
	});
});
