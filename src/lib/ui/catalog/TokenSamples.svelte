<script lang="ts" module>
import tokens from "../../../tokens.css?raw";
import { itemAt } from "../../item-at.js";

const DECLARED = Array.from(
	tokens.matchAll(/^\t(--[\w-]+):/gm),
	(declaration) => itemAt(declaration, 1),
);
const COLORS = DECLARED.filter((name) => name.startsWith("--color-"));
const LANES = DECLARED.filter((name) => /^--lane-\d$/.test(name));
const SPACES = DECLARED.filter((name) => /^--space-\d$/.test(name));
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Color roles</h2
	>
	<ul class="grid grid-cols-6 gap-2">
		{#each COLORS as name (name)}
			<li class="flex min-w-0 items-center gap-2">
				<span
					class="size-6 shrink-0 rounded border border-border"
					style:background="var({name})"
				></span>
				<span
					data-catalog-text
					class="min-w-0 flex-1 truncate font-mono text-caption text-text-muted"
					>{name}</span
				>
			</li>
		{/each}
	</ul>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Graph lanes</h2
	>
	<ul class="flex gap-2">
		{#each LANES as name (name)}
			<li class="size-6 rounded" style:background="var({name})"></li>
		{/each}
	</ul>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Spacing</h2
	>
	<ul class="flex flex-col gap-2">
		{#each SPACES as name (name)}
			<li class="flex items-center gap-2">
				<span class="h-4 rounded bg-accent" style:width="var({name})"></span>
				<span
					data-catalog-text
					class="flex-1 font-mono text-caption text-text-muted"
					>{name}</span
				>
			</li>
		{/each}
	</ul>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Type</h2
	>
	<p data-catalog-text class="text-caption"
		>caption: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="text-small"
		>small: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="text-callout"
		>callout: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="text-body"
		>body: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="text-title"
		>title: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="text-display"
		>display: The quick brown fox jumps over the lazy dog</p
	>
	<p data-catalog-text class="font-mono text-body"
		>mono: git rebase --interactive HEAD~3</p
	>
	<p class="grid grid-cols-3 gap-4 text-body">
		<span data-catalog-text class="font-regular">regular</span>
		<span data-catalog-text class="font-medium">medium</span>
		<span data-catalog-text class="font-semibold">semibold</span>
	</p>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Radius and elevation</h2
	>
	<div class="flex items-center gap-6">
		<div
			class="size-control-lg rounded border border-border-strong bg-surface"
		></div>
		<div class="size-control-lg rounded bg-surface-raised shadow-sm"></div>
		<div class="size-control-lg rounded bg-surface-raised shadow-md"></div>
		<div class="size-control-lg rounded bg-surface-raised shadow-lg"></div>
	</div>
</section>
