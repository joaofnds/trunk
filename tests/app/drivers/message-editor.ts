import { waitFor } from "../harness/wait.js";

const EDITOR = '[data-testid="message-editor"]';

export class MessageEditorDriver {
	async text(): Promise<string> {
		const dialog = await this.dialog();

		return dialog.querySelector("textarea")?.value ?? "";
	}

	async commit(): Promise<void> {
		const dialog = await this.dialog();
		const button = Array.from(dialog.querySelectorAll("button")).find(
			(candidate) => candidate.textContent?.trim() === "Commit",
		);
		if (!button) throw new Error("the message editor offers no Commit");

		button.click();
	}

	private dialog(): Promise<HTMLElement> {
		return waitFor("the message editor", () =>
			document.querySelector<HTMLElement>(EDITOR),
		);
	}
}
