import { screen } from "@testing-library/svelte";

export function takenPill(): HTMLElement {
	return screen.getByText("Taken").parentElement as HTMLElement;
}
