<script lang="ts">
import type { FormField, FormValues } from "../lib/form-request.js";
import CancelConfirm from "../lib/ui/CancelConfirm.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import TextArea from "../lib/ui/TextArea.svelte";
import TextField from "../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../lib/updates/updates-context.js";

interface Props {
	title: string;
	fields: readonly FormField[];
	onsubmit: (values: FormValues) => void;
	oncancel: () => void;
	confirmLabel: string;
}

const { title, fields, onsubmit, oncancel, confirmLabel }: Props = $props();

const formId = $props.id();

const edits = $state<Partial<Record<string, string>>>({});

function written(field: FormField): string {
	return edits[field.key] ?? field.defaultValue ?? "";
}

const canSubmit = $derived(
	fields.every((field) => !field.required || written(field).trim().length > 0),
);

function submittedValues(): FormValues {
	return Object.fromEntries(
		fields.map((field) => {
			const value = written(field);
			return [field.key, field.multiline ? value : value.trim()];
		}),
	);
}

function submitted(event: SubmitEvent) {
	event.preventDefault();
	onsubmit(submittedValues());
}

registerUpdateBlocker(
	() => `Finish or cancel ${title.toLowerCase()} before restarting.`,
);
</script>

<Dialog {title} {oncancel}>
	<form id={formId} onsubmit={submitted}>
		{#each fields as field}
			<div class="mb-3">
				<label
					for="input-dialog-{field.key}"
					class="block text-callout mb-1 text-text-muted"
				>
					{field.label}
					{#if field.required}
						<span class="text-accent" aria-hidden="true"> *</span>
					{/if}
				</label>
				{#if field.multiline}
					<TextArea
						id="input-dialog-{field.key}"
						rows={3}
						required={field.required}
						placeholder={field.placeholder ?? ""}
						bind:value={
							() => written(field),
							(value) => (edits[field.key] = value)
						}
					/>
				{:else}
					<TextField
						id="input-dialog-{field.key}"
						required={field.required}
						placeholder={field.placeholder ?? ""}
						bind:value={
							() => written(field),
							(value) => (edits[field.key] = value)
						}
					/>
				{/if}
			</div>
		{/each}
	</form>

	{#snippet actions()}
		<CancelConfirm
			cancel={{ onclick: oncancel }}
			confirm={{
				label: confirmLabel,
				type: "submit",
				form: formId,
				disabled: !canSubmit,
			}}
		/>
	{/snippet}
</Dialog>
