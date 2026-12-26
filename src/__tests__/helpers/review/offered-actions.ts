import { screen, within } from "@testing-library/svelte";

export function offeredActions(): (string | undefined)[] {
	const actions = within(screen.getByRole("banner")).getByRole("group", {
		name: "Thread actions",
	});

	return within(actions)
		.queryAllByRole("button")
		.map((button) => button.textContent?.trim());
}
