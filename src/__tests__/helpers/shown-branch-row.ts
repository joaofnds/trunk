import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import BranchRow from "../../components/sidebar/BranchRow.svelte";

type RowProps = ComponentProps<typeof BranchRow>;

/** The row of a branch that is neither checked out, loading nor hidden, save
 *  what a test names. */
export function showBranchRow(
	props: Pick<RowProps, "name"> & Partial<RowProps>,
) {
	return render(BranchRow, {
		props: {
			kind: "branch",
			isHead: false,
			isLoading: false,
			onclick: () => {},
			oncontextmenu: () => {},
			hidden: false,
			...props,
		},
	});
}
