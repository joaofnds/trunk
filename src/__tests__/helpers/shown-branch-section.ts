import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import BranchSection from "../../components/sidebar/BranchSection.svelte";
import { nothingDrawn } from "./nothing-drawn.js";

/** The Branches section, folded, with three branches, and what it asked for.
 *  It offers to hide its refs once a test hands it a `groupState`. */
export function showBranchSection(
	props: Partial<ComponentProps<typeof BranchSection>> = {},
): readonly string[] {
	const asked: string[] = [];
	render(BranchSection, {
		props: {
			label: "Branches",
			filterQuery: "",
			groupState: "none",
			count: 3,
			expanded: false,
			ontoggle: () => asked.push("fold"),
			oncreate: () => asked.push("create"),
			...(props.groupState && {
				ontogglevisibility: () => asked.push("visibility"),
			}),
			children: nothingDrawn,
			...props,
		},
	});

	return asked;
}
