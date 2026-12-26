import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Switch from "./Switch.svelte";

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

function paint(control: HTMLElement) {
	const track = control.nextElementSibling as HTMLElement;

	return { track, thumb: track.firstElementChild as HTMLElement };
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

	it("says it is busy and cannot be pressed while its change is under way", () => {
		const { control } = aSwitch({ checked: true, busy: true });

		expect(control).toHaveAttribute("aria-busy", "true");
		expect(control).toHaveAttribute("aria-disabled", "true");
	});

	describe.each([
		["disabled", { disabled: true }],
		["busy", { busy: true }],
	])("while %s", (_, held) => {
		it("can hold the focus, so its own press does not lose it", () => {
			const { control } = aSwitch({ checked: true, ...held });

			control.focus();

			expect(control).toHaveFocus();
		});

		it("ignores a press", async () => {
			const { asked, control } = aSwitch({ checked: true, ...held });

			await fireEvent.click(control);

			expect(asked).toEqual([]);
			expect(control).toBeChecked();
		});
	});

	describe("paint", () => {
		it("rims its grey track while off", () => {
			const { control } = aSwitch({ checked: false });

			expect(paint(control).track).toHaveClass(
				"bg-border-strong",
				"ring-1",
				"ring-inset",
				"ring-border-control",
			);
		});

		it("greys out where the setting cannot change, rather than fading", () => {
			const { control } = aSwitch({ checked: true, disabled: true });

			expect(paint(control).track).toHaveClass("bg-muted-bg");
			expect(paint(control).track).not.toHaveClass("opacity-50");
			expect(control.closest("label")).toHaveClass("cursor-default");
		});

		it("stays grey where the setting cannot change, even while a change is under way", () => {
			const { control } = aSwitch({
				checked: false,
				disabled: true,
				busy: true,
			});

			expect(paint(control).track).toHaveClass("bg-muted-bg");
			expect(paint(control).thumb).toHaveClass("bg-text-disabled");
			expect(control.closest("label")).toHaveClass("cursor-default");
		});

		it("neither greys nor fades while its change is under way, and turns the pointer to progress", () => {
			const { control } = aSwitch({ checked: true, busy: true });

			expect(paint(control).track).not.toHaveClass("bg-muted-bg");
			expect(paint(control).track).not.toHaveClass("opacity-50");
			expect(control.closest("label")).toHaveClass("cursor-progress");
		});
	});
});
