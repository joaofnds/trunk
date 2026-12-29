<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import GitBranch from "@lucide/svelte/icons/git-branch";
import GitMerge from "@lucide/svelte/icons/git-merge";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import Badge from "../Badge.svelte";
import Banner from "../Banner.svelte";
import Button from "../Button.svelte";
import KeyLegend from "../KeyLegend.svelte";
import PaneBar from "../PaneBar.svelte";
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Banner</h2
	>
	<div class="flex flex-col gap-2">
		<Banner tone="warning">
			{#snippet icon()}
				<GitMerge />
			{/snippet}
			<span data-catalog-text class="text-callout text-text"
				>Merging feature into main</span
			>
		</Banner>
		<Banner tone="info">
			{#snippet icon()}
				<GitBranch />
			{/snippet}
			<span data-catalog-text class="text-callout text-text"
				>Bisecting in your terminal</span
			>
		</Banner>
		<Banner tone="neutral">
			{#snippet icon()}
				<EyeOff />
			{/snippet}
			<span data-catalog-text class="text-callout text-text"
				>3 whitespace changes are hidden</span
			>
		</Banner>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>PaneBar</h2
	>
	{#snippet paneActions()}
		<Button icon size="sm" variant="ghost" aria-label="Search"
			><Search /></Button
		>
		<Button icon size="sm" variant="ghost" aria-label="Close"><X /></Button>
	{/snippet}
	<div class="flex flex-col gap-2">
		<PaneBar actions={paneActions}>
			<span data-catalog-text class="text-callout font-semibold text-text"
				>Comparing</span
			>
		</PaneBar>
		<PaneBar raised actions={paneActions}>
			<span data-catalog-text class="text-callout text-text"
				>3 files changed</span
			>
		</PaneBar>
		<PaneBar lead="mark" actions={paneActions}>
			<Badge variant="label"><span data-catalog-text>a1b2c3d</span></Badge>
		</PaneBar>
		<div class="w-1/6">
			<PaneBar wraps actions={paneActions}>
				<span data-catalog-text class="text-callout font-semibold text-text"
					>A bar with no room for both</span
				>
			</PaneBar>
		</div>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>KeyLegend</h2
	>
	<div data-catalog-labels>
		<KeyLegend
			shortcuts={[
				{ keys: ["J", "K"], action: "Move" },
				{ keys: ["⌘", "↵"], action: "Save" },
				{ keys: ["esc"], action: "Close" },
			]}
		/>
	</div>
</section>
