import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import JoinedButtons from "../../__tests__/helpers/ui/joined-buttons.svelte";
import ButtonGroup from "./ButtonGroup.svelte";

describe(ButtonGroup, () => {
	it("groups both actions", () => {
		render(JoinedButtons);

		const group = screen.getByRole("group");
		expect(group).toContainElement(
			screen.getByRole("button", { name: "Pull" }),
		);
		expect(group).toContainElement(
			screen.getByRole("button", { name: "Options" }),
		);
	});
});
