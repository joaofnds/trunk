import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "./replies-shown.js";

/** Clicks the button `name` and waits for what the click leads to. */
export async function press(name: string | RegExp): Promise<void> {
	await fireEvent.click(screen.getByRole("button", { name }));
	await repliesShown();
}
