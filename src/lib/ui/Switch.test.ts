import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	showSwitch,
	switchPaint,
} from "../../__tests__/helpers/ui/shown-switch.js";
import Switch from "./Switch.svelte";

describe(Switch, () => {
	it("is a switch named by its label", () => {
		showSwitch({ checked: false });

		expect(screen.getByRole("switch")).toHaveAccessibleName("Share");
	});

	it("shows off while its caller says it is off", () => {
		const { control } = showSwitch({ checked: false });

		expect(control).not.toBeChecked();
	});

	it("reports the change the user asks for", async () => {
		const { asked, control } = showSwitch({ checked: false });

		await fireEvent.click(control);

		expect(asked).toEqual([true]);
	});

	it("keeps showing what its caller says until the caller changes it", async () => {
		const { control } = showSwitch({ checked: true });

		await fireEvent.click(control);

		expect(control).toBeChecked();
	});

	it("holds where the setting cannot change", () => {
		const { control } = showSwitch({ checked: false, disabled: true });

		expect(control).toBeDisabled();
	});

	it("says it is busy and cannot be pressed while its change is under way", () => {
		const { control } = showSwitch({ checked: true, busy: true });

		expect(control).toHaveAttribute("aria-busy", "true");
		expect(control).toHaveAttribute("aria-disabled", "true");
	});

	describe.each([
		["disabled", { disabled: true }],
		["busy", { busy: true }],
	])("while %s", (_, held) => {
		it("can hold the focus, so its own press does not lose it", () => {
			const { control } = showSwitch({ checked: true, ...held });

			control.focus();

			expect(control).toHaveFocus();
		});

		it("ignores a press", async () => {
			const { asked, control } = showSwitch({ checked: true, ...held });

			await fireEvent.click(control);

			expect(asked).toEqual([]);
			expect(control).toBeChecked();
		});
	});

	describe("paint", () => {
		it("rims its grey track while off", () => {
			const { control } = showSwitch({ checked: false });

			expect(switchPaint(control).track).toHaveClass(
				"bg-border-strong",
				"ring-1",
				"ring-inset",
				"ring-border-control",
			);
		});

		it("greys out where the setting cannot change, rather than fading", () => {
			const { control } = showSwitch({ checked: true, disabled: true });

			expect(switchPaint(control).track).toHaveClass("bg-muted-bg");
			expect(switchPaint(control).track).not.toHaveClass("opacity-50");
			expect(control.closest("label")).toHaveClass("cursor-default");
		});

		it("stays grey where the setting cannot change, even while a change is under way", () => {
			const { control } = showSwitch({
				checked: false,
				disabled: true,
				busy: true,
			});

			expect(switchPaint(control).track).toHaveClass("bg-muted-bg");
			expect(switchPaint(control).thumb).toHaveClass("bg-text-disabled");
			expect(control.closest("label")).toHaveClass("cursor-default");
		});

		it("neither greys nor fades while its change is under way, and turns the pointer to progress", () => {
			const { control } = showSwitch({ checked: true, busy: true });

			expect(switchPaint(control).track).not.toHaveClass("bg-muted-bg");
			expect(switchPaint(control).track).not.toHaveClass("opacity-50");
			expect(control.closest("label")).toHaveClass("cursor-progress");
		});
	});
});
