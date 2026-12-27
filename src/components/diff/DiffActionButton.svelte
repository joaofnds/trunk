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
	tooltip: string;
	onclick: (event: MouseEvent) => void;
	disabled?: boolean;
	disabledReason?: string | undefined;
}

const {
	action,
	tooltip,
	onclick,
	disabled = false,
	disabledReason,
}: Props = $props();
const Icon = $derived(icons[action]);
const held = $derived(disabled || disabledReason !== undefined);
</script>

<Button
	icon
	size="base"
	variant="ghost"
	compactHeader
	aria-label={tooltip}
	{tooltip}
	{disabled}
	{disabledReason}
	{onclick}
>
	<Icon class={held ? undefined : colors[action]} aria-hidden="true" />
</Button>
