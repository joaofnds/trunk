<script lang="ts">
import type { Component, ComponentProps, Snippet } from "svelte";
import { sidesOf } from "../../lib/diff/diff-sides.js";
import { fileKey } from "../../lib/files/file-status.js";
import {
	type ChangedFile,
	type ShownFile,
	shownFileOf,
} from "../../lib/files/shown-file.js";
import type { CommitNavigation } from "../../lib/repo/commit-navigation.svelte.js";
import type { CommitSelection } from "../../lib/repo/commit-selection.svelte.js";
import type { Comparison } from "../../lib/repo/comparison.svelte.js";
import LazyView from "../LazyView.svelte";
import type { CommitDetailContext } from "../repo/pane-context.js";
import type { repoPanels } from "../repo/repo-panels.js";
import type CommitDetail from "./CommitDetail.svelte";
import CommitDetailLoading from "./CommitDetailLoading.svelte";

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
		shownFileOf(sidesOf({ kind: "commit", commit: detail }), file, {
			ofCommit: true,
		}),
	);
}

function pressComparedFileHistory(file: ChangedFile) {
	const { detail: target, pair } = compared;
	if (target === null) return;

	void navigation.openComparedFile(fileKey(file));
	pressHistory(
		shownFileOf(
			sidesOf({
				kind: "commit",
				commit: target,
				compareBaseOid: pair?.baseOid ?? null,
			}),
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
		scrollTops={commit.scrollTops}
		nav={navigation.pager}
		navigationNav={navigation.requestedPager}
		onnavigate={(oid) => navigation.goTo(oid)}
		onjump={(oid) => navigation.jumpTo(oid)}
		{pagerKeys}
	/>
{:else}
	{@render children()}
{/if}
