<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import { untrack } from "svelte";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import type { FormRequest, FormValues } from "../../lib/form-request.js";
import type { OpenMessageEditor } from "../../lib/message-editor.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { isEmpty, matching } from "../../lib/refs/ref-list.js";
import type { RepoRefs } from "../../lib/refs/repo-refs.svelte.js";
import { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import ListMessage from "../../lib/ui/ListMessage.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import InputDialog from "../InputDialog.svelte";
import LocalBranches from "./LocalBranches.svelte";
import RemoteBranches from "./RemoteBranches.svelte";
import Stashes from "./Stashes.svelte";
import Tags from "./Tags.svelte";

interface Props {
	/** Fixed for as long as the sidebar is mounted. */
	repoPath: string;
	refs: RepoRefs;
	hidden: HiddenRefs;
	remoteState: RemoteState;
	onrefnavigate: (refNameOrOid: string) => void;
	workingTreeDirty: boolean;
	onopenrebaseeditor: (target: RebasePreviewTarget) => void;
	onopenmessageeditor: OpenMessageEditor;
}

const {
	repoPath,
	refs,
	hidden,
	remoteState,
	onrefnavigate,
	workingTreeDirty,
	onopenrebaseeditor,
	onopenmessageeditor,
}: Props = $props();

let search = $state("");
let searchField = $state<HTMLInputElement | null>(null);

const path = untrack(() => repoPath);
const actions = new SidebarRefActions(path, {
	get remoteState() {
		return remoteState;
	},
	get head() {
		return refs.headBranch;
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
});

const all = $derived(refs.list);
const shown = $derived(search ? matching(all, search) : all);
const nothingMatches = $derived(
	search !== "" && refs.known && !refs.loading && isEmpty(shown),
);

function goTo(refNameOrOid: string) {
	onrefnavigate(refNameOrOid);
}

function focusSearch() {
	searchField?.focus();
	searchField?.select();
}

function onSearchKeydown(event: KeyboardEvent) {
	if (event.key !== "Escape" || !search) return;

	event.preventDefault();
	event.stopPropagation();
	search = "";
}

function submitForm({ onsubmit }: FormRequest, values: FormValues) {
	actions.form = null;
	void onsubmit(values);
}
</script>

<aside
	data-testid="branch-sidebar"
	{@attach filterShortcut(focusSearch)}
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
			detachedHead={shown.detachedHead}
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
		/>
		<ListMessage children={nothingMatches ? noMatches : undefined} />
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

{#snippet noMatches()}
	No matching refs or stashes
{/snippet}
