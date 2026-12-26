import { describe, expect, it } from "vitest";
import { keepRunning } from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { pushOutlivingItsTab } from "../../__tests__/helpers/tabs/outliving-push.js";
import { toasts } from "../toast.svelte.js";
import type { TabInfo } from "./tab-info.js";
import { TabStates } from "./tab-states.svelte.js";

const TRUNK: TabInfo = {
	id: "first",
	repoPath: "/repos/trunk",
	repoName: "trunk",
};

function statesHearing() {
	const fetched: string[] = [];
	const unrecovered: string[] = [];
	const states = new TabStates({
		onfetched: (tabId) => fetched.push(tabId),
		onunrecovered: (error) => unrecovered.push(error),
	});

	return { states, fetched, unrecovered };
}

describe(TabStates, () => {
	it("says which tab finished a fetch", async () => {
		RepositoryReadHost.untilTestEnds().accepts("git_fetch");
		const { states, fetched } = statesHearing();
		states.create({ id: "first", repoPath: null });
		states.create({ id: "second", repoPath: null });

		await states
			.of("second")
			.remoteState.run("git_fetch", { path: "/repo" }, "Fetched");

		expect(fetched).toEqual(["second"]);
	});

	describe("when a tab's unsaved work is read back", () => {
		it("says nothing", () => {
			const { states, unrecovered } = statesHearing();
			states.create(TRUNK);

			states.of(TRUNK.id).recovered(null);

			expect(unrecovered).toEqual([]);
		});

		it("says why some of it is not back", () => {
			const { states, unrecovered } = statesHearing();
			states.create(TRUNK);

			states.of(TRUNK.id).recovered("The commit message could not be read.");

			expect(unrecovered).toEqual(["The commit message could not be read."]);
		});
	});

	it("hands a running operation to the next tab of its repository", () => {
		const { states } = statesHearing();
		states.create(TRUNK);
		const running = states.of(TRUNK.id).remoteState;
		keepRunning(running, "push");

		states.drop(TRUNK);
		states.create({ id: "second", repoPath: "/repos/trunk/" });

		expect(states.of("second").remoteState).toBe(running);
	});

	describe("when a tab closes while its push runs", () => {
		it("names the repository once the push finishes", async () => {
			const { states } = statesHearing();
			const succeed = await pushOutlivingItsTab(states);

			await succeed();

			expect(toasts.items).toMatchObject([
				{ message: "The push from trunk finished after its tab closed." },
			]);
		});

		it("says no more than usual once another tab shows the repository", async () => {
			const { states } = statesHearing();
			const succeed = await pushOutlivingItsTab(states);
			states.create({ id: "second", repoPath: "/repos/trunk/" });

			await succeed();

			expect(toasts.items).toMatchObject([{ message: "Pushed successfully" }]);
		});
	});

	it("starts afresh once the closed tab's operation has finished", async () => {
		const { states } = statesHearing();
		states.create(TRUNK);
		const finished = states.of(TRUNK.id).remoteState;
		const end = keepRunning(finished, "push");
		states.drop(TRUNK);
		await end();

		states.create({ ...TRUNK, id: "second" });

		expect(states.of("second").remoteState).not.toBe(finished);
	});

	it("keeps nothing of a tab it forgets", () => {
		const { states } = statesHearing();
		states.create(TRUNK);
		const running = states.of(TRUNK.id).remoteState;
		keepRunning(running, "push");

		states.forget(TRUNK.id);
		states.create({ ...TRUNK, id: "second" });

		expect(states.of("second").remoteState).not.toBe(running);
	});
});
