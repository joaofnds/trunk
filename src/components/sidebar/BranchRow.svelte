<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import Tag from "@lucide/svelte/icons/tag";
import { visibilityVerb } from "../../lib/refs/ref-visibility.js";
import type { TextFont } from "../../lib/text-measure.js";
import Row, { type RowTone } from "../../lib/ui/Row.svelte";
import RowAction from "../../lib/ui/RowAction.svelte";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import RefName from "../RefName.svelte";
import VisibilityIcon from "./VisibilityIcon.svelte";

const FONT: TextFont = { family: "sans", weight: "regular", step: "callout" };
const HEAD_FONT: TextFont = { ...FONT, weight: "semibold" };

interface Props {
	name: string;
	kind: "branch" | "tag";
	isHead: boolean;
	isLoading: boolean;
	ahead: number;
	behind: number;
	onclick: () => void;
	ondblclick: (() => void) | undefined;
	oncontextmenu: (event: MouseEvent) => void;
	hidden: boolean;
	ontogglevisibility: (() => void) | undefined;
}

const {
	name,
	kind,
	isHead,
	isLoading,
	ahead,
	behind,
	onclick,
	ondblclick,
	oncontextmenu,
	hidden,
	ontogglevisibility,
}: Props = $props();

function rowTone(): RowTone {
	if (isHead) return "current";

	if (hidden) return "muted";

	return "plain";
}

const tone = $derived(rowTone());

function openMenu(event: MouseEvent) {
	event.preventDefault();
	oncontextmenu(event);
}
</script>

{#snippet eye()}
	<RowAction
		data-testid="branch-row-visibility-btn"
		onclick={() => ontogglevisibility?.()}
		oncontextmenu={openMenu}
		aria-label="{visibilityVerb(hidden)} {name}"
	>
		<VisibilityIcon {hidden} />
	</RowAction>
{/snippet}

<!--
	The eye leaves the row when idle, so the name gets the full width instead of
	truncating against a gutter for an icon that is not there, following VS Code's
	SCM view. A hidden ref keeps it: the eye is the only thing saying the ref is
	hidden, so it cannot depend on the pointer being there.
-->
<div data-testid="branch-row" data-hidden={hidden}>
	<Row
		{tone}
		reveal={hidden ? "always" : "hover"}
		aria-label={name}
		busy={isLoading}
		onclick={() => onclick()}
		ondblclick={() => ondblclick?.()}
		oncontextmenu={openMenu}
		actions={ontogglevisibility ? eye : undefined}
	>
		{#if kind === "tag"}
			<span class="shrink-0 inline-flex items-center mr-2 text-text-subtle">
				<Tag size={12} />
			</span>
		{:else}
			<span
				data-testid="branch-row-mark"
				class="shrink-0 dot mr-2 grid place-content-center place-items-center"
			>
				<span
					class={[
						"dot col-start-1 row-start-1 rounded-full",
						isLoading && "animate-leave-late",
					]}
					style:background={isHead
						? "var(--color-accent)"
						: "var(--color-text-disabled)"}
				></span>
				{#if isLoading}
					<span class="col-start-1 row-start-1 inline-flex animate-appear-late"
						><StatusDot tone="busy" /></span
					>
				{/if}
			</span>
		{/if}
		<span
			data-tooltip={name}
			data-tooltip-shows="when-cut"
			class="min-w-0 flex-1"
			><RefName {name} font={isHead ? HEAD_FONT : FONT} /></span
		>
		{#if ahead > 0 || behind > 0}
			<span
				class="shrink-0 font-mono text-caption ml-2 inline-flex items-center gap-1"
			>
				{#if ahead > 0}
					<span class="inline-flex items-center text-success"
						><ArrowUp size={12} />{ahead}</span
					>
				{/if}
				{#if behind > 0}
					<span class="inline-flex items-center text-warning"
						><ArrowDown size={12} />{behind}</span
					>
				{/if}
			</span>
		{/if}
		{#if isHead}
			<span
				class="shrink-0 ml-2 font-mono text-caption tracking-widest text-accent"
				>HEAD</span
			>
		{/if}
	</Row>
</div>

<style>
.dot {
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
}
</style>
