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
		return found !== null && !found.disabled;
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
		return found && !found.disabled ? found : null;
	});

	button.click();
}
