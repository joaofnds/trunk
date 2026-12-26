import { screen } from "@testing-library/svelte";

export function imagesShown(): Record<string, string | null> {
	const images = screen.queryAllByRole("img");
	return Object.fromEntries(
		images.map((img) => [img.getAttribute("alt"), img.getAttribute("src")]),
	);
}
