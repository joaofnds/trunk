import { describe, expect, it } from "vitest";
import { TabStates } from "./tab-states.svelte.js";
import type { TabInfo } from "./tab-types.js";

const TRUNK: TabInfo = {
	id: "first",
	repoPath: "/repos/trunk",
	repoName: "trunk",
	dirty: false,
};

function statesHearing() {
	const fetched: string[] = [];
	const states = new TabStates((tabId) => fetched.push(tabId));

	return { states, fetched };
}

describe(TabStates, () => {
	it("says which tab finished a fetch", () => {
		const { states, fetched } = statesHearing();
		states.create("first");
		states.create("second");

		states.of("second").remoteState.fetchCompleted();

		expect(fetched).toEqual(["second"]);
	});

	it("hands a running operation to the next tab of its repository", () => {
		const { states } = statesHearing();
		states.create(TRUNK.id, TRUNK.repoPath);
		const running = states.of(TRUNK.id).remoteState;
		running.isRunning = true;

		states.drop(TRUNK);
		expect(running.closedTabName).toBe("trunk");
		states.create("second", "/repos/trunk/");

		expect(states.of("second").remoteState).toBe(running);
		expect(running.closedTabName).toBeNull();
	});

	it("starts afresh once the closed tab's operation has finished", () => {
		const { states } = statesHearing();
		states.create(TRUNK.id, TRUNK.repoPath);
		const finished = states.of(TRUNK.id).remoteState;
		finished.isRunning = true;
		states.drop(TRUNK);
		finished.isRunning = false;

		states.create("second", TRUNK.repoPath);

		expect(states.of("second").remoteState).not.toBe(finished);
	});

	it("keeps nothing of a tab it forgets", () => {
		const { states } = statesHearing();
		states.create(TRUNK.id, TRUNK.repoPath);
		const running = states.of(TRUNK.id).remoteState;
		running.isRunning = true;

		states.forget(TRUNK.id);
		states.create("second", TRUNK.repoPath);

		expect(states.of("second").remoteState).not.toBe(running);
	});
});
