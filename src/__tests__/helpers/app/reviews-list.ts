import { screen } from "@testing-library/svelte";

export const reviewsList = () =>
	screen.queryByRole("navigation", { name: "Reviews" });
