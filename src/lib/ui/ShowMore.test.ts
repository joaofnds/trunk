import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import ShowMore from "./ShowMore.svelte";

describe(ShowMore, () => {
	let revealed: readonly Element[];

	beforeEach(() => {
		revealed = recordReveals();
	});

	it("offers the rest of what is cut, as an accent link in the small step", () => {
		render(ShowMore, { props: { open: false } });

		expect(screen.getByRole("button")).toHaveAccessibleName("Show more");
		expect(screen.getByRole("button")).toHaveAttribute(
			"aria-expanded",
			"false",
		);
		expect(screen.getByRole("button")).toHaveClass("text-accent");
		expect(screen.getByRole("button").parentElement).toHaveClass("text-small");
	});

	it("offers to cut it again once it is whole", async () => {
		render(ShowMore, { props: { open: false } });

		await fireEvent.click(screen.getByRole("button"));

		expect(screen.getByRole("button")).toHaveAccessibleName("Show less");
		expect(screen.getByRole("button")).toHaveAttribute("aria-expanded", "true");
		expect(revealed).toEqual([]);
	});

	it("comes back into view once it cuts, so the reader keeps their place", async () => {
		render(ShowMore, { props: { open: true } });

		await fireEvent.click(screen.getByRole("button"));

		expect(screen.getByRole("button")).toHaveAccessibleName("Show more");
		expect(revealed).toEqual([screen.getByRole("button")]);
	});

	it("says how much there is in the caller's words", async () => {
		render(ShowMore, {
			props: {
				open: false,
				more: "Show 15 more lines",
				less: "Show fewer lines",
			},
		});
		const offered = screen.getByRole("button").textContent;

		await fireEvent.click(screen.getByRole("button"));

		expect(offered).toBe("Show 15 more lines");
		expect(screen.getByRole("button")).toHaveAccessibleName("Show fewer lines");
	});
});
