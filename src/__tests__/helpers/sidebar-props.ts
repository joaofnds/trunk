import type { ComponentProps } from "svelte";
import type BranchSidebar from "../../components/sidebar/BranchSidebar.svelte";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { idleRemote } from "./remote-state.js";

/** What the sidebar of `repoPath` takes from a tab with a clean working tree
 *  that has asked for no refresh. Nobody acts on what the sidebar asks for. */
export function sidebarOf(
	repoPath: string,
): ComponentProps<typeof BranchSidebar> {
	return {
		repoPath,
		remoteState: idleRemote(),
		onrefreshed: () => {},
		onrefschange: () => {},
		onvisibilitychanged: () => {},
		loadedRows: () => 0,
		onrefnavigate: () => {},
		onvisibilityresolved: () => {},
		changes: new FakeRepositoryChanges(),
		workingTreeDirty: false,
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
	};
}
