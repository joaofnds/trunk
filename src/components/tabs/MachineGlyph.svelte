<script lang="ts">
import Monitor from "@lucide/svelte/icons/monitor";
import type { ConnectionStanding } from "../../lib/machines/machine-connections.svelte.js";
import StatusDot from "../../lib/ui/StatusDot.svelte";

/** How the machine stands, null while it is connected. */
let { standing }: { standing: ConnectionStanding | null } = $props();

/** A connected machine's glyph stays muted, so only one that needs a look
 *  carries color. */
const TONES: Record<Exclude<ConnectionStanding["tone"], "busy">, string> = {
	attention: "text-warning",
	fault: "text-danger",
};
</script>

{#if standing?.tone === "busy"}
	<StatusDot tone="busy" />
{:else}
	<span
		class={["inline-flex", standing ? TONES[standing.tone] : "text-text-muted"]}
		><Monitor size={12} aria-hidden="true" /></span
	>
{/if}
