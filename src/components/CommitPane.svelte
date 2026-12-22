<script lang="ts">
import type { Component, ComponentProps, Snippet } from "svelte";
import type { CommitNavigation } from "../lib/commit-navigation.svelte.js";
import type { CommitSelection } from "../lib/commit-selection.svelte.js";
import type { Comparison } from "../lib/comparison.svelte.js";
import { fileKey } from "../lib/file-status.js";
import { afterRev, beforeRev } from "../lib/rev-spec.js";
import {
	type ChangedFile,
	type ShownFile,
	shownFileOf,
} from "../lib/shown-file.js";
import type CommitDetail from "./CommitDetail.svelte";
import CommitDetailLoading from "./CommitDetailLoading.svelte";
import LazyView from "./LazyView.svelte";
import type { CommitDetailContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	commit: CommitSelection<Component<ComponentProps<typeof CommitDetail>>>;
	comparison: Comparison;
	navigation: CommitNavigation;
	panels: typeof repoPanels;
	detailContext: CommitDetailContext;
	pagerKeys: boolean;
	onfilehistory: (shown: ShownFile) => void;
	/** What the pane shows while no commit is chosen. */
	children: Snippet;
}

const {
	commit,
	comparison,
	navigation,
	panels,
	detailContext,
	pagerKeys,
	onfilehistory,
	children,
}: Props = $props();

const details = $derived(commit.details);
const compared = $derived(comparison.details);

/** Opens the diff of a listed file, then its history beside that diff. */
function pressCommitFileHistory(file: ChangedFile) {
	const { detail } = details;
	if (detail === null) return;

	void navigation.openFile(fileKey(file));
	pressHistory(
		shownFileOf(
			{
				before: beforeRev("commit", detail.parent_oids[0] ?? null),
				after: afterRev("commit", detail.oid),
			},
			file,
			{ ofCommit: true },
		),
	);
}

function pressComparedFileHistory(file: ChangedFile) {
	const { detail: target, pair } = compared;
	if (target === null) return;

	void navigation.openComparedFile(fileKey(file));
	pressHistory(
		shownFileOf(
			{
				before: beforeRev("commit", null, pair?.baseOid ?? null),
				after: afterRev("commit", target.oid),
			},
			file,
			{ ofCommit: false },
		),
	);
}

function pressHistory(shown: ShownFile | null) {
	if (shown !== null) onfilehistory(shown);
}
</script>

{#if compared.pair && compared.detail}
	{@const target = compared.detail}
	<LazyView
		load={panels.ComparePanel}
		label="comparison"
		oncancel={() => navigation.closeComparison()}
	>
		{#snippet children(ComparePanel)}
			<ComparePanel
				repoPath={detailContext.repoPath}
				treeViewEnabled={detailContext.treeViewEnabled}
				ontreeviewtoggle={detailContext.ontreeviewtoggle}
				base={compared.base}
				{target}
				stat={compared.stat}
				fileDiffs={compared.files}
				selectedFile={comparison.diff.path}
				onfileselect={(path) => navigation.openComparedFile(path)}
				onfilehistory={pressComparedFileHistory}
				onswap={() => navigation.swapComparison()}
				onclose={() => navigation.closeComparison()}
			/>
		{/snippet}
	</LazyView>
{:else if commit.loadingOid}
	<CommitDetailLoading
		oid={commit.loadingOid}
		awaiting={commit.awaitedMachine}
		onclose={() => navigation.clear()}
		nav={navigation.requestedPager}
		onnavigate={(oid) => navigation.goTo(oid)}
		{pagerKeys}
	/>
{:else if commit.oid && details.detail && commit.DetailPanel}
	{@const commitDetail = details.detail}
	{@const DetailPanel = commit.DetailPanel}
	<DetailPanel
		{...detailContext}
		{commitDetail}
		stat={details.stat}
		fileDiffs={details.files}
		selectedFile={commit.diff.path}
		onfileselect={(path) => navigation.openFile(path)}
		onfilehistory={pressCommitFileHistory}
		oncompareparent={(parentOid) =>
			navigation.compareParent(commitDetail.oid, parentOid)}
		onclose={() => navigation.clear()}
		nav={navigation.pager}
		navigationNav={navigation.requestedPager}
		onnavigate={(oid) => navigation.goTo(oid)}
		{pagerKeys}
	/>
{:else}
	{@render children()}
{/if}
