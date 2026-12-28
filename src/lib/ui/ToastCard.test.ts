import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import ToastCard from "./ToastCard.svelte";

const message = createRawSnippet(() => ({
	render: () => "<span>Pushed main to origin</span>",
}));

describe(ToastCard, () => {
	it("is a button named by its message that submits nothing", () => {
		render(ToastCard, { props: { children: message } });

		expect(
			screen.getByRole("button", { name: "Pushed main to origin" }),
		).toHaveAttribute("type", "button");
	});

	it("casts the large shadow over the app", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass("shadow-lg");
	});

	it("keeps each line of its message and wraps a word too long for the card", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByText("Pushed main to origin").parentElement).toHaveClass(
			"whitespace-pre-line",
			"wrap-anywhere",
		);
	});

	it("scrolls a message taller than a dropdown list may grow", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"max-h-dropdown-max",
			"overflow-y-auto",
		);
	});

	it("reads in the text color, and marks what went well with a green check", () => {
		render(ToastCard, { props: { children: message } });

		const card = screen.getByRole("button");
		expect(card).toHaveClass("text-text");
		expect(card.querySelector(".lucide-circle-check")).toHaveClass(
			"text-success",
		);
	});

	it("shows a pointer and the shared focus ring", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button")).toHaveClass(
			"cursor-pointer",
			"focus-visible:outline-2",
			"focus-visible:outline-offset-1",
			"focus-visible:outline-accent",
		);
	});

	it("marks a failure with a red alert, in the text color all the same", () => {
		render(ToastCard, { props: { tone: "danger", children: message } });

		const card = screen.getByRole("button");
		expect(card).toHaveClass("text-text", "border-danger-border");
		expect(card.querySelector(".lucide-circle-alert")).toHaveClass(
			"text-danger",
		);
	});

	it("shows that a click takes down a failure, which stays until then", () => {
		render(ToastCard, { props: { tone: "danger", children: message } });

		expect(
			screen.getByRole("button").querySelector(".lucide-x"),
		).toBeInTheDocument();
	});

	it("shows no such mark on what goes by itself", () => {
		render(ToastCard, { props: { children: message } });

		expect(screen.getByRole("button").querySelector(".lucide-x")).toBeNull();
	});

	it("puts where it comes from, muted, ahead of its message", () => {
		render(ToastCard, { props: { from: "atlas", children: message } });

		expect(
			screen.getByRole("button", { name: "atlas Pushed main to origin" }),
		).toBeVisible();
		expect(screen.getByText("atlas")).toHaveClass(
			"text-callout",
			"text-text-muted",
		);
	});

	it("reports a click to its caller", async () => {
		const clicks: MouseEvent[] = [];
		render(ToastCard, {
			props: { onclick: (event) => clicks.push(event), children: message },
		});

		await fireEvent.click(screen.getByRole("button"));

		expect(clicks).toHaveLength(1);
	});
});
