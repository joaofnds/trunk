import { fireEvent, screen } from "@testing-library/svelte";

export function formHandle(): HTMLElement {
	return screen.getByRole("slider", { name: "Resize rebase form" });
}

export function formHeight(): string {
	return screen.getByTestId("rebase-footer").style.height;
}

export async function holdOnHandle(key: string): Promise<void> {
	for (let count = 0; count < 41; count++) {
		await fireEvent.keyDown(formHandle(), { key });
	}
}

export async function dragHandle(from: number, to: number): Promise<void> {
	await fireEvent.mouseDown(formHandle(), { clientY: from });
	await fireEvent.mouseMove(window, { clientY: to });
	await fireEvent.mouseUp(window);
}
