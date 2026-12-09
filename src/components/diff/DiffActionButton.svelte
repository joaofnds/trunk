<script lang="ts">
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Button from "../../lib/ui/Button.svelte";

const icons = {
	comment: MessageSquareText,
	discard: Trash2,
	stage: Plus,
	unstage: Minus,
};
const colors: Record<keyof typeof icons, string> = {
	comment: "text-accent",
	discard: "text-danger",
	stage: "text-success",
	unstage: "text-warning",
};

interface Props {
	action: keyof typeof icons;
	label: string;
	onclick: (event: MouseEvent) => void;
	compactHeader?: boolean;
	keyShortcut?: string;
	disabled?: boolean;
	disabledReason?: string;
}

let {
	action,
	label,
	onclick,
	compactHeader = true,
	keyShortcut,
	disabled = false,
	disabledReason,
}: Props = $props();
const Icon = $derived(icons[action]);
const explainsDisabled = $derived(disabled && disabledReason !== undefined);
const reasonId = $props.id();
</script>

<Button
	icon
	size="base"
	variant="ghost"
	{compactHeader}
	aria-label={label}
	aria-describedby={explainsDisabled ? reasonId : undefined}
	aria-keyshortcuts={keyShortcut}
	aria-disabled={explainsDisabled || undefined}
	tooltip={disabled ? (disabledReason ?? "") : label}
	disabled={disabled && !explainsDisabled}
	{onclick}
>
	<Icon
		size={14}
		class={disabled ? undefined : colors[action]}
		aria-hidden="true"
	/>
</Button>
{#if explainsDisabled}
	<span id={reasonId} hidden>{disabledReason}</span>
{/if}
