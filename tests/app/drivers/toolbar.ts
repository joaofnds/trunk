import { isEnabled } from "../../../src/drive-gestures.js";
import { waitFor } from "../harness/wait.js";

export class ToolbarDriver {
	async undo(): Promise<void> {
		await press("Undo");
	}

	async redo(): Promise<void> {
		await press("Redo");
	}

	offersRedo(): boolean {
		const found = document.querySelector<HTMLButtonElement>(
			'button[aria-label="Redo"]',
		);
		return found !== null && isEnabled(found);
	}

	async stash(): Promise<void> {
		await press("Stash");
	}

	async pop(): Promise<void> {
		await press("Pop");
	}
}

async function press(label: string): Promise<void> {
	const button = await waitFor(`an enabled ${label} button`, () => {
		const found = document.querySelector<HTMLButtonElement>(
			`button[aria-label="${label}"]`,
		);
		return found && isEnabled(found) ? found : null;
	});

	button.click();
}
