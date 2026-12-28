import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { StoppedOperation } from "./stopped-operation.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(StoppedOperation, () => {
	it.each([
		[
			"merge",
			"Abort merge? This will discard all merge progress and return to the previous state. This cannot be undone.",
		],
		[
			"rebase",
			"Abort rebase? This will discard all rebase progress and any uncommitted changes, and return to the previous state. This cannot be undone.",
		],
		[
			"cherry_pick",
			"Abort cherry-pick? This will discard the in-progress cherry-pick and return to the previous state. This cannot be undone.",
		],
		[
			"revert",
			"Abort revert? This will discard the in-progress revert and return to the previous state. This cannot be undone.",
		],
	] as const)("says what an abort of a %s discards", async (kind, question) => {
		const stopped = new StoppedOperation("/repo", {
			openMessageEditor: async () => null,
			onsettled: () => {},
		});

		await stopped.abort(kind);

		expect(host.dialog.questions).toEqual([question]);
	});
});
