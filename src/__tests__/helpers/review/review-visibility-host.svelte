<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import PanelThread from "../../../components/review/PanelThread.svelte";
import {
	provideReviewVisibility,
	type ReviewVisibility,
} from "../../../lib/review/review-visibility.svelte.js";

interface Props {
	visibility: ReviewVisibility;
	card: ComponentProps<typeof PanelThread>;
}

const { visibility, card }: Props = $props();

// A context is set once, at mount, so the first visibility is the only one.
provideReviewVisibility(untrack(() => visibility));
</script>

<PanelThread {...card} />
