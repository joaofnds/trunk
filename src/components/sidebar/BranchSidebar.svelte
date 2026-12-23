<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import { untrack } from "svelte";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import type { GraphResponse, RefsResponse } from "../../lib/command-replies.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import type { FormRequest } from "../../lib/form-request.js";
import type { OpenMessageEditor } from "../../lib/refs/branch-menu.js";
import { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { isEmpty, matching } from "../../lib/refs/ref-list.js";
import { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import { SidebarRefs } from "../../lib/refs/sidebar-refs.svelte.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import TextField from "../../lib/ui/TextField.svelte";
import InputDialog from "../InputDialog.svelte";
import LocalBranches from "./LocalBranches.svelte";
import RemoteBranches from "./RemoteBranches.svelte";
import Stashes from "./Stashes.svelte";
import Tags from "./Tags.svelte";

interface Props {
	/** Fixed for as long as the sidebar is mounted. */
	repoPath: string;
	/** The tab's remote operation, which a remote delete from a menu runs as. */
	remoteState: RemoteState;
	onrefreshed?: () => void;
	onrefschange?: (refs: RefsResponse) => void;
	/** The graph as the backend re-laid it out after a visibility change. */
	onvisibilitychanged?: (graph: GraphResponse) => void;
	/** How many rows the graph holds, so a rebuild answers with the same depth. */
	loadedRows?: () => number;
	onrefnavigate?: (refNameOrOid: string) => void;
	/** Fires once the persisted hidden-ref set for this repo is known and, if it
	 *  hides anything, has been pushed to the backend -- whether that read
	 *  succeeded or failed. CommitGraph's first page load waits on it so it
	 *  never paints against the backend's unfiltered default. */
	onvisibilityresolved?: () => void;
	/** Whether the view's repo-changed listener has registered. The stored set's
	 *  push, not its read, waits for it, since the push answers with the view's
	 *  first graph. Defaults to true for a sidebar with no view. */
	repoListenerSettled?: boolean;
	refreshSignal?: number;
	refreshImmediately?: boolean;
	workingTreeDirty?: boolean;
	onopenrebaseeditor?: (target: RebasePreviewTarget) => void;
	onopenmessageeditor?: OpenMessageEditor;
}

const {
	repoPath,
	remoteState,
	onrefreshed,
	onrefschange,
	onvisibilitychanged,
	loadedRows,
	onrefnavigate,
	onvisibilityresolved,
	repoListenerSettled = true,
	refreshSignal = 0,
	refreshImmediately = false,
	workingTreeDirty,
	onopenrebaseeditor,
	onopenmessageeditor,
}: Props = $props();

let search = $state("");
let searchField = $state<HTMLInputElement | null>(null);

const path = untrack(() => repoPath);
const refs = new SidebarRefs(path, getScheduler(), {
	get refreshSignal() {
		return refreshSignal;
	},
	get refreshImmediately() {
		return refreshImmediately;
	},
	onread: (read) => onrefschange?.(read),
});
const hidden = new HiddenRefs(path, {
	get listening() {
		return repoListenerSettled;
	},
	loadedRows: () => loadedRows?.() ?? 0,
	onlaidout: (graph) => onvisibilitychanged?.(graph),
	onresolved: () => onvisibilityresolved?.(),
});
const actions = new SidebarRefActions(path, {
	get remoteState() {
		return remoteState;
	},
	get head() {
		return refs.list.local.find(({ isHead }) => isHead)?.shown;
	},
	get search() {
		return search;
	},
	get dirty() {
		return workingTreeDirty;
	},
	get openMessageEditor() {
		return onopenmessageeditor;
	},
	get openRebaseEditor() {
		return onopenrebaseeditor;
	},
	goTo,
	onchanged: async () => {
		await refs.reload();
		onrefreshed?.();
	},
});

const all = $derived(refs.list);
const shown = $derived(search ? matching(all, search) : all);

function goTo(refNameOrOid: string) {
	onrefnavigate?.(refNameOrOid);
}

function focusSearch() {
	searchField?.focus();
	searchField?.select();
}

function onSearchKeydown(event: KeyboardEvent) {
	if (event.key !== "Escape" || !search || event.isComposing) return;

	event.preventDefault();
	event.stopPropagation();
	search = "";
}

function submitForm({ onsubmit }: FormRequest, values: Record<string, string>) {
	actions.form = null;
	void onsubmit(values);
}
</script>

<aside
	data-testid="branch-sidebar"
	use:filterShortcut={focusSearch}
	class="w-full min-w-0 bg-surface flex flex-col overflow-hidden"
>
	<div class="p-2 shadow-hairline">
		<TextField
			size="lg"
			placeholder="Filter"
			aria-label="Filter branches, tags, stashes"
			aria-keyshortcuts="/"
			bind:ref={searchField}
			onkeydown={onSearchKeydown}
			bind:value={search}
		>
			{#snippet leading()}
				<Search size={12} />
			{/snippet}
		</TextField>
	</div>

	<div class="flex-1 overflow-y-auto">
		<LocalBranches
			branches={shown.local}
			total={all.local.length}
			{search}
			loading={refs.loading}
			{hidden}
			{actions}
		/>
		<RemoteBranches
			branches={shown.remote}
			total={all.remote.length}
			{search}
			{hidden}
			{actions}
		/>
		<Tags
			tags={shown.tags}
			total={all.tags.length}
			{search}
			{hidden}
			{actions}
		/>
		<Stashes
			repoPath={path}
			stashes={shown.stashes}
			total={all.stashes.length}
			{search}
			{hidden}
			ongoto={goTo}
			onchanged={() => refs.reload()}
		/>
		{#if search && refs.known && !refs.loading && isEmpty(shown)}
			<p class="px-3 py-2 text-callout text-text-muted" role="status">
				No matching refs or stashes
			</p>
		{/if}
	</div>

	{#if actions.form}
		{@const request = actions.form}
		<InputDialog
			title={request.title}
			confirmLabel={request.confirmLabel}
			fields={request.fields}
			onsubmit={(values) => submitForm(request, values)}
			oncancel={() => (actions.form = null)}
		/>
	{/if}
</aside>
