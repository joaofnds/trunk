import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "./replies-shown.js";

export async function press(name: string | RegExp): Promise<void> {
	await fireEvent.click(screen.getByRole("button", { name }));
	await repliesShown();
}
