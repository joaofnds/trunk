import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import UncommittedRow from "../../components/graph/UncommittedRow.svelte";
import { EVERY_COLUMN_SHOWN } from "../../lib/graph/column-visibility.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

export function showUncommittedRow(
	props: Partial<ComponentProps<typeof UncommittedRow>> = {},
): readonly string[] {
	const asked: string[] = [];
	render(UncommittedRow, {
		selected: false,
		passedBySearch: false,
		columnVisibility: EVERY_COLUMN_SHOWN,
		diffStat: undefined,
		commentTally: {},
		wipMessage: "",
		wipStats: NOTHING_CHANGED,
		draftSummaryFocused: false,
		onfocusdraftsummary: () => asked.push("edit the draft"),
		onselect: () => asked.push("select"),
		onenter: () => {},
		onleave: () => {},
		onfocus: () => {},
		...props,
	});

	return asked;
}
