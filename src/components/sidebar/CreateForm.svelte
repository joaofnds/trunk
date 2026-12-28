<script lang="ts">
import Button from "../../lib/ui/Button.svelte";
import FieldError from "../../lib/ui/FieldError.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Props {
	label: string;
	placeholder: string;
	submitLabel: string;
	required?: boolean;
	busy: boolean;
	/** Why the name last given was refused. It shows until the name is edited. */
	refusal?: string;
	oncreate: (name: string) => void;
	oncancel: () => void;
}

const {
	label,
	placeholder,
	submitLabel,
	required = false,
	busy,
	refusal = "",
	oncreate,
	oncancel,
}: Props = $props();

let name = $state("");
let field = $state<HTMLInputElement | null>(null);

let shownRefusal = $derived(refusal);
const errorId = $props.id();

const given = $derived(name.trim());

function rename(value: string) {
	name = value;
	shownRefusal = "";
}

export function focus() {
	field?.focus();
}

function submitted(event: SubmitEvent) {
	event.preventDefault();
	oncreate(given);
}
</script>

<form class="px-2 py-1" onsubmit={submitted}>
	<div class="flex gap-1">
		<TextField
			size="sm"
			aria-label={label}
			aria-invalid={shownRefusal !== ""}
			aria-describedby={shownRefusal ? errorId : undefined}
			{placeholder}
			{required}
			readonly={busy}
			bind:value={() => name, rename}
			bind:ref={field}
			{@attach (input) => input.focus()}
			onkeydown={({ key }) => {
				if (key === "Escape" && !busy) oncancel();
			}}
		/>
		<Button
			size="sm"
			variant="primary"
			type="submit"
			{busy}
			disabled={required && given === ""}
		>
			{submitLabel}
		</Button>
	</div>
	{#if shownRefusal}
		<div class="px-1">
			<FieldError id={errorId}>{shownRefusal}</FieldError>
		</div>
	{/if}
</form>
