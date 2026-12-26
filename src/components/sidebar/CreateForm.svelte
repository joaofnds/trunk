<script lang="ts">
import Button from "../../lib/ui/Button.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Props {
	label: string;
	placeholder: string;
	submitLabel: string;
	required?: boolean;
	busy: boolean;
	oncreate: (name: string) => void;
	oncancel: () => void;
}

const {
	label,
	placeholder,
	submitLabel,
	required = false,
	busy,
	oncreate,
	oncancel,
}: Props = $props();

let name = $state("");
let field = $state<HTMLInputElement | null>(null);

const given = $derived(name.trim());

export function focus() {
	field?.focus();
}

function submitted(event: SubmitEvent) {
	event.preventDefault();
	oncreate(given);
}
</script>

<form class="flex gap-1 px-2 py-1" onsubmit={submitted}>
	<TextField
		size="sm"
		aria-label={label}
		{placeholder}
		{required}
		readonly={busy}
		bind:value={name}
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
</form>
