import { render, screen } from "@testing-library/svelte";
import Switch from "../../../lib/ui/Switch.svelte";

export function showSwitch(props: {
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

export function switchPaint(control: HTMLElement) {
	const track = control.nextElementSibling as HTMLElement;

	return { track, thumb: track.firstElementChild as HTMLElement };
}
