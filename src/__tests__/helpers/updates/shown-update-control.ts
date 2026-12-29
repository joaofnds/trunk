import { render, screen } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { onTestFinished } from "vitest";
import UpdateControl from "../../../components/updates/UpdateControl.svelte";
import type { UpdateStatus } from "../../../lib/command-replies.js";

export const idle: UpdateStatus = {
	phase: "idle",
	current_version: "1.0.0",
	version: null,
	notes: null,
	message: null,
	downloaded: 0,
	total: null,
	eligible: true,
};
const panel = createRawSnippet<[() => void]>((close) => ({
	render: () =>
		'<section aria-label="Trunk updates"><a href="https://github.com/joaofnds/trunk/releases">Update details</a><button>Close</button></section>',
	setup: (element) => {
		const button = element.querySelector("button");
		const closePanel = () => close()();
		button?.addEventListener("click", closePanel);

		return () => button?.removeEventListener("click", closePanel);
	},
}));
/** Moves the focus out of the control, as Tab past its last button does. */
export function focusSomethingElse(): void {
	const elsewhere = document.createElement("button");
	document.body.append(elsewhere);
	onTestFinished(() => elsewhere.remove());
	elsewhere.focus();
}
/** Moves the focus from the update button onto the panel's link, as Tab does. */
export async function focusDetails(trigger: HTMLElement): Promise<void> {
	trigger.focus();
	await tick();
	screen.getByRole("link", { name: "Update details" }).focus();
	await tick();
}

export function mountUpdateControl(status = idle) {
	const actions: string[] = [];
	const view = render(UpdateControl, {
		status,
		busy: false,
		frozen: false,
		waiting: false,
		open: false,
		children: panel,
		onclose: () => {},
		oncheck: () => actions.push("check"),
		ondownload: (version) => actions.push(`download:${version}`),
		onrestart: (version) => actions.push(`confirm:${version}`),
	});

	return { actions, ...view };
}
