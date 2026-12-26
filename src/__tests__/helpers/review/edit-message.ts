import { fireEvent, screen } from "@testing-library/svelte";

export async function editMessage(
	what: "Edit comment" | "Edit reply",
	text: string,
): Promise<void> {
	await fireEvent.click(screen.getByRole("button", { name: what }));
	await fireEvent.input(screen.getByRole("textbox", { name: what }), {
		target: { value: text },
	});
}
