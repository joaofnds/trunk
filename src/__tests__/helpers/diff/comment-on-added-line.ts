import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { gutterOf } from "./diff-lines.js";
import { flushPrefs } from "./shown-diff.js";

export async function openComposerOnAddedLine() {
	await fireEvent.mouseDown(gutterOf("const x = 2;"));
	await tick();
	await fireEvent.click(
		screen.getByRole("button", { name: /^Comment lines \(/ }),
	);
	await tick();
}

export async function submitComposer(note: string) {
	const textarea = screen.getByRole("textbox") as HTMLTextAreaElement;
	await fireEvent.input(textarea, { target: { value: note } });
	await tick();

	await fireEvent.click(screen.getByRole("button", { name: "Add Comment" }));
	await flushPrefs();
}
