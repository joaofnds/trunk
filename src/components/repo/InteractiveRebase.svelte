<script lang="ts">
import { loadOf } from "../../lib/diff/diff-load.js";
import { pathKey } from "../../lib/files/file-status.js";
import { inertWhile } from "../../lib/inert-while.js";
import type { Searchable } from "../../lib/repo/find-request.svelte.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { DrawnPane } from "../../lib/repo/side-panes.svelte.js";
import Splitter from "../../lib/ui/Splitter.svelte";
import LazyView from "../LazyView.svelte";
import type { CommitDetailContext, DiffContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace;
	panels: typeof repoPanels;
	repoPath: string;
	keysActive: boolean;
	detailPane: DrawnPane;
	diffContext: DiffContext;
	detailContext: CommitDetailContext;
	onready: () => void;
}

const {
	workspace,
	panels,
	repoPath,
	keysActive,
	detailPane,
	diffContext,
	detailContext,
	onready,
}: Props = $props();

const { diffOptions, rebase, review } = $derived(workspace);
const { details, diff } = $derived(rebase);
const file = $derived(diff.path);
const load = loadOf({
	read: () => diff,
	contentMode: () => diffContext.contentMode,
	retry: () => void diff.reread(diffOptions()),
});
let plan = $state<Searchable | null>(null);
let diffPanel = $state<Searchable | null>(null);

export function findTarget(): Searchable | null {
	return file === null ? plan : diffPanel;
}
</script>

<section
	aria-label="Interactive rebase"
	class="absolute inset-0 flex overflow-hidden"
>
	<div class="relative min-w-0 flex-1 overflow-hidden">
		<div
			class="absolute inset-0 flex-col"
			class:flex={file === null}
			class:hidden={file !== null}
		>
			<LazyView
				{onready}
				active={file === null}
				load={panels.RebaseEditor}
				label="rebase editor"
				oncancel={() => rebase.close()}
			>
				{#snippet children(RebaseEditor)}
					{#if rebase.previewed}
						<RebaseEditor
							bind:this={plan}
							{repoPath}
							commits={rebase.previewed.todo.items}
							branchName={rebase.previewed.branchName}
							base={rebase.previewed.base}
							onclose={() => rebase.close()}
							onstart={(steps) => rebase.start(steps)}
							onfocuschange={(oid) => void rebase.focus(oid)}
						/>
					{/if}
				{/snippet}
			</LazyView>
		</div>
		{#if file !== null}
			<div class="absolute inset-0">
				<LazyView
					{onready}
					oncancel={() => diff.close()}
					load={panels.DiffPanel}
					label="diff"
				>
					{#snippet children(DiffPanel)}
						<DiffPanel
							bind:this={diffPanel}
							{...diffContext}
							{keysActive}
							file={diff.file}
							listed={diff.listed}
							commitDetail={details.detail}
							selectedPath={file}
							diffKind="commit"
							composerSession={review.composerFor(rebase.composerTarget)}
							composerTarget={rebase.composerTarget}
							takesComments={workspace.takesComments({
								compare: false,
								reviewMode: false,
							})}
							viewComments={workspace.rebaseComments}
							{load}
							onloadfullfile={(path) =>
								diff.fullFile(pathKey(path), diffOptions())}
							onclose={() => diff.close()}
						/>
					{/snippet}
				</LazyView>
			</div>
		{/if}
	</div>
	<Splitter
		variant="pane"
		aria-label="Resize detail pane"
		value={detailPane.width}
		min={0}
		max={detailPane.max}
		onstep={(delta) => detailPane.step(delta)}
		ontoggle={() => detailPane.toggle()}
		onmousedown={(e) => detailPane.startResize(e)}
	/>
	<div
		class="flex shrink-0 flex-col overflow-hidden"
		style:width="{detailPane.width}px"
		{@attach inertWhile(detailPane.collapsed)}
	>
		{#if rebase.shownDetail}
			{@const commitDetail = rebase.shownDetail}
			<LazyView
				load={panels.CommitDetail}
				label="commit details"
				oncancel={() => rebase.dismissDetail()}
			>
				{#snippet children(CommitDetail)}
					<CommitDetail
						{...detailContext}
						{commitDetail}
						stat={details.stat}
						files={details.files}
						selectedFile={file}
						onfileselect={(path) => void diff.open(path, diffOptions())}
						onclose={() => rebase.dismissDetail()}
					/>
				{/snippet}
			</LazyView>
		{:else}
			<div
				class="flex items-center justify-center h-full text-text-muted text-body"
			>
				Select a commit to view details
			</div>
		{/if}
	</div>
</section>
