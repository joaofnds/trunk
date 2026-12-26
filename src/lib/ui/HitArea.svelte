<script lang="ts" module>
type HitAreaCursor = "pointer" | "context-menu";
type HitAreaShape = "pill" | "row";
type HitAreaRole = "menuitem";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface Props
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "title" | "tabindex" | "role"
	> {
	"aria-label": string;
	role?: HitAreaRole;
	cursor?: HitAreaCursor;
	shape?: HitAreaShape;
}

const { type = "button", cursor, shape, children, ...rest }: Props = $props();

const BASE = "flex items-center size-full text-start pointer-events-auto";

const CURSORS: Record<HitAreaCursor, string> = {
	pointer: "cursor-pointer",
	"context-menu": "cursor-context-menu",
};

const SHAPES: Record<HitAreaShape, string> = {
	pill: "rounded-full",
	row: "rounded",
};
</script>

<!--
	The pointer's target over something drawn elsewhere, such as a shape in an
	svg: it fills the box it is placed in and paints nothing. It stays out of the
	Tab order, so what it does must be reachable another way.
-->
<button
	{type}
	tabindex={-1}
	class={[BASE, cursor && CURSORS[cursor], shape && SHAPES[shape]]}
	{...rest}
>
	{@render children?.()}
</button>
