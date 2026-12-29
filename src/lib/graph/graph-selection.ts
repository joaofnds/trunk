import type { ComparedCommits, RowClick } from "./compare-select.js";

export interface GraphSelection {
	readonly shownOid: string | null;
	/** Ahead of `shownOid` while its details are read. */
	readonly requestedOid: string | null;
	readonly compared: ReadonlySet<string>;
	click(oid: string, click: RowClick): void;
	select(oid: string): void;
	compareCommits(commits: ComparedCommits): void;
	/** The watch tells whether the reader has asked for nothing since. */
	watchForRequests(): () => boolean;
}
