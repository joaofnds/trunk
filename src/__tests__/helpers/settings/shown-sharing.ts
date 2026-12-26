import { render, screen } from "@testing-library/svelte";
import SharingSection from "../../../components/settings/SharingSection.svelte";
import type { SharingState } from "../../../lib/command-replies.js";
import type { SharingStep, Trouble } from "../../../lib/machines/sharing.js";

export function showSharing(
	current: SharingState | null,
	{
		trouble = null as Trouble | null,
		underway = null as SharingStep | null,
	} = {},
) {
	const asked: string[] = [];
	const section = render(SharingSection, {
		props: {
			current,
			underway,
			trouble,
			onstep: (step) => asked.push(step),
			oncopy: (command) => asked.push(`copy ${command}`),
		},
	});

	return {
		asked,
		over: (props: { underway?: SharingStep | null }) => section.rerender(props),
	};
}

export function sharingSwitch(): HTMLElement {
	return screen.getByRole("switch", { name: "Share this Mac's repositories" });
}

export function switchGreyed(): boolean {
	return (
		sharingSwitch().nextElementSibling?.classList.contains("bg-muted-bg") ??
		false
	);
}

export function sharingDetails(): HTMLElement {
	const summary = screen.getByText("Details");
	const folded = summary.closest("details");
	if (folded === null) throw new Error("Details is not a disclosure");

	return folded;
}
