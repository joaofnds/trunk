import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import UncommittedRow from "../../../components/graph/UncommittedRow.svelte";
import { EVERY_COLUMN_SHOWN } from "../../../lib/graph/column-visibility.js";
import { FakeWipRow } from "../fake-wip-row.svelte.js";

export function showUncommittedRow(
	props: Partial<ComponentProps<typeof UncommittedRow>> = {},
): readonly string[] {
	const wip = new FakeWipRow();
	render(UncommittedRow, {
		selected: false,
		passedBySearch: false,
		columnVisibility: EVERY_COLUMN_SHOWN,
		diffStat: undefined,
		commentTally: {},
		wip,
		onselect: () => wip.asked.push("select"),
		onenter: () => {},
		onleave: () => {},
		onfocus: () => {},
		...props,
	});

	return wip.asked;
}
