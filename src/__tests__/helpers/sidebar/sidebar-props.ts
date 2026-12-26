import type { ComponentProps } from "svelte";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { idleRemote } from "../remote-state.js";
import type SidebarOnRefs from "./sidebar-on-refs.svelte";

export function sidebarOf(
	repoPath: string,
): ComponentProps<typeof SidebarOnRefs> {
	return {
		repoPath,
		remoteState: idleRemote(),
		loadedRows: 0,
		onlaidout: () => {},
		onhiddenknown: () => {},
		onrefnavigate: () => {},
		changes: new FakeRepositoryChanges(),
		workingTreeDirty: false,
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
	};
}
