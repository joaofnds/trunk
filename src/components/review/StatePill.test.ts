import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import StatePill from "./StatePill.svelte";

describe("StatePill", () => {
	describe("for a thread", () => {
		it.each([
			["open", "Open"],
			["addressed", "Addressed"],
			["done", "Done"],
			["dismissed", "Dismissed"],
		] as const)("labels the %s state as %s", (state, label) => {
			render(StatePill, { props: { state } });
			expect(screen.getByText(label)).toBeInTheDocument();
		});
	});

	describe("for a review", () => {
		it.each([
			["open", "Open"],
			["stale", "Stale"],
			["settled", "Settled"],
		] as const)("labels the %s state as %s", (review, label) => {
			render(StatePill, { props: { review } });
			expect(screen.getByText(label)).toBeInTheDocument();
		});

		it("draws the state without a glyph, unlike a thread's", () => {
			const { container } = render(StatePill, { props: { review: "open" } });

			expect(container.querySelector("svg")).toBeNull();
		});
	});

	it.each([
		[{ state: "addressed" }, "Addressed", "var(--color-thread-addressed)"],
		[{ state: "pending" }, "Pending", "var(--color-text-muted)"],
		[{ state: "orphaned", reason: "Lost" }, "Lost", "var(--color-danger)"],
		[{ review: "stale" }, "Stale", "var(--color-thread-stale)"],
		[{ review: "settled" }, "Settled", "var(--color-thread-done)"],
	] as const)("draws %j in its color", (props, label, color) => {
		render(StatePill, { props });

		const pill = screen.getByText(label).closest<HTMLElement>("[data-state]");
		expect(pill?.style.getPropertyValue("--thread-tone")).toBe(color);
	});

	it("labels a held comment as Pending", () => {
		render(StatePill, { props: { state: "pending" } });

		expect(screen.getByText("Pending")).toBeInTheDocument();
	});

	it("labels the stale marker as Stale", () => {
		render(StatePill, { props: { state: "stale" } });
		expect(screen.getByText("Stale")).toBeInTheDocument();
	});
});
