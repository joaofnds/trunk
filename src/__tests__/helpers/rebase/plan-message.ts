import { fireEvent, screen, within } from "@testing-library/svelte";
import type { RebaseTodoAction } from "../../../lib/command-arguments.js";
import { repliesShown } from "../replies-shown.js";
import { type OpenRebaseEditor, README } from "./rebase-editor.js";

export function planSummaryField(): HTMLElement {
	return within(screen.getByRole("dialog")).getByRole("textbox", {
		name: "Summary",
	});
}

export async function updateMessage(): Promise<void> {
	await fireEvent.click(screen.getByRole("button", { name: "Update Message" }));
}

export async function startedNewest(
	editor: OpenRebaseEditor,
	started: RebaseTodoAction[],
): Promise<RebaseTodoAction | undefined> {
	await editor.start();
	await repliesShown();

	return started.find(({ oid }) => oid === README.oid);
}
