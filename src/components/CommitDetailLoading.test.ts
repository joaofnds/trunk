import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import CommitDetailLoading from "./CommitDetailLoading.svelte";

describe("CommitDetailLoading", () => {
	it("names the commit it is loading by its short id", () => {
		render(CommitDetailLoading, {
			props: { oid: "abc123def4567890", onclose: () => {} },
		});

		expect(screen.getByRole("status")).toHaveTextContent(
			"Loading commit abc123d…",
		);
	});
});
