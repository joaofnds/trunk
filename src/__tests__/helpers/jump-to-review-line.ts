import { fireEvent, screen } from "@testing-library/svelte";

export async function jumpToReviewLine(line: number): Promise<void> {
	await fireEvent.click(
		await screen.findByRole("button", { name: `Line ${line}` }),
	);
}
