import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import StatusLine from "./StatusLine.svelte";

const children = createRawSnippet(() => ({
	render: () => "<span>Sharing is on.</span>",
}));
const more = createRawSnippet(() => ({
	render: () => "<span>Details</span>",
}));
const action = createRawSnippet(() => ({
	render: () => "<span>Restart</span>",
}));

describe("StatusLine", () => {
	it("says its sentence as a status", () => {
		render(StatusLine, { props: { tone: "on", children } });

		expect(screen.getByRole("status")).toHaveTextContent("Sharing is on.");
	});

	it("reads what it says more after its sentence", () => {
		const { container } = render(StatusLine, {
			props: { tone: "attention", children, more },
		});

		expect(container).toHaveTextContent(/Sharing is on\.\s*Details/);
	});

	it("reads its action after its sentence", () => {
		const { container } = render(StatusLine, {
			props: { tone: "attention", children, action },
		});

		expect(container).toHaveTextContent(/Sharing is on\.\s*Restart/);
	});

	it.each([
		["on", "bg-success"],
		["off", "bg-text-subtle"],
		["attention", "bg-warning"],
		["busy", "text-accent"],
	] as const)("marks its sentence in the %s tone", (tone, paint) => {
		const { container } = render(StatusLine, { props: { tone, children } });

		expect(container.querySelector('[aria-hidden="true"]')).toHaveClass(paint);
	});

	it("keeps its status region, empty, while it says nothing", () => {
		render(StatusLine, { props: { tone: undefined, children: undefined } });

		expect(screen.getByRole("status")).toBeEmptyDOMElement();
	});
});
