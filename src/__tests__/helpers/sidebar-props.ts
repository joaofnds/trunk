import type { ComponentProps } from "svelte";
import type BranchSidebar from "../../components/sidebar/BranchSidebar.svelte";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";

/** What the sidebar of `repoPath` takes from a tab with a clean working tree
 *  that has asked for no refresh. Nobody acts on what the sidebar asks for. */
export function sidebarOf(
	repoPath: string,
): ComponentProps<typeof BranchSidebar> {
	return {
		repoPath,
		remoteState: createRemoteState(),
		onrefreshed: () => {},
		onrefschange: () => {},
		onvisibilitychanged: () => {},
		loadedRows: () => 0,
		onrefnavigate: () => {},
		onvisibilityresolved: () => {},
		repoListenerSettled: true,
		refreshSignal: 0,
		refreshImmediately: false,
		workingTreeDirty: false,
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
	};
}
