<script lang="ts">
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Button from "../../lib/ui/Button.svelte";

const appearances = {
	comment: { Icon: MessageSquareText, variant: "accent" },
	discard: { Icon: Trash2, variant: "danger" },
	stage: { Icon: Plus, variant: "success" },
	unstage: { Icon: Minus, variant: "warning" },
} as const;

interface Props {
	action: keyof typeof appearances;
	label: string;
	onclick: (event: MouseEvent) => void;
	keyShortcut?: string;
	disabled?: boolean;
	disabledReason?: string;
}

let {
	action,
	label,
	onclick,
	keyShortcut,
	disabled = false,
	disabledReason,
}: Props = $props();
const appearance = $derived(appearances[action]);
const explainsDisabled = $derived(disabled && disabledReason !== undefined);
const reasonId = $props.id();
</script>

<span class="diff-action" class:interactive={!disabled}>
	<Button
		icon
		borderless
		size="base"
		variant={appearance.variant}
		aria-label={label}
		aria-describedby={explainsDisabled ? reasonId : undefined}
		aria-keyshortcuts={keyShortcut}
		aria-disabled={explainsDisabled || undefined}
		tooltip={disabled ? (disabledReason ?? "") : label}
		disabled={disabled && !explainsDisabled}
		{onclick}
	>
		<appearance.Icon size={14} aria-hidden="true" />
	</Button>
	{#if explainsDisabled}
		<span id={reasonId} hidden>{disabledReason}</span>
	{/if}
</span>

<style>
.diff-action {
	display: inline-flex;
	border-radius: var(--radius);
}

.diff-action:focus-within {
	z-index: 1;
}

.diff-action.interactive:hover {
	background: var(--color-hover);
}

.diff-action.interactive:active {
	background: var(--color-selected-segment);
}
</style>
