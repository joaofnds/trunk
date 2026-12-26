import { screen } from "@testing-library/svelte";

export function finePrint(): HTMLElement {
	return screen.getByText("The fine print").closest("details") as HTMLElement;
}

export function finePrintSummary(): HTMLElement {
	return finePrint().querySelector("summary") as HTMLElement;
}

export function chevronOf(label: string): HTMLElement {
	return screen.getByText(label).previousElementSibling as HTMLElement;
}

export function turnOf(chevron: HTMLElement): string {
	return getComputedStyle(chevron).transform;
}
