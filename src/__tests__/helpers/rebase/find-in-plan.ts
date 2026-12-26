import { fireEvent, screen } from "@testing-library/svelte";

export function planList(): HTMLElement {
	return screen.getByRole("listbox", { name: "Commits to rebase" });
}

export async function findInPlan(query: string): Promise<HTMLElement> {
	await fireEvent.click(
		screen.getByRole("button", { name: "Find in rebase plan" }),
	);
	const field = screen.getByRole("textbox", { name: "Find in rebase plan…" });
	await fireEvent.input(field, { target: { value: query } });

	return field;
}
