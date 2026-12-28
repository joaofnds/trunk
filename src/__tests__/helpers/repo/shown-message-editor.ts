import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import MessageEditor from "../../../components/repo/MessageEditor.svelte";
import { press } from "../press-button.js";

export class ShownMessageEditor {
	readonly #view = render(MessageEditor);

	async open(
		message: string,
		title = "Merge Commit Message",
	): Promise<{ readonly answer: Promise<string | null> }> {
		const answer = this.#view.component.open({ title, message });
		await tick();

		return { answer };
	}

	get field(): HTMLTextAreaElement {
		return screen.getByRole<HTMLTextAreaElement>("textbox");
	}

	get dialog(): HTMLElement | null {
		return screen.queryByRole("dialog");
	}

	write(message: string): Promise<boolean> {
		return fireEvent.input(this.field, { target: { value: message } });
	}

	pressKey(key: KeyboardEventInit): Promise<boolean> {
		return fireEvent.keyDown(this.field, key);
	}

	commit(): Promise<void> {
		return press("Commit");
	}

	cancel(): Promise<void> {
		return press("Cancel");
	}
}
