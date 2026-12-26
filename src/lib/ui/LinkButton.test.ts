import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import LinkButton from "./LinkButton.svelte";

const label = createRawSnippet(() => ({
	render: () => "<span>abc1234</span>",
}));

describe("LinkButton", () => {
	it("is a button that reads as the text around it", () => {
		render(LinkButton, { props: { children: label } });

		const button = screen.getByRole("button", { name: "abc1234" });
		expect(button).toHaveAttribute("type", "button");
		expect(button).toHaveClass("text-inherit", "text-left");
	});

	it("brightens and underlines under the pointer and the focus ring", () => {
		render(LinkButton, { props: { children: label } });

		expect(screen.getByRole("button")).toHaveClass(
			"hover:text-text-strong",
			"hover:underline",
			"focus-visible:underline",
		);
	});

	it("reads muted when told to", () => {
		render(LinkButton, { props: { tone: "muted", children: label } });

		expect(screen.getByRole("button")).toHaveClass("text-text-muted");
	});

	it.each([
		["accent", "text-accent"],
		["danger", "text-danger"],
	] as const)(
		"paints the %s tone and keeps it under the pointer",
		(tone, paint) => {
			render(LinkButton, { props: { tone, children: label } });

			const button = screen.getByRole("button");
			expect(button).toHaveClass(paint, "hover:underline");
			expect(button).not.toHaveClass("hover:text-accent");
		},
	);

	describe("when disabled", () => {
		it("can hold the focus, and says it cannot be pressed", () => {
			render(LinkButton, { props: { disabled: true, children: label } });
			const link = screen.getByRole("button");

			link.focus();

			expect(link).toHaveFocus();
			expect(link).toBeDisabled();
		});

		it("still says what it is under the pointer", () => {
			render(LinkButton, {
				props: { disabled: true, tooltip: "src/a.ts", children: label },
			});

			expect(tooltipOver(screen.getByRole("button"))).toBe("src/a.ts");
		});

		it("ignores a press", async () => {
			const clicks: MouseEvent[] = [];
			render(LinkButton, {
				props: {
					disabled: true,
					onclick: (event) => clicks.push(event),
					children: label,
				},
			});

			await fireEvent.click(screen.getByRole("button"));

			expect(clicks).toEqual([]);
		});

		it.each(["inherit", "muted", "accent", "danger"] as const)(
			"greys the %s tone, with no fade and no underline",
			(tone) => {
				render(LinkButton, {
					props: { tone, disabled: true, children: label },
				});

				const link = screen.getByRole("button");
				expect(link).toHaveClass("text-text-disabled");
				expect(link.className).not.toMatch(/opacity|underline/);
			},
		);
	});

	it("cuts a long label with an ellipsis when told to", () => {
		render(LinkButton, { props: { truncate: true, children: label } });

		const button = screen.getByRole("button");
		expect(button).toHaveClass("truncate", "block", "w-full");
	});

	it("keeps its label on one line otherwise", () => {
		render(LinkButton, { props: { children: label } });

		expect(screen.getByRole("button")).not.toHaveClass("truncate");
		expect(screen.getByRole("button")).not.toHaveClass("block");
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(LinkButton, {
			props: { onclick: (event) => clicks.push(event), children: label },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});
});
