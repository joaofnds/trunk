import { describe, expect, it } from "vitest";
import { aStopOf, UP_TO_DATE } from "../../__tests__/helpers/outcomes.js";
import { aPull } from "../../__tests__/helpers/pulled.js";
import { aFailureOf } from "../../__tests__/helpers/remote-state.js";
import { noticeMessage, noticeOfPull } from "./remote-notice.js";

const KEPT = { kind: "kept", name: "Trunk: changes before pull" } as const;
const NOT_SAVED = {
	kind: "not_saved",
	why: "failed to lock file 'refs/stash.lock' for writing: ",
} as const;

describe(noticeOfPull, () => {
	it("leaves nothing to read of a pull that landed", () => {
		expect(noticeOfPull(aPull())).toBeNull();
	});

	it("leaves nothing to read of a pull that found no new commits", () => {
		expect(noticeOfPull(aPull({ outcome: UP_TO_DATE }))).toBeNull();
	});
});

describe(noticeMessage, () => {
	it("says why an operation failed", () => {
		const notice = aFailureOf("push", { code: "no_upstream", message: "raw" });

		expect(noticeMessage(notice)).toBe(
			"Could not push because this branch has no upstream on the remote",
		);
	});

	it("says how to go on from a stopped rebase", () => {
		expect(
			noticeMessage({
				kind: "pulled",
				pulled: aPull({ outcome: aStopOf("rebase") }),
			}),
		).toBe(
			"Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase.",
		);
	});

	it("says how to go on from a stopped merge", () => {
		expect(
			noticeMessage({
				kind: "pulled",
				pulled: aPull({ outcome: aStopOf("merge") }),
			}),
		).toBe(
			"Pulled with a merge and stopped on a conflict. Resolve the conflicted files, then commit the merge.",
		);
	});

	it("names the copy a stopped pull kept", () => {
		const stopped = aPull({ outcome: aStopOf("rebase"), safety_copy: KEPT });

		expect(noticeMessage({ kind: "pulled", pulled: stopped })).toBe(
			"Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
		);
	});

	it("says a pull was up to date before it says why no copy was saved", () => {
		const pulled = aPull({ outcome: UP_TO_DATE, safety_copy: NOT_SAVED });

		expect(noticeMessage({ kind: "pulled", pulled })).toMatch(
			/^Already up to date\. /,
		);
	});

	it("names the copy a pull that landed kept", () => {
		expect(
			noticeMessage({ kind: "pulled", pulled: aPull({ safety_copy: KEPT }) }),
		).toBe(
			"The pull finished. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
		);
	});

	it("says a pull landed without its safety copy, and why", () => {
		expect(
			noticeMessage({
				kind: "pulled",
				pulled: aPull({ safety_copy: NOT_SAVED }),
			}),
		).toBe(
			"The pull finished. Trunk could not save a copy of your changes before the pull: failed to lock file 'refs/stash.lock' for writing",
		);
	});
});
