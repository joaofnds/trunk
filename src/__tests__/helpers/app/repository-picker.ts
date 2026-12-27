import { fireEvent, screen } from "@testing-library/svelte";

export function recentPicker() {
	return screen.queryByRole("dialog", { name: "Open a Recent Repository" });
}

export async function openRecentPicker() {
	await fireEvent.keyDown(window, { key: "r", ctrlKey: true });
	return screen.findByRole("dialog", { name: "Open a Recent Repository" });
}

export async function dismissRecentPicker() {
	const search = screen.getByRole("combobox", {
		name: "Search recent repositories",
	});
	await fireEvent.keyDown(search, { key: "Escape" });
}
