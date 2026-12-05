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

/** The track drawn beside the visually hidden checkbox, and its thumb. */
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

	it("holds while its change is under way, and says so", () => {
		const { control } = aSwitch({ checked: true, busy: true });

		expect(control).toBeDisabled();
		expect(control).toHaveAttribute("aria-busy", "true");
	});

	describe("paint", () => {
		it("fills its track with the deep accent while on, which its light thumb stands clear of", () => {
			const { control } = aSwitch({ checked: true });

			expect(paint(control).track).toHaveClass("bg-accent-deep");
			expect(paint(control).thumb).toHaveClass("bg-text-strong");
		});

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

			expect(paint(control).track).toHaveClass("bg-muted-bg", "ring-border");
			expect(paint(control).track).not.toHaveClass(
				"bg-accent-deep",
				"opacity-50",
			);
			expect(paint(control).thumb).toHaveClass("bg-text-disabled");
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

		it("keeps the look of where it stands while its change is under way", () => {
			const { control } = aSwitch({ checked: true, busy: true });

			expect(paint(control).track).toHaveClass("bg-accent-deep");
			expect(paint(control).track).not.toHaveClass("opacity-50");
			expect(paint(control).thumb).toHaveClass("bg-text-strong");
			expect(control.closest("label")).toHaveClass("cursor-progress");
		});
	});
});
