import { render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import FieldError from "./FieldError.svelte";

const children = createRawSnippet(() => ({
	render: () => "<span>Summary is required</span>",
}));

describe(FieldError, () => {
	it("is read out as it arrives, under the id its field is described by", () => {
		render(FieldError, { props: { id: "why", children } });

		expect(screen.getByRole("alert")).toHaveTextContent("Summary is required");
		expect(screen.getByRole("alert")).toHaveAttribute("id", "why");
	});
});
