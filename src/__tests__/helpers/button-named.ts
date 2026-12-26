import { screen } from "@testing-library/svelte";

export function buttonNamed(name: string): HTMLElement {
	return screen.getByRole("button", { name });
}

export function findButton(label: string): Promise<HTMLElement> {
	return screen.findByRole("button", { name: label });
}

export function queryButton(name: string | RegExp): HTMLElement | null {
	return screen.queryByRole("button", { name });
}
