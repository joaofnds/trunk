<script lang="ts">
import { onDestroy } from "svelte";
import type {
	FieldRefusal,
	FormField,
	FormRequest,
	FormValues,
} from "../lib/form-request.js";
import CancelConfirm from "../lib/ui/CancelConfirm.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import FieldError from "../lib/ui/FieldError.svelte";
import TextArea from "../lib/ui/TextArea.svelte";
import TextField from "../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../lib/updates/updates-context.js";

interface Props extends FormRequest {
	/** On a cancel, and once what the form asked for is done. */
	readonly onclose: () => void;
}

const { title, commit, fields, onsubmit, onclose, confirmLabel }: Props =
	$props();

const formId = $props.id();
const commitId = `${formId}-commit`;

const edits = $state<Partial<Record<string, string>>>({});
const inputs = new Map<string, HTMLElement>();
let submitting = $state(false);
let refusal = $state.raw<FieldRefusal | null>(null);
let closed = false;

onDestroy(() => {
	closed = true;
});

function written(field: FormField): string {
	return edits[field.key] ?? field.defaultValue ?? "";
}

function write(field: FormField, value: string) {
	edits[field.key] = value;
	if (refusal?.field === field.key) refusal = null;
}

const canSubmit = $derived(
	fields.every((field) => !field.required || written(field).trim().length > 0),
);

function errorId(field: FormField): string {
	return `${formId}-${field.key}-error`;
}

function submittedValues(): FormValues {
	return Object.fromEntries(
		fields.map((field) => {
			const value = written(field);
			return [field.key, field.multiline ? value : value.trim()];
		}),
	);
}

async function submitted(event: SubmitEvent) {
	event.preventDefault();
	if (submitting) return;

	submitting = true;
	refusal = await onsubmit(submittedValues());
	submitting = false;
	if (closed) return;

	if (refusal === null) onclose();
	else inputs.get(refusal.field)?.focus();
}

registerUpdateBlocker(
	() => `Finish or cancel ${title.toLowerCase()} before restarting.`,
);
</script>

{#snippet control(field: FormField)}
	{@const refused = refusal?.field === field.key}
	{@const shared = {
		id: `input-dialog-${field.key}`,
		required: field.required,
		placeholder: field.placeholder ?? "",
		"aria-invalid": refused,
		"aria-describedby": refused ? errorId(field) : undefined,
	}}
	{#if field.multiline}
		<TextArea
			{...shared}
			rows={3}
			{@attach (input) => void inputs.set(field.key, input)}
			bind:value={() => written(field), (value) => write(field, value)}
		/>
	{:else}
		<TextField
			{...shared}
			{@attach (input) => void inputs.set(field.key, input)}
			bind:value={() => written(field), (value) => write(field, value)}
		/>
	{/if}
{/snippet}

<Dialog
	{title}
	aria-describedby={commit ? commitId : undefined}
	oncancel={onclose}
>
	{#if commit}
		<p
			id={commitId}
			class="flex w-0 min-w-full items-baseline gap-1 mb-3 text-callout text-text-muted"
		>
			<span>At</span>
			<span class="font-mono text-small">{commit.short_oid}</span>
			<span
				class="truncate text-text"
				data-tooltip={commit.summary}
				data-tooltip-shows="when-cut"
				>{commit.summary}</span
			>
		</p>
	{/if}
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
				{@render control(field)}
				{#if refusal?.field === field.key}
					<FieldError id={errorId(field)}>{refusal.reason}</FieldError>
				{/if}
			</div>
		{/each}
	</form>

	{#snippet actions()}
		<CancelConfirm
			cancel={{ onclick: onclose }}
			confirm={{
				label: confirmLabel,
				type: "submit",
				form: formId,
				busy: submitting,
				disabled: !canSubmit,
			}}
		/>
	{/snippet}
</Dialog>
