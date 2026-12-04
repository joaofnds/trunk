import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Switch from "./Switch.svelte";

/** A switch whose every change is kept, so a test reads what the user asked for. */
function aSwitch(props: {
	checked: boolean;
	disabled?: boolean;
	busy?: boolean;
}) {
	const asked: boolean[] = [];
	render(Switch, {
		props: { label: "Share", onchange: (on) => asked.push(on), ...props },
	});

	return { asked, control: screen.getByRole("switch", { name: "Share" }) };
}

describe("Switch", () => {
	it("is a switch named by its label", () => {
		aSwitch({ checked: false });

		expect(screen.getByRole("switch")).toHaveAccessibleName("Share");
	});

	it("shows off while its caller says it is off", () => {
		const { control } = aSwitch({ checked: false });

		expect(control).not.toBeChecked();
	});

	it("reports the change the user asks for", async () => {
		const { asked, control } = aSwitch({ checked: false });

		await fireEvent.click(control);

		expect(asked).toEqual([true]);
	});

	it("keeps showing what its caller says until the caller changes it", async () => {
		const { control } = aSwitch({ checked: true });

		await fireEvent.click(control);

		expect(control).toBeChecked();
	});

	it("holds where the setting cannot change", () => {
		const { control } = aSwitch({ checked: false, disabled: true });

		expect(control).toBeDisabled();
	});

	it("holds while its change is under way, and says so", () => {
		const { control } = aSwitch({ checked: true, busy: true });

		expect(control).toBeDisabled();
		expect(control).toHaveAttribute("aria-busy", "true");
	});
});
