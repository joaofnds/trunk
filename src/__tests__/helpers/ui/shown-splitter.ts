import { render, screen } from "@testing-library/svelte";
import type { SplitterVariant } from "../../../lib/ui/Splitter.svelte";
import Splitter from "../../../lib/ui/Splitter.svelte";

export function showSplitter(variant: SplitterVariant) {
	const steps: number[] = [];
	render(Splitter, {
		props: {
			variant,
			value: 220,
			min: 0,
			max: 600,
			"aria-label": "Resize sidebar",
			onstep: (delta) => steps.push(delta),
		},
	});

	return { steps, splitter: screen.getByRole("slider") };
}

export function showPaneThatCloses() {
	const toggles = { count: 0 };
	render(Splitter, {
		props: {
			variant: "pane",
			value: 220,
			min: 0,
			max: 600,
			"aria-label": "Resize sidebar",
			onstep: () => {},
			ontoggle: () => toggles.count++,
		},
	});

	return { toggles, splitter: screen.getByRole("slider") };
}
