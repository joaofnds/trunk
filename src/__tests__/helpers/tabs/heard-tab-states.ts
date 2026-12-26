import { TabStates } from "../../../lib/tabs/tab-states.svelte.js";

export function statesHearing() {
	const fetched: string[] = [];
	const unrecovered: string[] = [];
	const states = new TabStates({
		onfetched: (tabId) => fetched.push(tabId),
		onunrecovered: (error) => unrecovered.push(error),
	});

	return { states, fetched, unrecovered };
}
