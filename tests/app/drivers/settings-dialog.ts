import { screen } from "@testing-library/svelte";

export async function settingsDialog(): Promise<HTMLElement> {
	return screen.findByRole("dialog", { name: "Settings" });
}
