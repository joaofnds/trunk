import type { ComparedCommits, RowClick } from "./compare-select.js";

/** The commits the reader chose, and how the graph asks for others. */
export interface GraphSelection {
	/** The commit whose details are shown. */
	readonly shownOid: string | null;
	/** The commit chosen last, which runs ahead of `shownOid` while its details
	 *  are read. */
	readonly requestedOid: string | null;
	readonly compared: ReadonlySet<string>;
	click(oid: string, click: RowClick): void;
	select(oid: string): void;
	compareCommits(commits: ComparedCommits): void;
	/** Starts a watch that tells whether the reader has asked for nothing since. */
	intent(): () => boolean;
}
