<script lang="ts" module>
type DialogSize = "sm" | "md";
type DialogVariant = "modal" | "anchored" | "palette" | "window";
</script>

<script lang="ts">
import X from "@lucide/svelte/icons/x";
import type { Snippet } from "svelte";
import type { HTMLDialogAttributes } from "svelte/elements";
import Button from "./Button.svelte";

interface Common
	extends Omit<HTMLDialogAttributes, "class" | "style" | "open"> {
	readonly title: string;
	readonly children: Snippet;
}

interface Modal extends Common {
	readonly variant?: "modal";
	readonly size?: DialogSize;
	readonly actions?: Snippet;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Anchored extends Omit<Common, "oncancel"> {
	readonly variant: "anchored";
	readonly size?: never;
	readonly actions?: Snippet;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Palette extends Common {
	readonly variant: "palette";
	readonly size?: never;
	readonly actions?: never;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Window extends Omit<Common, "oncancel"> {
	readonly variant: "window";
	readonly size?: never;
	readonly actions?: never;
	onclose(): void;
	readonly sidebar?: Snippet;
}

type Props = Modal | Anchored | Palette | Window;

const {
	title,
	size = "sm",
	variant = "modal",
	onclose,
	sidebar,
	actions,
	children,
	...rest
}: Props = $props();

function cancelled(event: Event) {
	if (!onclose) return;

	event.preventDefault();
	onclose();
}

let dialog: HTMLDialogElement | undefined = $state();

/** Whether the press under way began on the backdrop, so a press that began
 *  in the box and was let go outside it dismisses nothing. */
let pressedBackdrop = false;

function onBackdrop(event: MouseEvent): boolean {
	if (!dialog || event.target !== dialog) return false;

	const box = dialog.getBoundingClientRect();

	return (
		event.clientX < box.left ||
		event.clientX > box.right ||
		event.clientY < box.top ||
		event.clientY > box.bottom
	);
}

function pressed(event: PointerEvent) {
	pressedBackdrop = onBackdrop(event);
}

/** A press on the backdrop around a palette cancels it, as Escape does from
 *  the keyboard. WebKit has no closedby, so the press is read here. */
function released(event: PointerEvent) {
	const dismissed = pressedBackdrop && onBackdrop(event);
	pressedBackdrop = false;
	if (!dismissed) return;

	dialog?.dispatchEvent(new Event("cancel", { cancelable: true }));
}

const titleId = $props.id();

/* The box is no control. WebKit puts an open dialog in the Tab order, so its
   tabindex takes it out, and when it holds the focus itself, with nothing in
   it to take the focus, it draws no ring. */
const FRAME =
	"rounded border border-border text-text shadow-lg focus:outline-hidden";

const ENTRY = "animate-arrive backdrop:animate-appear";

const VARIANTS: Record<DialogVariant, string> = {
	modal:
		"fixed inset-0 m-auto h-fit w-fit p-4 bg-surface-raised backdrop:bg-backdrop",
	anchored: "static h-auto w-auto flex flex-col gap-3 p-4 bg-surface",
	palette:
		"palette keyed-list fixed inset-x-0 top-0 mx-auto flex flex-col overflow-hidden h-fit w-dialog-max bg-surface-raised backdrop:bg-backdrop",
	window:
		"window fixed inset-0 m-auto flex flex-col overflow-hidden bg-surface-raised backdrop:bg-backdrop",
};

const TITLE_BAR =
	"flex shrink-0 items-center gap-2 border-b border-border px-4 py-2";
const WINDOW_TITLE = "min-w-0 flex-1 text-body font-semibold";
const SIDEBAR =
	"sidebar flex shrink-0 flex-col overflow-y-auto border-r border-border bg-surface py-2";
const PANE = "flex min-w-0 flex-1 flex-col overflow-y-auto p-4";

const SIZES: Record<DialogSize, string> = {
	sm: "min-w-dialog-min max-w-dialog-max",
	md: "min-w-dialog-lg-min max-w-dialog-lg-max",
};

const ACTIONS: Record<"modal" | "anchored", string> = {
	modal: "flex justify-end gap-2 mt-4",
	anchored: "flex justify-end gap-2",
};

const TITLES: Record<"modal" | "anchored", string> = {
	modal: "text-body font-semibold mb-3",
	anchored: "text-callout leading-normal font-semibold text-text-muted",
};

$effect(() => {
	if (!dialog || dialog.open) return;

	if (variant === "anchored") dialog.show();
	else dialog.showModal();
	if (variant === "window") dialog.focus();
});
</script>

<!--
	Open for as long as it is mounted. A click on the backdrop closes nothing, except around
	a palette, where it reaches the caller as a cancel. The fixed, inset, auto-margin box
	restates the centering the preflight margin reset removes.

	A window takes the focus itself on opening, so no control in it opens with a focus ring.
	An anchored dialog is not modal and raises no cancel on Escape, so its caller closes it
	from its own.
-->
<dialog
	bind:this={dialog}
	class={[
		FRAME,
		VARIANTS[variant],
		variant === "modal" && SIZES[size],
		(variant === "modal" || variant === "window") && ENTRY,
	]}
	aria-labelledby={variant === "palette" ? undefined : titleId}
	aria-label={variant === "palette" ? title : undefined}
	oncancel={variant === "window" ? cancelled : undefined}
	onpointerdown={variant === "palette" ? pressed : undefined}
	onpointerup={variant === "palette" ? released : undefined}
	tabindex={-1}
	{...rest}
>
	{#if variant === "window"}
		<div class={TITLE_BAR}>
			<h2 id={titleId} class={WINDOW_TITLE}>{title}</h2>
			<Button
				variant="ghost"
				size="sm"
				icon
				aria-label="Close"
				onclick={onclose}
				><X /></Button
			>
		</div>
		<div class="flex min-h-0 flex-1">
			{#if sidebar}
				<div class={SIDEBAR}>{@render sidebar()}</div>
			{/if}
			<div class={PANE}>{@render children()}</div>
		</div>
	{:else}
		{#if variant !== "palette"}
			<h3 id={titleId} class={TITLES[variant]}>{title}</h3>
		{/if}
		{@render children()}
		{#if actions && variant !== "palette"}
			<div class={ACTIONS[variant]}>{@render actions()}</div>
		{/if}
	{/if}
</dialog>

<style>
.palette {
	margin-top: var(--dialog-drop);
	max-width: 90vw;
	max-height: 60vh;
}

.window {
	width: var(--window-dialog-width);
	height: var(--window-dialog-height);
	max-width: 90vw;
	max-height: 90vh;
}

.sidebar {
	width: var(--window-sidebar-width);
}
</style>
