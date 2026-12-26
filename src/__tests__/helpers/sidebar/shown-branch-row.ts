import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import BranchRow from "../../../components/sidebar/BranchRow.svelte";

type RowProps = ComponentProps<typeof BranchRow>;

export function showBranchRow(
	props: Pick<RowProps, "name"> & Partial<RowProps>,
) {
	return render(BranchRow, {
		props: {
			kind: "branch",
			isHead: false,
			isLoading: false,
			refused: false,
			ahead: 0,
			behind: 0,
			onclick: () => {},
			ondblclick: undefined,
			oncontextmenu: () => {},
			ontogglevisibility: undefined,
			hidden: false,
			...props,
		},
	});
}

export function showHideableBranch(props: Partial<RowProps>) {
	return showBranchRow({
		name: "topic",
		ontogglevisibility: () => {},
		...props,
	});
}

export function buttonNames(): (string | null)[] {
	return screen
		.getAllByRole("button")
		.map((button) => button.getAttribute("aria-label"));
}
