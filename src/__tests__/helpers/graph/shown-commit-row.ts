import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import CommitRow from "../../../components/graph/CommitRow.svelte";
import type { GraphCommit } from "../../../lib/command-replies.js";
import {
	type ColumnVisibility,
	EVERY_COLUMN_SHOWN,
} from "../../../lib/graph/column-visibility.js";
import { clockContext } from "../clock-context.js";
import { makeCommit } from "../factories.js";

type RowProps = Partial<Omit<ComponentProps<typeof CommitRow>, "commit">>;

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
				? { ...EVERY_COLUMN_SHOWN, [hidden]: false }
				: EVERY_COLUMN_SHOWN,
			onselect: (oid, click) => asked.push(`${click} ${oid}`),
			oncontextmenu: (_, { oid }) => asked.push(`menu ${oid}`),
			onenter: () => asked.push("enter"),
			onleave: () => asked.push("leave"),
			onfocus: () => {},
			selected: false,
			standing: null,
			inSession: false,
			isPendingBase: false,
			commentTally: null,
			diffStat: undefined,
			messageScrollX: 0,
			...props,
		},
		context: clockContext(scheduler),
	});

	return asked;
}
