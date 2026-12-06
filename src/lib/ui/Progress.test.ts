import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Progress from "./Progress.svelte";

function meter(): HTMLElement {
	return screen.getByRole("progressbar", { name: "Update download" });
}

describe("Progress", () => {
	it.each(["bar", "ring"] as const)(
		"reports how far the work has come as a %s",
		(shape) => {
			render(Progress, {
				props: { value: 40, label: "Update download", shape },
			});

			expect(meter()).toHaveAttribute("aria-valuenow", "40");
			expect(meter()).toHaveAttribute("aria-valuemin", "0");
			expect(meter()).toHaveAttribute("aria-valuemax", "100");
		},
	);

	it("draws a bar unless asked for a ring", () => {
		render(Progress, { props: { value: 40, label: "Update download" } });

		expect(meter().querySelector("svg")).toBeNull();
	});

	describe("bar", () => {
		it("fills its track as far as the work has come", () => {
			render(Progress, { props: { value: 40, label: "Update download" } });

			const fill = meter().firstElementChild as HTMLElement;

			expect(fill.style.width).toBe("40%");
		});

		it("fills in the accent on a muted track", () => {
			render(Progress, { props: { value: 40, label: "Update download" } });

			const fill = meter().firstElementChild as HTMLElement;

			expect(meter()).toHaveClass("bg-muted-bg", "rounded-full");
			expect(fill).toHaveClass("bg-accent");
		});
	});

	describe("ring", () => {
		function arc(): SVGCircleElement {
			return meter().querySelectorAll("circle")[1] as SVGCircleElement;
		}

		it("sweeps its arc as far as the work has come", () => {
			render(Progress, {
				props: { value: 40, label: "Update download", shape: "ring" },
			});

			expect(arc()).toHaveAttribute("stroke-dasharray", "40 100");
		});

		it("draws only its track before the work has started", () => {
			render(Progress, {
				props: { value: 0, label: "Update download", shape: "ring" },
			});

			expect(meter().querySelectorAll("circle")).toHaveLength(1);
		});

		it("sweeps in the accent over a muted track", () => {
			render(Progress, {
				props: { value: 40, label: "Update download", shape: "ring" },
			});

			const track = meter().querySelectorAll("circle")[0];

			expect(track).toHaveClass("stroke-border");
			expect(arc()).toHaveClass("stroke-accent");
		});

		it("draws at the 14px of a glyph on a control", () => {
			render(Progress, {
				props: { value: 40, label: "Update download", shape: "ring" },
			});

			expect(meter().querySelector("svg")).toHaveAttribute("width", "14");
		});
	});
});
