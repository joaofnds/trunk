<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import type { StashEntry } from "../../lib/command-replies.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { visibilityVerb } from "../../lib/refs/ref-visibility.js";
import { shownStash } from "../../lib/refs/shown-stash.js";
import { showStashMenu } from "../../lib/staging/stash-menu.js";
import Row from "../../lib/ui/Row.svelte";
import RowAction from "../../lib/ui/RowAction.svelte";
import VisibilityIcon from "./VisibilityIcon.svelte";

interface Props {
	repoPath: string;
	stash: StashEntry;
	hidden: HiddenRefs;
	ongoto: (oid: string) => void;
}

const { repoPath, stash, hidden, ongoto }: Props = $props();

const isHidden = $derived(hidden.isStashHidden(stash));
const shown = $derived(shownStash(stash.name));

function openMenu(event: MouseEvent) {
	event.preventDefault();
	const { oid, name: message } = stash;
	void showStashMenu(repoPath, { oid, message }, event);
}
</script>

<Row
	variant="flush"
	tone={isHidden ? "muted" : "plain"}
	tooltip="{stash.short_name}: {stash.name}"
	reveal={isHidden ? "always" : "hover"}
	onclick={() => ongoto(stash.oid)}
	oncontextmenu={openMenu}
>
	{#snippet actions()}
		<RowAction
			onclick={() => hidden.toggleStashes([stash])}
			oncontextmenu={openMenu}
			aria-label="{visibilityVerb(isHidden)} {shown}"
		>
			<VisibilityIcon hidden={isHidden} />
		</RowAction>
	{/snippet}
	<Archive size={12} color="var(--color-text-subtle)" class="shrink-0" />
	<span class="truncate">{shown}</span>
</Row>
