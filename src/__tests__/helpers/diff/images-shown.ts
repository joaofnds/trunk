import { screen } from "@testing-library/svelte";

export function imagesShown(): Record<string, string | null> {
	const images = screen.queryAllByRole("img");
	return Object.fromEntries(
		images.map((image) => [
			image.getAttribute("alt"),
			image.getAttribute("src"),
		]),
	);
}
