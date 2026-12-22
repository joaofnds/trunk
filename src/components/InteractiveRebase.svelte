<script lang="ts">
import type { ComponentProps } from "svelte";
import { inertWhile } from "../lib/inert-while.js";
import type { RebasePreview } from "../lib/rebase-preview.svelte.js";
import type { DrawnPane } from "../lib/side-panes.svelte.js";
import type { DiffRequestOptions } from "../lib/types.js";
import Splitter from "../lib/ui/Splitter.svelte";
import type CommitDetail from "./CommitDetail.svelte";
import type DiffPanel from "./DiffPanel.svelte";
import LazyView from "./LazyView.svelte";
import type { repoPanels } from "./repo-panels.js";

type Searchable = { openFind(): void };

interface Props {
	rebase: RebasePreview;
	panels: typeof repoPanels;
	repoPath: string;
	keysActive: boolean;
	diffOptions: () => DiffRequestOptions;
	detailPane: DrawnPane;
	detailPaneCollapsed: boolean;
	/** What this diff takes from the window, as each diff in it does. */
	diffContext: Pick<
		ComponentProps<typeof DiffPanel>,
		| "activeReview"
		| "activeReviewId"
		| "composerSession"
		| "composerTarget"
		| "contentMode"
		| "diffPreferences"
		| "editorSessionForThread"
		| "oncontentmodechange"
		| "repoPath"
		| "reviewFilter"
		| "takesComments"
		| "viewComments"
	>;
	/** What these details take from the window, as each commit's in it do. */
	detailContext: Omit<
		ComponentProps<typeof CommitDetail>,
		"commitDetail" | "fileDiffs" | "onclose" | "onfileselect" | "selectedFile"
	>;
	onready?: () => void;
}

const {
	rebase,
	panels,
	repoPath,
	keysActive,
	diffOptions,
	detailPane,
	detailPaneCollapsed,
	diffContext,
	detailContext,
	onready,
}: Props = $props();

const { details, diff } = $derived(rebase);
const file = $derived(diff.path);
let plan = $state<Searchable | null>(null);
let diffPanel = $state<Searchable | null>(null);

/** The view a Find here searches, or null while its code still loads. */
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
							fileDiffs={diff.shown}
							commitDetail={details.detail}
							selectedPath={file}
							diffKind="commit"
							loading={diff.loading}
							payloadStale={!diff.error &&
								diff.mode !== diffContext.contentMode}
							loadError={diff.error}
							onloadfullfile={(path) => diff.fullFile(path, diffOptions())}
							onretry={() => void diff.reload(file, diffOptions())}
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
		onstep={detailPane.step}
		ontoggle={detailPane.toggle}
		onmousedown={detailPane.startResize}
	/>
	<div
		class="flex shrink-0 flex-col overflow-hidden"
		style:width="{detailPane.width}px"
		{@attach inertWhile(detailPaneCollapsed)}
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
						fileDiffs={details.files}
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
