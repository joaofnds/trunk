<script lang="ts">
import Eye from "@lucide/svelte/icons/eye";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import { ListSearch } from "../../list-search.svelte.js";
import Button from "../Button.svelte";
import FieldError from "../FieldError.svelte";
import PaletteField from "../PaletteField.svelte";
import TextArea from "../TextArea.svelte";
import TextField from "../TextField.svelte";

const paletteSearch = new ListSearch(() => {});
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>TextField</h2
	>
	<div class="grid grid-cols-3 gap-4">
		{#each ["sm", "md", "lg"] as const as size (size)}
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>field {size}</span
				>
				<TextField aria-label="Field {size}" {size} />
			</div>
		{/each}
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">disabled</span>
			<TextField aria-label="Disabled field" disabled />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>read-only</span
			>
			<TextField aria-label="Read-only field" readonly />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">invalid</span>
			<div>
				<TextField
					aria-label="Invalid field"
					aria-invalid
					aria-describedby="catalog-field-error"
				/>
				<FieldError id="catalog-field-error"
					><span data-catalog-text
						>A branch named 'main' already exists</span
					></FieldError
				>
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">title</span>
			<TextField aria-label="Title field" variant="title" />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>leading glyph</span
			>
			<TextField aria-label="Field with a glyph" size="lg">
				{#snippet leading()}
					<Search size={12} />
				{/snippet}
			</TextField>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>trailing mark</span
			>
			<TextField aria-label="Field with a count" size="lg" prose>
				{#snippet trailing()}
					<span
						data-catalog-text
						class="font-mono text-caption text-text-subtle"
						>64/72</span
					>
				{/snippet}
			</TextField>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>PaletteField</span
			>
			<div class="bg-surface-raised" inert>
				<PaletteField
					aria-label="Palette field"
					search={paletteSearch}
					list={{ id: "catalog-palette", open: false, active: undefined }}
					onkeydown={() => {}}
				/>
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>PaletteField between two controls</span
			>
			<div class="bg-surface-raised" inert>
				<PaletteField
					aria-label="Palette field between two controls"
					search={paletteSearch}
					list={{ id: "catalog-palette", open: false, active: undefined }}
					onkeydown={() => {}}
				>
					{#snippet leading()}
						<Button icon variant="ghost" aria-label="Back"><X /></Button>
					{/snippet}
					{#snippet trailing()}
						<Button icon variant="ghost" aria-label="Show hidden"
							><Eye /></Button
						>
					{/snippet}
				</PaletteField>
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">bare</span>
			<div
				class="flex items-center h-control px-3 bg-surface-chip border border-border-strong rounded"
				inert
			>
				<TextField aria-label="Bare field" variant="bare" />
			</div>
		</div>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>TextArea</h2
	>
	<div class="grid grid-cols-3 gap-4">
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>field, one row</span
			>
			<TextArea aria-label="One row" rows={1} />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted"
				>field, three rows</span
			>
			<TextArea aria-label="Three rows" rows={3} />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">disabled</span>
			<TextArea aria-label="Disabled area" rows={3} disabled />
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">fill</span>
			<div class="h-banded-lg">
				<TextArea aria-label="Filling area" fill />
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">code</span>
			<div
				class="overflow-hidden rounded border border-border bg-bg font-mono text-callout leading-code"
			>
				<TextArea aria-label="Code area" variant="code" rows={3} />
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span data-catalog-text class="text-small text-text-muted">bare</span>
			<div class="bg-bg shadow-field rounded" inert>
				<TextArea aria-label="Bare area" variant="bare" rows={2} />
			</div>
		</div>
	</div>
</section>
