import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { TabState } from "../../lib/tabs/tab-states.svelte.js";
import { idleRemote } from "./remote-state.js";

/** What the window keeps for a tab just opened, which runs no remote operation
 *  unless `remoteState` does. */
export function aTabState(remoteState: RemoteState = idleRemote()): TabState {
	return new TabState(remoteState, () => {});
}
