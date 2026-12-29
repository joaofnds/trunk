import { render, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import TabGroupEditor from "../../../components/tabs/TabGroupEditor.svelte";
import type { TabGroup } from "../../../lib/tabs/tab-strip.js";
import { TabGroupEdits } from "./tab-group-edits.js";

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 3,
	folded: false,
	members: ["atlas"],
};

export function showGroupEditor(group: TabGroup = work) {
	const edits = new TabGroupEdits();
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

export function groupNameField(): HTMLInputElement {
	return screen.getByRole<HTMLInputElement>("textbox", { name: "Group name" });
}
