import { waitFor } from "../harness/wait.js";
import { enabledIn, visibleElement, writeVisible } from "./dom.js";

const COMMIT_NOTES = '[data-testid="commit-notes"]';
const COMMIT_NOTE_TEXT = 'textarea[placeholder="Leave a note on this commit…"]';

export class CommitNotesDriver {
	async start(): Promise<void> {
		const notes = await waitFor("the focused commit notes", () =>
			visibleElement<HTMLElement>(COMMIT_NOTES),
		);
		const button = await waitFor("the add-note control", () =>
			enabledIn(notes, "Add Note"),
		);
		button.click();
		await waitFor("the commit note editor", () =>
			visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT),
		);
	}

	async write(text: string): Promise<void> {
		await writeVisible(COMMIT_NOTE_TEXT, text, "the commit note editor");
	}

	draft(): string | null {
		return visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT)?.value ?? null;
	}

	async save(): Promise<void> {
		const editor = await waitFor("the commit note editor", () =>
			visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT),
		);
		const button = await waitFor("the commit note save control", () =>
			enabledIn(
				editor.closest<HTMLElement>('[data-testid="note-composer"]'),
				"Add Note",
			),
		);
		button.click();
	}
}
