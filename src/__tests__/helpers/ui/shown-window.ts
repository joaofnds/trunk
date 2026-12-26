import { fireEvent, render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import Dialog from "../../../lib/ui/Dialog.svelte";

export const body = createRawSnippet(() => ({ render: () => "<p>Body</p>" }));

const sidebar = createRawSnippet(() => ({
	render: () => "<nav>Sections</nav>",
}));

export function showWindow() {
	const closes: string[] = [];
	render(Dialog, {
		props: {
			title: "Settings",
			variant: "window",
			onclose: () => closes.push("closed"),
			sidebar,
			children: body,
		},
	});

	return closes;
}

export async function pressAt(
	target: Element,
	point: { clientX: number; clientY: number },
) {
	await fireEvent.pointerDown(target, point);
	await fireEvent.pointerUp(target, point);
}
