import type {
	CommitPager,
	CommitSteps,
} from "../../../lib/repo/commit-pager.js";

interface Place {
	readonly shown: CommitPager;
	readonly from?: CommitPager;
	readonly keys?: boolean;
}

/** Records each commit a pane steps to, and goes to none of them. */
export class RecordedSteps implements CommitSteps {
	readonly shown: CommitPager;
	readonly from: CommitPager;
	readonly keys: boolean;
	readonly taken: string[] = [];

	constructor({ shown, from = shown, keys = true }: Place) {
		this.shown = shown;
		this.from = from;
		this.keys = keys;
	}

	readonly goTo = (oid: string): void => {
		this.taken.push(oid);
	};
}
