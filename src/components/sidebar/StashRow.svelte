<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import type { StashEntry } from "../../lib/command-replies.js";
import { popupMenu } from "../../lib/native-menu.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { visibilityVerb } from "../../lib/refs/ref-visibility.js";
import {
	applyStash,
	dropStash,
	popStash,
} from "../../lib/staging/stash-actions.js";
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

async function openMenu(event: MouseEvent) {
	event.preventDefault();
	const { oid, name: message } = stash;

	await popupMenu(
		[
			[
				{ text: "Pop", action: () => popStash(repoPath, { oid }) },
				{ text: "Apply", action: () => applyStash(repoPath, { oid }) },
				{
					text: "Drop",
					action: () => dropStash(repoPath, { oid, message }),
				},
			],
		],
		event,
	);
}
</script>

<Row
	variant="flush"
	reveal={isHidden ? "always" : "hover"}
	onclick={() => ongoto(stash.oid)}
	oncontextmenu={openMenu}
>
	{#snippet actions()}
		<RowAction
			onclick={() => hidden.toggleStashes([stash])}
			oncontextmenu={openMenu}
			aria-label="{visibilityVerb(isHidden)} {stash.short_name}"
		>
			<VisibilityIcon hidden={isHidden} />
		</RowAction>
	{/snippet}
	<Archive size={12} color="var(--color-text-subtle)" class="shrink-0" />
	<span class="shrink-0 font-mono text-text-muted">{stash.short_name}</span>
	<span class="truncate text-text-muted" title={stash.name}>{stash.name}</span>
</Row>
