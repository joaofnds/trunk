import { expect } from "vitest";
import { iconButton, pressIconButton } from "../drivers/dom.js";
import { waitFor } from "../harness/wait.js";

export const FILE = "src/value.ts";

export async function collapseAndExpand(owner: ParentNode) {
	await waitFor("the expanded file row", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
	const collapse = await iconButton("Collapse all directories", owner);
	collapse.click();
	const expand = await iconButton("Expand all directories", owner);
	expect(expand).toBe(collapse);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).toBeNull();

	expand.click();
	expect(await iconButton("Collapse all directories", owner)).toBe(expand);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).not.toBeNull();
}

export async function switchToListAndBack(owner: ParentNode) {
	await pressIconButton("Tree view", owner);
	await waitFor("the file in list view", () =>
		owner.querySelector(`[role="option"][data-path="${FILE}"]`),
	);

	await pressIconButton("Tree view", owner);
	await waitFor("the expanded file after switching to tree view", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
}
