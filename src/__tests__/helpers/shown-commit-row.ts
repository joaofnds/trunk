import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import CommitRow from "../../components/graph/CommitRow.svelte";
import type { GraphCommit } from "../../lib/command-replies.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { clockContext } from "./clock-context.js";
import { makeCommit } from "./factories.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

const EVERY_COLUMN: ColumnVisibility = {
	ref: true,
	graph: true,
	message: true,
	diff: true,
	author: true,
	date: true,
	sha: true,
};

type RowProps = Partial<Omit<ComponentProps<typeof CommitRow>, "commit">>;

/** The row of a commit, `abc1234567` unless the test says otherwise, with every
 *  column but the `hidden` one, and what it asked for. */
export function showCommitRow(
	commit: Partial<GraphCommit> = {},
	{ hidden, ...props }: RowProps & { hidden?: keyof ColumnVisibility } = {},
	scheduler = new FakeScheduler(),
): readonly string[] {
	const asked: string[] = [];
	render(CommitRow, {
		props: {
			commit: makeCommit({ oid: "abc1234567", ...commit }),
			columnVisibility: hidden
				? { ...EVERY_COLUMN, [hidden]: false }
				: EVERY_COLUMN,
			onselect: (oid, how) => {
				const compares = how?.compare ? " compare" : "";
				const ranges = how?.range ? " range" : "";
				asked.push(`select ${oid}${compares}${ranges}`);
			},
			oncontextmenu: (_, { oid }) => asked.push(`menu ${oid}`),
			onenter: () => asked.push("enter"),
			onleave: () => asked.push("leave"),
			onfocusdraftsummary: () => asked.push("edit the draft"),
			onfocus: () => {},
			selected: false,
			isSearchMatch: false,
			isCurrentMatch: false,
			isSearchActive: false,
			inSession: false,
			isPendingBase: false,
			commentTally: null,
			draftSummaryFocused: false,
			wipMessage: "",
			wipStats: NOTHING_CHANGED,
			diffStat: undefined,
			messageScrollX: 0,
			...props,
		},
		context: clockContext(scheduler),
	});

	return asked;
}
