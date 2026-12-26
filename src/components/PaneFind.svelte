<script lang="ts" generics="Match">
import { findScope } from "../lib/find-scope.js";
import { FoundPlace } from "../lib/found-place.svelte.js";
import type { FoundMatches } from "../lib/literal-pattern.js";
import SearchBar from "./SearchBar.svelte";

interface Props {
	placeholder: string;
	matches: (query: string) => FoundMatches<Match>;
	onclose: (match: Match | undefined) => void;
}

let { placeholder, matches, onclose }: Props = $props();
let open = $state(false);
let bar = $state<SearchBar>();
const place = new FoundPlace<Match>((query) => (open ? matches(query) : []));

export function currentMatch(): Match | undefined {
	return place.match;
}

export function openFind() {
	if (open) {
		bar?.focusQuery();
		return;
	}

	place.lookFor("");
	open = true;
}

export function closeFind(): boolean {
	if (!open) return false;

	const current = currentMatch();
	open = false;
	onclose(current);
	return true;
}
</script>

{#if open}
	<div class="shrink-0" {@attach findScope(openFind)}>
		<SearchBar
			bind:this={bar}
			{placeholder}
			inline
			animate={false}
			query={place.query}
			currentIndex={place.index}
			totalMatches={place.total}
			searching={false}
			onquerychange={place.lookFor}
			onprev={() => place.step(-1)}
			onnext={() => place.step(1)}
			onclose={closeFind}
		/>
	</div>
{/if}
