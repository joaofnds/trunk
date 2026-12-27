<script lang="ts">
import type { ComponentProps, Snippet } from "svelte";
import Button from "./Button.svelte";

type Pressed = Omit<
	ComponentProps<typeof Button>,
	"children" | "icon" | "joined" | "size" | "variant"
>;

interface Confirm extends Pressed {
	readonly label: string;
	readonly tone?: "primary" | "danger" | "success";
}

interface Props {
	readonly size?: "sm" | "md";
	readonly cancel: Pressed;
	readonly confirm: Confirm;
	readonly children?: Snippet;
}

const { size = "md", cancel, confirm, children }: Props = $props();

const { label, tone = "primary", ...confirming } = $derived(confirm);
</script>

<div class="flex flex-wrap justify-end gap-2">
	<Button {...cancel} {size}>Cancel</Button>
	{@render children?.()}
	<Button {...confirming} {size} variant={tone}>{label}</Button>
</div>
